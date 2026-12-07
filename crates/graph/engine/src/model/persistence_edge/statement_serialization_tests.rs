// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use super::*;

fn cases() -> Vec<PersistedSemanticStatement> {
    let plain = PersistedSemanticStatement {
        statement_id: "held\nassertion".into(),
        predicate: "urn:predicate:held".into(),
        label: None,
        graph_scope: GraphScope::Default,
        provenance_iri: Some("https://author.test/".into()),
        asserted_at_ms: None,
        first_asserted_ms: None,
        withdrawn: None,
        basis: Default::default(),
    };
    // The placeholder older loaders stamped reads as an ordinary asserter (D85).
    let mut marker = plain.clone();
    marker.provenance_iri = Some(MARKER.into());
    let mut rich = plain.clone();
    rich.statement_id = String::new();
    rich.label = Some(String::new());
    rich.graph_scope = GraphScope::Custom("urn:graph:held".into());
    rich.provenance_iri = Some(String::new());
    rich.asserted_at_ms = Some(0);
    rich.first_asserted_ms = Some(0);
    rich.basis.note = Some(String::new());
    vec![plain, marker, rich]
}

const MARKER: &str = "https://mere.computer/ns/agent#unknown-legacy";

fn old_form(error: impl std::fmt::Display) -> Option<String> {
    crate::model::old_form::form_in(&error.to_string()).map(str::to_owned)
}

#[test]
fn statement_json_omits_absent_metadata_and_preserves_explicit_values() {
    let cases = cases();
    let plain = serde_json::to_value(&cases[0]).unwrap();
    assert_eq!(plain.as_object().unwrap().len(), 4);
    assert_eq!(plain["predicate"], "urn:predicate:held", "not a core term");
    assert_eq!(plain["statement_id"], "held\nassertion");
    assert_eq!(plain["provenance_iri"], "https://author.test/");
    for absent in [
        "recognized_sub_kind",
        "label",
        "graph_scope",
        "asserted_at_ms",
    ] {
        assert!(plain.get(absent).is_none());
    }
    let mut unattributed = plain.clone();
    unattributed.as_object_mut().unwrap().remove("provenance_iri");
    let refused = serde_json::from_value::<PersistedSemanticStatement>(unattributed).unwrap_err();
    assert_eq!(
        old_form(refused).as_deref(),
        Some(crate::model::old_form::NO_ASSERTER)
    );
    let marker = serde_json::to_value(&cases[1]).unwrap();
    assert_eq!(marker["provenance_iri"], MARKER);
    assert_eq!(
        serde_json::from_value::<PersistedSemanticStatement>(marker).unwrap(),
        cases[1]
    );
    let rich = serde_json::to_value(&cases[2]).unwrap();
    assert_eq!(rich.as_object().unwrap().len(), 9);
    assert_eq!(rich["statement_id"], "");
    assert_eq!(rich["label"], "");
    assert_eq!(rich["provenance_iri"], "");
    assert_eq!(rich["asserted_at_ms"], 0);
    assert_eq!(rich["first_asserted_ms"], 0);
    for value in cases {
        let bytes = serde_json::to_vec(&value).unwrap();
        assert_eq!(
            serde_json::from_slice::<PersistedSemanticStatement>(&bytes).unwrap(),
            value
        );
    }
}

#[test]
fn statement_binary_current_shape_round_trips() {
    for value in cases() {
        let bytes = postcard::to_allocvec(&value).unwrap();
        assert_eq!(
            postcard::from_bytes::<PersistedSemanticStatement>(&bytes).unwrap(),
            value
        );
        let archive = rkyv::to_bytes::<rkyv::rancor::Error>(&value).unwrap();
        assert_eq!(
            rkyv::from_bytes::<PersistedSemanticStatement, rkyv::rancor::Error>(&archive).unwrap(),
            value
        );
    }
}

#[test]
fn legacy_postcard_sequence_is_not_a_supported_store_format() {
    #[derive(serde::Serialize)]
    struct Legacy {
        statement_id: String,
        predicate: String,
        recognized_sub_kind: Option<String>,
        label: Option<String>,
        graph_scope: GraphScope,
        provenance_iri: Option<String>,
        asserted_at_ms: Option<u64>,
    }

    let legacy = Legacy {
        statement_id: "legacy-sequence".into(),
        predicate: "urn:p".into(),
        recognized_sub_kind: None,
        label: None,
        graph_scope: GraphScope::Default,
        provenance_iri: Some("urn:source".into()),
        asserted_at_ms: Some(42),
    };
    let bytes = postcard::to_allocvec(&legacy).unwrap();
    assert!(postcard::from_bytes::<PersistedSemanticStatement>(&bytes).is_err());
}

