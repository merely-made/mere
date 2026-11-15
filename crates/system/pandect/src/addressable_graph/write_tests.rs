// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! A publication prepared through the endpoint maps is byte-identical to one
//! prepared through the scans they replaced (engine split D171).
use super::*;
use kernel::graph::apply::{self, GraphDelta, apply_graph_delta};
use kernel::graph::fixtures::GraphFixtures;
use kernel::graph::{Graph, SemanticStatementSpec};
use muniment::MemoryBackend;

/// Surfaces in a chain with edges back to the first and a self relation,
/// Resources in a chain with a self relation, every Surface showing one.
fn linked(count: u128) -> Graph {
    let mut graph = Graph::new();
    let keys: Vec<_> = (1..=count)
        .map(|i| {
            apply::add_node(
                &mut graph,
                Some(Uuid::from_u128(i)),
                format!("https://links.test/{i}"),
                Default::default(),
            )
        })
        .collect();
    let author = kernel::graph::Author::person("links-author");
    for predicate in ["urn:test:next", "urn:test:first", "urn:test:itself"] {
        graph
            .write_as(author.clone(), |g| {
                g.declare_predicate(predicate, kernel::graph::GraphStratum::Surface)
            })
            .unwrap();
    }
    let mut relate = |from: usize, to: usize, predicate: &str| {
        assert!(
            graph
                .assert_semantic_predicate(keys[from], keys[to], predicate.into())
                .is_some()
        );
    };
    for i in 1..keys.len() {
        relate(i - 1, i, "urn:test:next");
        relate(i, 0, "urn:test:first");
    }
    relate(1, 1, "urn:test:itself");
    let resources: Vec<_> = keys
        .iter()
        .map(|key| graph.shown_resource_id(*key).unwrap())
        .collect();
    let pairs = resources.windows(2).map(|pair| (pair[0], pair[1]));
    for (from, to) in pairs.chain([(resources[2], resources[2])]) {
        graph
            .try_assert_semantic_statement_by_resource_ids(
                from,
                to,
                SemanticStatementSpec {
                    predicate: "urn:test:resource-next".into(),
                    ..Default::default()
                },
            )
            .unwrap();
    }
    graph
}

#[test]
fn indexed_links_publish_the_bytes_the_scans_did() {
    let graph = linked(12);
    let snapshot = graph.to_snapshot_at(0);
    // The instrument sees every kind of link the maps answer for.
    let counts = (
        snapshot.edges.len(),
        snapshot.resource_edges.len(),
        snapshot.shown_resources.len(),
    );
    assert!(
        counts.0 >= 23 && counts.1 >= 12 && counts.2 == 12,
        "{counts:?}"
    );
    let store = AddressableGraphStore::new(MemoryBackend::new(), Uuid::from_u128(0xd171));
    let scanned = store.prepare_with(&graph, scanned_links).unwrap();
    let indexed = store.prepare_recorded_graph(&graph).unwrap();
    assert_eq!(indexed.generation, scanned.generation);
    assert!(indexed.ops == scanned.ops, "byte-identical writes");
    for node in &snapshot.nodes {
        let id = Uuid::parse_str(&node.node_id).unwrap();
        assert!(indexed.shown_resource(id).is_some());
    }

    // Control: a changed graph publishes another generation.
    let mut changed = graph.clone();
    let key = changed.get_node_key_by_id(Uuid::from_u128(5)).unwrap();
    apply_graph_delta(
        &mut changed,
        GraphDelta::SetNodeTitle {
            key,
            title: "moved".into(),
        },
    );
    let moved = store.prepare_recorded_graph(&changed).unwrap();
    assert_ne!(moved.generation, indexed.generation);
    assert_eq!(
        moved.generation,
        store
            .prepare_with(&changed, scanned_links)
            .unwrap()
            .generation
    );
}

