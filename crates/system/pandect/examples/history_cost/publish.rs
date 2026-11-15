// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! `publish` mode, MEASUREMENT ONLY (engine split D171, branch
//! publish-fix-measure, never landed): the fixes as built, with no timers or
//! switches inside pandect. Times `write_recorded_graph` on the chain graph
//! into a fresh `MemoryBackend` and again over its own publication;
//! `PUBLISH_CALLERS=1` times the session paths; `PUBLISH_DIR=<dir>` publishes
//! into a `DirectoryBackend` (first, the same graph again, one facet changed),
//! counting the writes each batch carries and opening a full reader on each.

use crate::{Built, author, build, info, ok, row};
use kernel::graph::apply::GraphDelta;
use kernel::graph::{Graph, NodeKey};
use muniment::{Backend, MemoryBackend, StoreError, TransactFn, WriteOp};
use pandect::GraphSession;
use pandect::addressable_graph::AddressableGraphStore;
use pollster::block_on;
use serde_json::json;
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime};

/// A backend that counts the puts of the last batch it applied.
#[derive(Clone)]
struct Counting<B> {
    inner: B,
    last: Arc<Mutex<usize>>,
}
impl<B> Counting<B> {
    fn new(inner: B) -> Self {
        Self {
            inner,
            last: Arc::default(),
        }
    }
    fn last(&self) -> usize {
        *self.last.lock().unwrap()
    }
}
fn puts(ops: &[WriteOp]) -> usize {
    ops.iter().filter(|op| matches!(op, WriteOp::Put { .. })).count()
}
#[async_trait::async_trait]
impl<B: Backend + Sync> Backend for Counting<B> {
    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.inner.get(key).await
    }
    async fn put(&self, key: &str, bytes: &[u8]) -> Result<(), StoreError> {
        self.inner.put(key, bytes).await
    }
    async fn delete(&self, key: &str) -> Result<(), StoreError> {
        self.inner.delete(key).await
    }
    async fn list(&self, prefix: &str) -> Result<Vec<String>, StoreError> {
        self.inner.list(prefix).await
    }
    async fn scan(&self, start: &str, end: &str) -> Result<Vec<String>, StoreError> {
        self.inner.scan(start, end).await
    }
    async fn apply(&self, ops: &[WriteOp]) -> Result<(), StoreError> {
        *self.last.lock().unwrap() = puts(ops);
        self.inner.apply(ops).await
    }
    async fn transact(&self, f: TransactFn) -> Result<(), StoreError> {
        let last = self.last.clone();
        self.inner
            .transact(Box::new(move |reader| {
                let ops = f(reader);
                *last.lock().unwrap() = puts(&ops);
                ops
            }))
            .await
    }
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
    let Built {
        mut session, keys, ..
    } = build(n);
    let graph = session.graph().clone();
    let graph = &graph;
    shape(n, graph);
    let reps = crate::env("PUBLISH_REPS", if n >= 100_000 { 1 } else { 3 });
    let (mut firsts, mut agains, mut prepares) = (vec![], vec![], vec![]);
    let mut generation = String::new();
    for r in 0..reps {
        let backend = Counting::new(MemoryBackend::new());
        let store = AddressableGraphStore::new(backend.clone(), uuid::Uuid::from_u128(0xfeed));
        let t = Instant::now();
        let prepared = store.prepare_recorded_graph(graph).expect("prepares");
        prepares.push(t.elapsed());
        drop(prepared);
        let t = Instant::now();
        generation = block_on(store.write_recorded_graph(graph)).expect("publishes");
        firsts.push(t.elapsed());
        let t = Instant::now();
        let again = block_on(store.write_recorded_graph(graph)).expect("publishes again");
        agains.push(t.elapsed());
        assert_eq!(again, generation, "the same graph publishes the same generation");
        if r == 0 {
            info(n, "memory_again_writes", backend.last());
        }
    }
    row(n, "prepare", prepares);
    row(n, "publish", firsts);
    row(n, "publish_again", agains);
    info(n, "generation", &generation);
    if crate::env("PUBLISH_CALLERS", 0) == 1 {
        callers(n, &mut session, &keys);
    }
    if let Ok(root) = std::env::var("PUBLISH_DIR") {
        directory(n, graph, std::path::Path::new(&root));
    }
}

