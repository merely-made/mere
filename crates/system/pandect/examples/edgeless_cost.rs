// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! THROWAWAY (engine split D175 measurement, branch edge-index-drop-measure).
//!
//! The edge-index assessment's bench (`edgeidx_cost`, Mere `d46cc77ff`) on the
//! landed code: the chain graph at `n`, `EDGE_ROUNDS` rounds (default 4) of
//! insert, withdraw, undo, append and an accepted note, each published by
//! `write_recorded_graph` on a single-owner store, so D173's collection runs.
//! A counting backend records each committed batch: record puts, all puts,
//! bytes put, deletes. After each publication a fresh full reader must give
//! the writer's edge columns and graph state.
//!
//! `EDGE_DIR=<path>` repeats it in a `DirectoryBackend` for times.
//!
//! `cargo run --release -p pandect --example edgeless_cost -- 10000`

use kernel::graph::apply::{GraphDelta, add_node, apply_graph_delta};
use kernel::graph::{Author, Graph, ResourceNode, SemanticStatementSpec};
use kernel::persistence::{PersistedResourceFacet, PersistedResourceRecord};
use kernel::types::NodeProperty;
use muniment::{Backend, DirectoryBackend, MemoryBackend, StoreError, TransactFn, WriteOp};
use pandect::addressable_graph::AddressableGraphStore;
use pollster::block_on;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use uuid::Uuid;

const NEXT: &str = "https://example.test/vocab#next";
const SEE: &str = "https://example.test/vocab#see";
const GRAPH: u128 = 0xd175;

#[derive(Clone)]
struct Counting<B> {
    inner: B,
    batches: Arc<Mutex<Vec<Vec<WriteOp>>>>,
}
#[async_trait::async_trait]
impl<B: Backend + Clone + Send + Sync + 'static> Backend for Counting<B> {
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
        self.batches.lock().unwrap().push(ops.to_vec());
        self.inner.apply(ops).await
    }
    fn single_owner(&self) -> bool {
        self.inner.single_owner()
    }
    async fn transact(&self, f: TransactFn) -> Result<(), StoreError> {
        let batches = self.batches.clone();
        self.inner
            .transact(Box::new(move |reader| {
                let ops = f(reader);
                batches.lock().unwrap().push(ops.clone());
                ops
            }))
            .await
    }
}

fn author() -> Author {
    Author::person("edgeless-bench").via("edgeless-bench")
}

fn spec(predicate: &str) -> SemanticStatementSpec {
    SemanticStatementSpec {
        predicate: predicate.into(),
        ..Default::default()
    }
}

fn build(n: usize) -> Graph {
    let mut graph = Graph::new();
    graph.write_as(author(), |g| {
        let keys: Vec<_> = (0..n)
            .map(|i| {
                add_node(
                    g,
                    Some(Uuid::from_u128(i as u128 + 1)),
                    format!("https://n.test/{i}"),
                    Default::default(),
                )
            })
            .collect();
        for i in 0..n {
            g.assert_semantic_statement(keys[i], keys[(i + 1) % n], spec(NEXT))
                .expect("chain statement");
            g.append_node_properties(
                keys[i],
                vec![NodeProperty::new(
                    "https://schema.org/position".to_string(),
                    i.to_string(),
                )],
            );
        }
    });
    graph
}

fn resource_of(g: &Graph, k: usize, n: usize) -> Uuid {
    let key = g
        .get_node_key_by_id(Uuid::from_u128((k % n) as u128 + 1))
        .expect("chain node");
    g.shown_resource_id(key).expect("shown resource")
}

fn pairs(g: &Graph) -> BTreeSet<(Uuid, Uuid)> {
    g.to_snapshot_at(0)
        .resource_edges
        .iter()
        .map(|e| {
            (
                Uuid::parse_str(&e.from_node_id).unwrap(),
                Uuid::parse_str(&e.to_node_id).unwrap(),
            )
        })
        .collect()
}

fn position(g: &Graph, pair: (Uuid, Uuid)) -> String {
    let all = pairs(g);
    format!("{}/{}", all.iter().take_while(|p| **p < pair).count(), all.len())
}

