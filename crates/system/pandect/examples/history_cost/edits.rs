// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! `edits` mode (engine split D164): one session edit of each kind, end to
//! end through `edit_now`, and the paths that call `to_snapshot_at` (save,
//! checkpoint, publish), on the chain graph. Each edit is checked to be a
//! change; an unjournaled write is refused and leaves the graph (positive
//! control); journal replay equals the live graph afterwards.

use crate::{Built, author, build, ok, row, state, statement};
use kernel::graph::fixtures::GraphFixtures;
use kernel::graph::apply::{GraphDelta, add_node, apply_graph_delta};
use pandect::graph_session::SessionError;
use pollster::block_on;
use serde_json::json;
use std::time::Instant;

pub fn edits(n: usize) {
    let Built { mut session, keys, .. } = build(n);
    let reps = if n >= 100_000 { 9 } else { 21 };
    // Per store: clone and drop, and the walk between untouched clones.
    for (name, c, d) in session.graph().share_probe() {
        println!("{n}	probe_{name}	clone_ms={c:.3}	drop_ms={d:.3}");
    }

    // Positive control: a facet write through `facets_mut` records no delta.
    let before = state(session.graph());
    let id = session.graph().get_node(keys[n / 3]).expect("node").id;
    let refused = session.edit_now(author(), |graph| {
        graph
            .facets_mut()
            .set(id, portolan::FacetId::new("unjournaled"), json!(true), &portolan::AcceptAll)
            .expect("facet sets")
    });
    assert!(
        matches!(refused, Err(SessionError::NotReplayable(_))),
        "an unjournaled write is refused: {refused:?}"
    );
    assert_eq!(state(session.graph()), before, "a refused edit leaves the graph");
    ok(n, "unjournaled_write_refused");

    let (mut asserts, mut withdraws, mut facets, mut adds) = (vec![], vec![], vec![], vec![]);
    for r in 0..reps {
        let (from, to) = (keys[(r * 131) % n], keys[(r * 131 + 7) % n]);
        let revision = session.revision();
        let t = Instant::now();
        let (handle, _) = session
            .edit_now(author(), |graph| {
                graph
                    .assert_semantic_statement(from, to, statement(format!("https://example.test/vocab#e{r}")))
                    .expect("assert applies")
                    .1
                    .statement_id
            })
            .expect("assert edit");
        asserts.push(t.elapsed());
        assert!(session.revision() > revision, "control: the assert is a change");

        let t = Instant::now();
        let (withdrawn, _) = session
            .edit_now(author(), |graph| graph.withdraw_semantic_assertion(&handle, None, None))
            .expect("withdraw edit");
        withdraws.push(t.elapsed());
        assert!(withdrawn);

        let key = keys[(r * 131 + 3) % n];
        let revision = session.revision();
        let t = Instant::now();
        session
            .edit_now(author(), |graph| {
                apply_graph_delta(
                    graph,
                    GraphDelta::SetNodeFacet {
                        key,
                        facet: "p8.measure.note".to_string(),
                        value: json!(format!("note {r}")),
                    },
                )
            })
            .expect("facet edit");
        facets.push(t.elapsed());
        assert!(session.revision() > revision, "control: the facet set is a change");

        let t = Instant::now();
        let (added, _) = session
            .edit_now(author(), |graph| {
                add_node(graph, None, format!("https://added.test/{r}"), Default::default())
            })
            .expect("add edit");
        adds.push(t.elapsed());
        assert!(session.graph().get_node(added).is_some());
    }
    row(n, "edit_assert", asserts);
    row(n, "edit_withdraw", withdraws);
    row(n, "edit_set_facet", facets);
    row(n, "edit_add_node", adds);
    let live = session.journal().live_cursor();
    let replayed = session.graph_at(live).expect("live cursor");
    assert_eq!(state(&replayed), state(session.graph()), "journal replay equals the live graph");
    ok(n, "replay_equals_live_after_edits");
    drop(replayed);

    // The paths that call `to_snapshot_at`.
    let reps = 3;
    let mut snapshots = vec![];
    for _ in 0..reps {
        let t = Instant::now();
        let snapshot = session.graph().to_snapshot_at(0);
        snapshots.push(t.elapsed());
        assert_eq!(snapshot.nodes.len(), session.graph().node_count());
    }
    row(n, "to_snapshot_at", snapshots);
    // What Graphshell's guest authority adds per edit where one is installed:
    // its encode_candidate, the snapshot and facets as one JSON document,
    // once to validate and twice more to admit.
    #[derive(serde::Serialize)]
    struct Candidate<'a> {
        snapshot: &'a kernel::persistence::GraphSnapshot,
        facets: &'a kernel::graph::NodeFacetStore,
    }
    let mut encodes = vec![];
    for _ in 0..reps {
        let t = Instant::now();
        let snapshot = session.graph().to_snapshot_at(0);
        let bytes = serde_json::to_vec(&Candidate {
            snapshot: &snapshot,
            facets: session.graph().facets(),
        })
        .expect("candidate encodes");
        encodes.push(t.elapsed());
        assert!(!bytes.is_empty());
    }
    row(n, "guest_encode_candidate", encodes);
    let mut saves = vec![];
    for _ in 0..reps {
        let t = Instant::now();
        let bytes = serde_json::to_vec(&session.codicil_payload()).expect("codicil encodes");
        saves.push(t.elapsed());
        assert!(!bytes.is_empty());
    }
    row(n, "save_codicil_encode", saves);
    let mut checkpoints = vec![];
    for r in 0..reps {
        session
            .set_view_now(author(), crate::ViewKey::new("measure", "main").expect("key"), crate::view(format!("cp{r}")))
            .expect("view sets");
        let t = Instant::now();
        block_on(session.checkpoint()).expect("checkpoint stores");
        checkpoints.push(t.elapsed());
    }
    row(n, "checkpoint", checkpoints);
    // Publication is the slow one (10.8 s at 10k on the laptop): fewer reps.
    let mut publishes = vec![];
    for r in 0..crate::env("EDITS_PUBLISH_REPS", if n >= 100_000 { 1 } else { reps }) {
        let store = pandect::addressable_graph::AddressableGraphStore::new(
            muniment::MemoryBackend::new(),
            uuid::Uuid::from_u128(0xfeed + r as u128),
        );
        let t = Instant::now();
        let generation = block_on(store.write_recorded_graph(session.graph())).expect("publishes");
        publishes.push(t.elapsed());
        assert!(!generation.is_empty());
    }
    row(n, "publish", publishes);
}

/// `reads` mode (DROPPABLE, engine split D168): the read paths' parts, then
/// graph_at at the middle boundary (a replay from the baseline) and live.
pub fn reads(n: usize) {
    let Built { session, mid, .. } = build(n);
    for (name, value) in session.graph().read_probe() {
        println!("{n}\tread_{name}\t3\t{value:.4}\t\t");
    }
    for (name, cursor) in [("mid", mid.0), ("live", session.journal().live_cursor())] {
        let samples = (0..3)
            .map(|_| {
                let t = Instant::now();
                let graph = session.graph_at(cursor).expect("cursor");
                let e = t.elapsed();
                drop(graph);
                e
            })
            .collect();
        row(n, &format!("read_graph_at_{name}"), samples);
    }
}
