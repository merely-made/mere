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
//! With `PUBLISH_CALLERS=1` it times the session paths consumers publish
//! through, on a recorded session over the same graph.

use crate::{Built, author, build, info, ok, row};
use kernel::graph::apply::GraphDelta;
use kernel::graph::{Graph, NodeKey};
use muniment::MemoryBackend;
use pandect::GraphSession;
use serde_json::json;
use std::time::SystemTime;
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
    let Built { mut session, keys, .. } = build(n);
    let graph = session.graph().clone();
    let graph = &graph;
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
    if let Ok(dir) = std::env::var("PUBLISH_DIR") {
        directory(n, graph, std::path::Path::new(&dir));
    }
    if crate::env("PUBLISH_CALLERS", 0) == 1 {
        callers(n, &mut session, &keys);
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

/// The session paths consumers publish through, on the bench session (begun
/// recorded, so qualified): how long each takes and how many publications it
/// prepares (the count of `snapshot` phases recorded). Control: one direct
/// `prepare_recorded_graph` counts exactly one.
pub fn callers(n: usize, s: &mut GraphSession<MemoryBackend>, keys: &[NodeKey]) {
    block_on(s.flush(SystemTime::now())).expect("session stores");
    let reps = crate::env("PUBLISH_CALLER_REPS", if n >= 100_000 { 1 } else { 3 });
    let prepares = |name: &str| {
        let count = publish_phases::take().iter().filter(|(p, _)| *p == "snapshot").count();
        info(n, &format!("prepares.{name}"), count);
    };
    publish_phases::take();
    store(0).prepare_recorded_graph(s.graph()).expect("prepares");
    let control = publish_phases::take().iter().filter(|(p, _)| *p == "snapshot").count();
    assert_eq!(control, 1, "control: one prepare counts one");
    ok(n, "prepare_count_control");
    // The preflight prototype: the revision is the same with and without the
    // full preflight prepare, and the restored prepare counts one more.
    publish_phases::set_preflight_prepares(true);
    let full = s.operation_revision().expect("revision, full preflight");
    let full_count = publish_phases::take().iter().filter(|(p, _)| *p == "snapshot").count();
    publish_phases::set_preflight_prepares(false);
    let light = s.operation_revision().expect("revision, light preflight");
    let light_count = publish_phases::take().iter().filter(|(p, _)| *p == "snapshot").count();
    assert_eq!(full, light, "the light preflight leaves the revision unchanged");
    assert_eq!(full_count, light_count + 1, "control: the full preflight prepares once more");
    ok(n, "light_preflight_same_revision");
    // PUBLISH_PREFLIGHT_PREPARE=1 times the callers with the full preflight (main).
    publish_phases::set_preflight_prepares(crate::env("PUBLISH_PREFLIGHT_PREPARE", 0) == 1);
    info(n, "preflight_prepares", publish_phases::preflight_prepares());
    let (mut revs, mut published, mut checkpoints) = (vec![], vec![], vec![]);
    for r in 0..reps {
        let t = Instant::now();
        let before = s.operation_revision().expect("revision");
        revs.push(t.elapsed());
        if r == 0 {
            prepares("operation_revision");
        }
        let delta = GraphDelta::SetNodeFacet {
            key: keys[(r * 131 + 5) % n],
            facet: "publish.caller".to_string(),
            value: json!(r),
        };
        let t = Instant::now();
        let (_, generation) = block_on(s.transact_deltas_published(author(), vec![delta], SystemTime::now()))
            .expect("published edit");
        published.push(t.elapsed());
        if r == 0 {
            prepares("transact_deltas_published");
        }
        assert!(!generation.is_empty());
        assert_ne!(s.operation_revision().expect("revision"), before, "the edit moves the revision");
        publish_phases::take();
        let t = Instant::now();
        block_on(s.publish_resident_checkpoint()).expect("checkpoint publishes");
        checkpoints.push(t.elapsed());
        if r == 0 {
            prepares("publish_resident_checkpoint");
        }
    }
    row(n, "caller.operation_revision", revs);
    row(n, "caller.transact_deltas_published", published);
    row(n, "caller.publish_resident_checkpoint", checkpoints);
}

/// Publication into a `DirectoryBackend` (as Turnstone's workshop owner
/// stores): a first publish into an empty directory; the same graph again over
/// it, whose record keys all exist already; the same again leaving out writes
/// the head's catalog already names (the skip prototype); and a graph with one
/// facet changed, skipping. Checks: equal graphs publish one generation, the
/// changed one another, every record is a file, the skipping republish writes
/// only what changed, and a full reader opens each skipped publication.
fn directory(n: usize, graph: &Graph, root: &std::path::Path) {
    let dir = root.join(format!("publish-{n}"));
    let _ = std::fs::remove_dir_all(&dir);
    let backend = muniment::DirectoryBackend::open(&dir).expect("directory opens");
    let store = || AddressableGraphStore::new(backend.clone(), uuid::Uuid::from_u128(0xd1e));
    let mut changed = graph.clone();
    let key = changed.nodes().next().map(|(k, _)| k).expect("a node");
    let _result = kernel::graph::apply::apply_graph_delta(
        &mut changed,
        kernel::graph::apply::GraphDelta::SetNodeFacet {
            key,
            facet: "publish.dir.control".to_string(),
            value: serde_json::json!(true),
        },
    );
    let mut generations = vec![];
    for (name, g, skip) in [
        ("first", graph, false),
        ("again", graph, false),
        ("again_skip", graph, true),
        ("changed_skip", &changed, true),
    ] {
        publish_phases::set_skip_existing(skip);
        publish_phases::take();
        let t = Instant::now();
        generations.push(block_on(store().write_recorded_graph(g)).expect("publishes to disk"));
        let total = t.elapsed();
        let phases = publish_phases::take();
        let phase = |p: &str| phases.iter().find(|(q, _)| *q == p).map(|(_, d)| *d).expect("phase");
        let (written, prepared) = publish_phases::last_written();
        row(n, &format!("dir_{name}_total"), vec![total]);
        row(n, &format!("dir_{name}_apply"), vec![phase("apply")]);
        row(n, &format!("dir_{name}_held_keys"), vec![phase("skip.held_keys")]);
        info(n, &format!("dir_{name}_writes"), format!("{written}/{prepared}"));
        if skip {
            let reader = block_on(store().open(Default::default())).expect("reader opens");
            assert_eq!(reader.generation(), generations.last().unwrap(), "the reader sees the skipped publication");
            assert_eq!(reader.graph().node_count(), g.node_count(), "the reader holds every node");
        }
    }
    publish_phases::set_skip_existing(false);
    assert_eq!(generations[0], generations[1], "the same graph publishes the same generation");
    assert_eq!(generations[0], generations[2], "skipping does not change the generation");
    assert_ne!(generations[0], generations[3], "control: a changed graph publishes another");
    let (written, _) = publish_phases::last_written();
    assert!(written <= 6, "the changed graph's skipping publish writes only what changed: {written}");
    ok(n, "dir_skip_publications_read_back");
    let files = walk(&dir);
    assert!(files >= 2 * n, "every record is a file: {files} files for {n} nodes");
    info(n, "dir_files", files);
    drop(backend);
    let _ = std::fs::remove_dir_all(&dir);
}

fn walk(dir: &std::path::Path) -> usize {
    std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|e| if e.path().is_dir() { walk(&e.path()) } else { 1 })
                .sum()
        })
        .unwrap_or(0)
}