/// Edit `i` of the cycle, the assessment's sequence; its name and where its
/// pair sorts.
fn edit(
    g: &mut Graph,
    inserted: &mut Option<((Uuid, Uuid), String)>,
    i: usize,
    n: usize,
) -> (&'static str, String) {
    match i % 5 {
        0 => {
            let mut k = i * 104_729 + 3;
            loop {
                let (from, to) = (resource_of(g, k, n), resource_of(g, k * 7 + 11, n));
                if from != to && !pairs(g).contains(&(from, to)) {
                    let (_, done) = g
                        .write_as(author(), |g| {
                            g.try_assert_semantic_statement_by_resource_ids(from, to, spec(SEE))
                        })
                        .expect("insert applies");
                    *inserted = Some(((from, to), done.statement_id));
                    return ("insert", position(g, (from, to)));
                }
                k += 1;
            }
        },
        1 => {
            let (pair, id) = inserted.clone().expect("an insert");
            assert!(
                g.write_as(author(), |g| g.withdraw_semantic_assertion(&id, Some(1), None)),
                "withdraw applies"
            );
            ("withdraw", position(g, pair))
        },
        2 => {
            let ((from, to), _) = inserted.take().expect("an insert");
            let at = position(g, (from, to));
            let _ = g.write_as(author(), |g| {
                apply_graph_delta(
                    g,
                    GraphDelta::ReplaySetResourceEdgesByIds {
                        from_resource_id: from,
                        to_resource_id: to,
                        edges: vec![],
                    },
                )
            });
            assert!(!pairs(g).contains(&(from, to)), "undo removed the pair");
            ("undo", at)
        },
        3 => {
            let all: BTreeSet<Uuid> = g
                .to_snapshot_at(0)
                .resources
                .iter()
                .map(|r| ResourceNode::for_term(&r.canonical_iri).id())
                .collect();
            let held = pairs(g);
            for from in all.iter().rev() {
                let top = held
                    .iter()
                    .filter(|(f, _)| f == from)
                    .map(|(_, t)| *t)
                    .max();
                if let Some(to) = all
                    .iter()
                    .find(|t| *t != from && top.is_none_or(|top| **t > top))
                {
                    let (from, to) = (*from, *to);
                    g.write_as(author(), |g| {
                        g.try_assert_semantic_statement_by_resource_ids(from, to, spec(SEE))
                    })
                    .expect("append applies");
                    return ("append", position(g, (from, to)));
                }
            }
            panic!("no appendable pair");
        },
        _ => {
            let id = Uuid::from_u128(0x5eed_0000 + i as u128);
            let ledger = format!("https://ledger.test/op/{i}");
            let resource_id = ResourceNode::for_term(&ledger).id();
            g.write_as(author(), |g| {
                for delta in [
                    GraphDelta::AddNode {
                        id: Some(id),
                        url: format!("https://note.test/{i}"),
                        position: euclid::point2(0.0, 0.0),
                    },
                    GraphDelta::ReplaySetNodeTitleById {
                        node_id: id,
                        title: "Evidence brief".into(),
                    },
                    GraphDelta::ReplaySetNodeBodyById {
                        node_id: id,
                        body: Some(format!("note {i} body")),
                    },
                    GraphDelta::ReplaySetResourceRecordById {
                        resource_id,
                        record: Some(PersistedResourceRecord {
                            canonical_iri: ledger.clone(),
                            facets: vec![PersistedResourceFacet {
                                facet: "https://example.test/operation".into(),
                                value_json: format!("{{\"op\":{i}}}"),
                            }],
                        }),
                    },
                ] {
                    let _ = apply_graph_delta(g, delta);
                }
            });
            ("note", "-".into())
        },
    }
}

#[derive(Default, Clone, Copy)]
struct Batch {
    record_puts: usize,
    puts: usize,
    put_bytes: usize,
    record_put_bytes: usize,
    deletes: usize,
}

fn count(ops: &[WriteOp]) -> Batch {
    let mut b = Batch::default();
    for op in ops {
        match op {
            WriteOp::Put { key, value } => {
                b.puts += 1;
                b.put_bytes += value.len();
                if key.contains("/nodes/") {
                    b.record_puts += 1;
                    b.record_put_bytes += value.len();
                }
            },
            WriteOp::Delete { .. } => b.deletes += 1,
        }
    }
    b
}

fn state(g: &Graph) -> Vec<u8> {
    serde_json::to_vec(&(g.to_snapshot_at(0), g.facets())).expect("state")
}

fn columns(g: &Graph) -> Vec<u8> {
    let s = g.to_snapshot_at(0);
    serde_json::to_vec(&(&s.edges, &s.resource_edges)).expect("columns")
}

