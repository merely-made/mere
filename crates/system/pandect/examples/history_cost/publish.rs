// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! `publish` mode (engine split D167): where `write_recorded_graph` spends its
//! time on the chain graph, phase by phase. Prints the graph's shape, then for
//! each rep the whole publication and every phase pandect records.
//!
//! With `PUBLISH_COMPARE=1` it also prepares with the legacy linear scans and
//! asserts that both paths give byte-identical writes and the same generation
//! (positive control: a graph with one more facet gives a different one).

use crate::{Built, build, info, ok, row};
use kernel::graph::Graph;
use pandect::addressable_graph::{AddressableGraphStore, publish_phases};
use pollster::block_on;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

fn store(r: usize) -> AddressableGraphStore<muniment::MemoryBackend> {
    AddressableGraphStore::new(muniment::MemoryBackend::new(), uuid::Uuid::from_u128(0xfeed + r as u128))
}

fn shape(n: usize, graph: &Graph) {
    let snapshot = graph.to_snapshot_at(0);
    info(n, "shape_surfaces", snapshot.nodes.len());
    info(n, "shape_edges", snapshot.edges.len());
    info(n, "shape_resources", snapshot.resources.len());
    info(n, "shape_resource_edges", snapshot.resource_edges.len());
    info(n, "shape_shown_resources", snapshot.shown_resources.len());
    info(n, "shape_facet_nodes", graph.facets().iter().count());
}

pub fn publish(n: usize) {
    let Built { session, .. } = build(n);
    let graph = session.graph();
    shape(n, graph);
    // PUBLISH_LEGACY=1 times the linear scans as they are on main.
    let legacy = crate::env("PUBLISH_LEGACY", 0) == 1;
    publish_phases::set_legacy_scan(legacy);
    info(n, "legacy_scan", legacy);
    let reps = crate::env("PUBLISH_REPS", if n >= 100_000 { 1 } else { 3 });
    let mut totals = vec![];
    let mut phases: BTreeMap<&'static str, Vec<Duration>> = BTreeMap::new();
    let mut generation = String::new();
    for r in 0..reps {
        let store = store(r);
        publish_phases::take();
        let t = Instant::now();
        generation = block_on(store.write_recorded_graph(graph)).expect("publishes");
        totals.push(t.elapsed());
        for (name, d) in publish_phases::take() {
            phases.entry(name).or_default().push(d);
        }
    }
    row(n, "publish", totals);
    for (name, samples) in phases {
        row(n, &format!("phase.{name}"), samples);
    }
    info(n, "generation", &generation);
    if crate::env("PUBLISH_COMPARE", 0) == 1 {
        compare(n, graph, &generation);
    }
}

fn compare(n: usize, graph: &Graph, generation: &str) {
    let store = store(0);
    publish_phases::set_legacy_scan(true);
    let t = Instant::now();
    let legacy = store.prepare_recorded_graph(graph).expect("legacy prepares");
    let legacy_ms = t.elapsed();
    publish_phases::set_legacy_scan(false);
    let t = Instant::now();
    let indexed = store.prepare_recorded_graph(graph).expect("indexed prepares");
    row(n, "publish_indexed_prepare", vec![t.elapsed()]);
    publish_phases::take();
    row(n, "publish_legacy_scan_prepare", vec![legacy_ms]);
    assert_eq!(legacy.generation(), indexed.generation(), "legacy and indexed generations agree");
    assert_eq!(legacy.generation(), generation, "the timed publication agrees");
    assert!(legacy.ops() == indexed.ops(), "legacy and indexed writes are byte-identical");
    ok(n, "legacy_and_indexed_publications_identical");
    // Positive control: one more facet on one node moves the generation.
    let mut changed = graph.clone();
    let key = changed.nodes().next().map(|(k, _)| k).expect("a node");
    let _result = kernel::graph::apply::apply_graph_delta(
        &mut changed,
        kernel::graph::apply::GraphDelta::SetNodeFacet {
            key,
            facet: "publish.control".to_string(),
            value: serde_json::json!(true),
        },
    );
    let moved = store.prepare_recorded_graph(&changed).expect("control prepares");
    publish_phases::take();
    assert_ne!(moved.generation(), generation, "control: a changed graph publishes a new generation");
    ok(n, "control_changed_graph_new_generation");
}