/// The session paths consumers publish through, on the bench session.
pub fn callers(n: usize, s: &mut GraphSession<MemoryBackend>, keys: &[NodeKey]) {
    block_on(s.flush(SystemTime::now())).expect("session stores");
    let reps = crate::env("PUBLISH_CALLER_REPS", if n >= 100_000 { 1 } else { 3 });
    let (mut revs, mut published, mut checkpoints) = (vec![], vec![], vec![]);
    for r in 0..reps {
        let t = Instant::now();
        let before = s.operation_revision().expect("revision");
        revs.push(t.elapsed());
        let delta = GraphDelta::SetNodeFacet {
            key: keys[(r * 131 + 5) % n],
            facet: "publish.caller".to_string(),
            value: json!(r),
        };
        let t = Instant::now();
        let (_, generation) =
            block_on(s.transact_deltas_published(author(), vec![delta], SystemTime::now()))
                .expect("published edit");
        published.push(t.elapsed());
        assert!(!generation.is_empty());
        assert_ne!(
            s.operation_revision().expect("revision"),
            before,
            "the edit moves the revision"
        );
        let t = Instant::now();
        block_on(s.publish_resident_checkpoint()).expect("checkpoint publishes");
        checkpoints.push(t.elapsed());
    }
    row(n, "caller.operation_revision", revs);
    row(n, "caller.transact_deltas_published", published);
    row(n, "caller.publish_resident_checkpoint", checkpoints);
}

/// Publication into a `DirectoryBackend`: a first publish into an empty
/// directory, the same graph again, and a graph with one facet changed.
fn directory(n: usize, graph: &Graph, root: &std::path::Path) {
    let dir = root.join(format!("publish-{n}"));
    let _ = std::fs::remove_dir_all(&dir);
    let backend = Counting::new(muniment::DirectoryBackend::open(&dir).expect("directory opens"));
    let store = || AddressableGraphStore::new(backend.clone(), uuid::Uuid::from_u128(0xd1e));
    let mut changed = graph.clone();
    let key = changed.nodes().next().map(|(k, _)| k).expect("a node");
    let _result = kernel::graph::apply::apply_graph_delta(
        &mut changed,
        GraphDelta::SetNodeFacet {
            key,
            facet: "publish.dir.control".to_string(),
            value: json!(true),
        },
    );
    let mut generations = vec![];
    let mut writes = vec![];
    for (name, g) in [("first", graph), ("again", graph), ("changed", &changed)] {
        let t = Instant::now();
        generations.push(block_on(store().write_recorded_graph(g)).expect("publishes to disk"));
        row(n, &format!("dir_{name}_total"), vec![t.elapsed()]);
        writes.push(backend.last());
        info(n, &format!("dir_{name}_writes"), backend.last());
        let reader = block_on(store().open(Default::default())).expect("reader opens");
        assert_eq!(reader.generation(), generations.last().unwrap(), "the reader sees the publication");
        assert_eq!(reader.graph().node_count(), g.node_count(), "the reader holds every node");
    }
    assert_eq!(generations[0], generations[1], "the same graph publishes the same generation");
    assert_ne!(generations[0], generations[2], "control: a changed graph publishes another");
    assert_eq!(writes[1], 1, "the same graph again writes only the head");
    assert!(writes[2] <= 6, "one facet changed writes only what changed: {}", writes[2]);
    assert!(writes[0] >= 2 * n, "the first publication writes every record: {}", writes[0]);
    ok(n, "dir_publications_read_back");
    drop(backend);
    let _ = std::fs::remove_dir_all(&dir);
}