#[test]
fn legacy_time_falls_back_only_when_first_time_is_absent() {
    let legacy = serde_json::json!({
        "statement_id": "legacy",
        "predicate_uuid": crate::model::relation::stored::predicate_uuid("urn:p"),
        "predicate": "urn:p",
        "provenance_iri": "urn:a",
        "asserted_at_ms": 42
    });
    let decoded: PersistedSemanticStatement = serde_json::from_value(legacy).unwrap();
    assert_eq!(decoded.first_asserted_ms, Some(42));
    assert_eq!(decoded.asserted_at_ms, Some(42));

    let explicit_unknown = serde_json::json!({
        "statement_id": "unknown-first",
        "predicate_uuid": crate::model::relation::stored::predicate_uuid("urn:p"),
        "predicate": "urn:p",
        "provenance_iri": "urn:a",
        "first_asserted_ms": null,
        "asserted_at_ms": 42
    });
    let decoded: PersistedSemanticStatement = serde_json::from_value(explicit_unknown).unwrap();
    assert_eq!(decoded.first_asserted_ms, None);
    assert_eq!(decoded.asserted_at_ms, Some(42));
    let encoded = serde_json::to_value(decoded).unwrap();
    assert!(encoded.get("first_asserted_ms").is_some());
    assert!(encoded["first_asserted_ms"].is_null());
}

#[test]
fn a_record_written_before_l7_is_refused_by_name() {
    let stored = r#"{"statement_id":"s","predicate":"https://mere.computer/ns/rel#cites",
        "recognized_sub_kind":"Cites","provenance_iri":"urn:a"}"#;
    let refused = serde_json::from_str::<PersistedSemanticStatement>(stored).unwrap_err();
    assert_eq!(
        old_form(refused).as_deref(),
        Some(crate::model::old_form::PREDICATE_TEXT)
    );
}

#[test]
fn an_edge_writes_its_records_and_a_sidecar_is_refused() {
    let stored = r#"{"from_node_id":"a","to_node_id":"b","families":["Containment"],
        "containment":{"sub_kinds":["UserFolder"]},"traversal":null}"#;
    let refused = serde_json::from_str::<PersistedEdge>(stored).unwrap_err();
    assert_eq!(
        old_form(refused).as_deref(),
        Some(crate::model::old_form::FAMILY_NAMES)
    );
    let mut legacy = PersistedEdge::of("a".into(), "b".into(), Vec::new());
    legacy.assertions = None;
    legacy.containment = Some(PersistedSubKinds {
        sub_kinds: vec!["UserFolder".into()],
    });
    let bytes = postcard::to_allocvec(&legacy).unwrap();
    // Postcard drops a custom message, so only the refusal shows here.
    assert!(postcard::from_bytes::<PersistedEdge>(&bytes).is_err());
    let edge = PersistedEdge::of("a".into(), "b".into(), cases());
    let json = serde_json::to_value(&edge).unwrap();
    let mut keys: Vec<_> = json.as_object().unwrap().keys().cloned().collect();
    keys.sort();
    assert_eq!(keys, ["assertions", "from_node_id", "to_node_id"]);
    assert_eq!(serde_json::from_value::<PersistedEdge>(json).unwrap(), edge);
    let bytes = postcard::to_allocvec(&edge).unwrap();
    assert_eq!(postcard::from_bytes::<PersistedEdge>(&bytes).unwrap(), edge);
}

/// Declared-lens D28: a record names its predicate by UUIDv5, and by IRI too
/// only when the core pack lacks the term.
#[test]
fn a_core_record_stores_its_uuid_alone_and_reads_back() {
    let cites = "https://mere.computer/ns/rel#cites";
    let mut record = cases().remove(0);
    record.predicate = cites.into();
    let json = serde_json::to_value(&record).unwrap();
    assert!(json.get("predicate").is_none(), "{json}");
    assert_eq!(
        json["predicate_uuid"],
        uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_URL, cites.as_bytes()).to_string()
    );
    assert_eq!(
        serde_json::from_value::<PersistedSemanticStatement>(json).unwrap(),
        record
    );
    let bytes = postcard::to_allocvec(&record).unwrap();
    assert_eq!(
        postcard::from_bytes::<PersistedSemanticStatement>(&bytes).unwrap(),
        record
    );
}

#[test]
fn a_stored_predicate_that_does_not_resolve_is_refused() {
    let open = serde_json::to_value(&cases()[0]).unwrap();
    // Control: as written, with its IRI, the record reads.
    assert!(serde_json::from_value::<PersistedSemanticStatement>(open.clone()).is_ok());
    let mut bare = open.clone();
    bare.as_object_mut().unwrap().remove("predicate");
    let refused = serde_json::from_value::<PersistedSemanticStatement>(bare).unwrap_err();
    assert!(refused.to_string().contains("no core term"), "{refused}");
    let mut wrong = open;
    wrong["predicate_uuid"] = uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_URL, b"urn:other")
        .to_string()
        .into();
    let refused = serde_json::from_value::<PersistedSemanticStatement>(wrong).unwrap_err();
    assert!(
        refused.to_string().contains("is not the UUIDv5"),
        "{refused}"
    );
}
