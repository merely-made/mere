// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Declared-lens D47: facts are in the Resource stratum's export, so a session
//! holding a birth has another D147 Resource digest than one without it, under
//! the same construction and version.

use mere::model::Author;
use mere::projection::RdfSource;
use mere_facts as facts;
use mere_test_surface::{Surface, Uuid};
use muniment::MemoryBackend;
use pandect::{MereSessions, RESOURCE_DIGEST_VERSION};

const ASSERTER: &str = "urn:test:asserter";

fn person() -> Author {
    Author::person("persona-a").via("turnstone")
}

fn birth() -> dramatis::birth::BirthFacts {
    serde_json::from_value(serde_json::json!({
        "schema": "dramatis.birth-facts/v1",
        "subject": {"Profile": {"id": "digest-receipt"}},
        "date": {"year": 2000, "month": 1, "day": 1},
        "time": "Unknown", "place": null, "timezone": null,
        "source": {"label": "Public digest fixture", "reference": null}
    }))
    .unwrap()
}

#[test]
fn a_session_holding_a_birth_has_another_resource_digest() {
    pollster::block_on(async {
        let mere = MereSessions::<_, Surface>::new_with(MemoryBackend::new());
        let id = mere.mint(person(), None).await.unwrap().session_id;
        let mut session = mere.open_with(id).await.unwrap();
        session
            .edit_now(person(), |graph| {
                graph.show(Uuid::from_u128(1), "https://ordinary.test/");
            })
            .unwrap();
        let without = session.pin(session.journal().live_cursor()).unwrap();
        let (saved, _) = session
            .edit_now(person(), |graph| {
                facts::save_birth(graph, ASSERTER, &birth())
            })
            .unwrap();
        let saved = saved.unwrap();
        let with = session.pin(session.journal().live_cursor()).unwrap();

        let date = format!(
            "<{}> <{}birthDate> \"2000-01-01\"",
            saved.resource.id,
            facts::vocab::NAMESPACE
        );
        let rows = |graph: &Surface| -> Vec<String> {
            graph
                .resource_graph()
                .held_quads()
                .map(|quad| quad.to_string())
                .collect()
        };
        assert!(
            rows(with.graph()).iter().any(|row| row.contains(&date)),
            "the export carries the facts"
        );
        assert!(!rows(without.graph()).iter().any(|row| row.contains(&date)));
        let (before, after) = (
            without.resource_digest().unwrap(),
            with.resource_digest().unwrap(),
        );
        assert_eq!(before.version, RESOURCE_DIGEST_VERSION);
        assert_eq!(
            after.version, before.version,
            "the construction is unchanged"
        );
        assert_ne!(after.digest, before.digest, "a birth moves the digest");
    });
}