fn ms(d: Duration) -> String {
    format!("{:.1}", d.as_secs_f64() * 1000.0)
}

fn median(mut v: Vec<Duration>) -> String {
    v.sort();
    format!("{} ({}..{})", ms(v[v.len() / 2]), ms(v[0]), ms(v[v.len() - 1]))
}

fn run<B: Backend + Clone + Send + Sync + 'static>(n: usize, base: &Graph, label: &str, inner: B, check: bool) {
    let rounds = std::env::var("EDGE_ROUNDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4usize);
    let backend = Counting {
        inner,
        batches: Default::default(),
    };
    let store = AddressableGraphStore::new(backend.clone(), Uuid::from_u128(GRAPH));
    let t = Instant::now();
    block_on(store.write_recorded_graph(base)).expect("seed publishes");
    let seed = count(backend.batches.lock().unwrap().last().unwrap());
    println!(
        "{n}\t{label}\tseed\trecord_puts {}\tput_bytes {}\tms {}",
        seed.record_puts,
        seed.put_bytes,
        ms(t.elapsed())
    );
    println!("{n}\t{label}\tpub\tedit\tpair_at\trecord_puts\tputs\tput_bytes\trecord_put_bytes\tdeletes\tpublish_ms\treader_ms");
    let mut g = base.clone();
    let mut inserted = None;
    let mut totals: BTreeMap<&str, (Vec<Batch>, Vec<Duration>)> = BTreeMap::new();
    for i in 0..rounds * 5 {
        let (name, at) = edit(&mut g, &mut inserted, i, n);
        let t = Instant::now();
        block_on(store.write_recorded_graph(&g)).expect("publishes");
        let took = t.elapsed();
        let b = count(backend.batches.lock().unwrap().last().unwrap());
        let mut reader = String::from("-");
        if check {
            let t = Instant::now();
            let view = block_on(
                AddressableGraphStore::new(backend.clone(), Uuid::from_u128(GRAPH))
                    .open(Default::default()),
            )
            .expect("reader opens");
            reader = ms(t.elapsed());
            assert!(columns(view.graph()) == columns(&g), "pub {i} {name}: columns differ");
            assert!(state(view.graph()) == state(&g), "pub {i} {name}: state differs");
        }
        println!(
            "{n}\t{label}\t{i}\t{name}\t{at}\t{}\t{}\t{}\t{}\t{}\t{}\t{reader}",
            b.record_puts, b.puts, b.put_bytes, b.record_put_bytes, b.deletes, ms(took)
        );
        let entry = totals.entry(name).or_default();
        entry.0.push(b);
        entry.1.push(took);
    }
    println!("{n}\t{label}\tsummary\tedit\tpubs\tmean_record_puts\tmean_puts\tmean_put_bytes\tmean_deletes\tpublish_ms_median(min..max)");
    for (name, (batches, times)) in totals {
        let k = batches.len() as f64;
        let mean = |f: fn(&Batch) -> usize| batches.iter().map(f).sum::<usize>() as f64 / k;
        println!(
            "{n}\t{label}\tsummary\t{name}\t{}\t{:.1}\t{:.1}\t{:.0}\t{:.1}\t{}",
            batches.len(),
            mean(|b| b.record_puts),
            mean(|b| b.puts),
            mean(|b| b.put_bytes),
            mean(|b| b.deletes),
            median(times)
        );
    }
    if check {
        let held: Vec<String> = block_on(backend.list(&format!("graphs/{}/resident/v1/", Uuid::from_u128(GRAPH)))).unwrap();
        println!("{n}\t{label}\tkeys_held_after\t{}", held.len());
    }
}

fn main() {
    let dir = std::env::var("EDGE_DIR").ok();
    for n in std::env::args().skip(1).filter_map(|a| a.parse::<usize>().ok()) {
        let base = build(n);
        let s = base.to_snapshot_at(0);
        println!(
            "{n}\tgraph\tsurfaces {}\tresources {}\tsurface_edges {}\tresource_edges {}",
            s.nodes.len(),
            s.resources.len(),
            s.edges.len(),
            s.resource_edges.len()
        );
        run(n, &base, "memory", MemoryBackend::new(), true);
        if let Some(dir) = &dir {
            let path = std::path::PathBuf::from(dir).join(format!("edgeless-{n}"));
            let _ = std::fs::remove_dir_all(&path);
            run(n, &base, "directory", DirectoryBackend::open(&path).expect("directory opens"), false);
        }
    }
}