/// DROPPABLE (edge-index assessment): records without the snapshot index
/// rebuild the writer's exact edge columns, full and partial, and an insert
/// rewrites only its endpoints.
#[test]
fn plain_edges_rebuild_the_writers_columns() {
    use super::super::edgeidx;
    use crate::addressable_graph::{ResidencyPolicy, ResidencyRoots};
    use pollster::block_on;
    let graph = linked(12);
    let snapshot = graph.to_snapshot_at(0);
    let columns = serde_json::to_vec(&(&snapshot.edges, &snapshot.resource_edges)).unwrap();
    let state = |g: &Graph| serde_json::to_vec(&(g.to_snapshot_at(0), g.facets())).unwrap();
    let roots = ResidencyRoots {
        projection_surfaces: [Uuid::from_u128(5)].into(),
        ..Default::default()
    };
    let mut partial = vec![];
    for (plain, pair_read) in [(false, false), (false, true), (true, false)] {
        edgeidx::set_plain(plain);
        edgeidx::set_pair_read(pair_read);
        let backend = MemoryBackend::new();
        let store = AddressableGraphStore::new(backend.clone(), Uuid::from_u128(0xd173));
        block_on(store.write_recorded_graph(&graph)).unwrap();
        let view = block_on(store.open(Default::default())).unwrap();
        assert_eq!(edgeidx::take_last().unwrap(), columns, "full columns {plain} {pair_read}");
        assert_eq!(state(view.graph()), state(&graph));
        let store = AddressableGraphStore::new(backend.clone(), Uuid::from_u128(0xd173));
        block_on(store.set_policy(ResidencyPolicy::Neighborhood { hops: 1 })).unwrap();
        let view = block_on(store.open(roots.clone())).unwrap();
        partial.push((edgeidx::take_last().unwrap(), state(view.graph())));
        // Control: the broken pair order must not match.
        if plain {
            edgeidx::set_break(true);
            let store = AddressableGraphStore::new(backend, Uuid::from_u128(0xd173));
            block_on(store.set_policy(ResidencyPolicy::Full)).unwrap();
            let _ = block_on(store.open(Default::default())).unwrap();
            assert_ne!(edgeidx::take_last().unwrap(), columns, "broken order detected");
            edgeidx::set_break(false);
        }
    }
    assert!(partial.windows(2).all(|w| w[0] == w[1]), "partial views agree");
    assert!(partial[0].0.len() < columns.len(), "the partial view is partial");

    // An insert between two existing Resources: records rewritten per shape.
    let mut changed = graph.clone();
    let resources: Vec<_> = snapshot
        .resources
        .iter()
        .map(|r| kernel::graph::ResourceNode::for_term(&r.canonical_iri).id())
        .collect();
    changed
        .try_assert_semantic_statement_by_resource_ids(
            resources[7],
            resources[2],
            SemanticStatementSpec {
                predicate: "urn:test:resource-next".into(),
                ..Default::default()
            },
        )
        .unwrap();
    let mut rewritten = vec![];
    for plain in [false, true] {
        edgeidx::set_plain(plain);
        let store = AddressableGraphStore::new(MemoryBackend::new(), Uuid::from_u128(0xd173));
        let before: std::collections::HashSet<_> = store
            .prepare_recorded_graph(&graph)
            .unwrap()
            .ops
            .into_iter()
            .filter_map(|op| match op {
                WriteOp::Put { key, .. } if key.contains("/nodes/") => Some(key),
                _ => None,
            })
            .collect();
        let after = store.prepare_recorded_graph(&changed).unwrap().ops;
        rewritten.push(
            after
                .iter()
                .filter(|op| matches!(op, WriteOp::Put { key, .. } if key.contains("/nodes/") && !before.contains(key)))
                .count(),
        );
    }
    edgeidx::set_plain(false);
    eprintln!("records rewritten by one insert, indexed then plain: {rewritten:?}");
    assert_eq!(rewritten[1], 2, "plain: the two endpoints only");
    assert!(rewritten[0] > 2);
}
