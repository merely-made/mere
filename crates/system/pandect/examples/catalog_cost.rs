// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! DROPPABLE (catalog assessment, branch catalog-assess).
//!
//! The edgeless bench (Mere `3e0dfb227`) with the catalog measured: the chain
//! graph at `n`, `EDGE_ROUNDS` rounds (default 4) of insert, withdraw, undo,
//! append and an accepted note, each published by `write_recorded_graph` on a
//! single-owner store, so collection runs. Per publication: catalog bytes
//! put (keys under `catalog/` and `rows/`), record bytes, the prepare's
//! phases, the commit, and a fresh full reader's phases. After each
//! publication the reader must give the writer's graph and the store must
//! hold exactly the keys the head names. Negative controls at the end: a
//! stray key must fail the exact-keys check, and a changed byte in, then the
//! deletion of, a catalog key the head names must fail the reader.
//!
//! `EDGE_DIR=<path>` repeats it in a `DirectoryBackend` (times only unless
//! `CAT_CHECK=1`); `CAT_MEMORY=0` skips the in-memory run.
//!
//! `cargo run --release -p pandect --example catalog_cost -- 1000 10000`

use kernel::graph::apply::{GraphDelta, add_node, apply_graph_delta};
use kernel::graph::{Author, Graph, ResourceNode, SemanticStatementSpec};
use kernel::persistence::{PersistedResourceFacet, PersistedResourceRecord};
use kernel::types::NodeProperty;
use muniment::{Backend, DirectoryBackend, MemoryBackend, StoreError, TransactFn, WriteOp};
use pandect::addressable_graph::{AddressableGraphStore, diag};
use pollster::block_on;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use uuid::Uuid;

const NEXT: &str = "https://example.test/vocab#next";
const SEE: &str = "https://example.test/vocab#see";
const GRAPH: u128 = 0xca7a;

fn author() -> Author {
    Author::person("catalog-bench").via("catalog-bench")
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

#[derive(Default, Clone, Copy)]
struct Batch {
    record_puts: usize,
    record_bytes: usize,
    catalog_puts: usize,
    catalog_bytes: usize,
    puts: usize,
    put_bytes: usize,
    deletes: usize,
}

fn is_catalog(key: &str) -> bool {
    key.contains("/catalog/") || key.contains("/rows/")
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
                    b.record_bytes += value.len();
                } else if is_catalog(key) {
                    b.catalog_puts += 1;
                    b.catalog_bytes += value.len();
                }
            },
            WriteOp::Delete { .. } => b.deletes += 1,
        }
    }
    b
}

/// Each top-level field's encoded bytes, summed over the catalog puts.
fn fields(ops: &[WriteOp]) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    for op in ops {
        let WriteOp::Put { key, value } = op else {
            continue;
        };
        if !is_catalog(key) {
            continue;
        }
        let kind = if key.contains("/rows/") { "chunk" } else { "root" };
        *out.entry(format!("{kind}.total")).or_default() += value.len();
        *out.entry(format!("{kind}.count")).or_default() += 1;
        match serde_json::from_slice(value) {
            Ok(serde_json::Value::Object(map)) => {
                for (name, v) in map {
                    let len = serde_json::to_vec(&v).unwrap().len();
                    *out.entry(format!("{kind}.{name}")).or_default() += len;
                }
            },
            Ok(serde_json::Value::Array(rows)) => {
                *out.entry(format!("{kind}.rows")).or_default() += rows.len();
            },
            _ => {},
        }
    }
    out
}

fn state(g: &Graph) -> Vec<u8> {
    serde_json::to_vec(&(g.to_snapshot_at(0), g.facets())).expect("state")
}

fn ms(d: Duration) -> String {
    format!("{:.1}", d.as_secs_f64() * 1000.0)
}

fn nms(ns: u128) -> String {
    format!("{:.1}", ns as f64 / 1e6)
}

fn median(mut v: Vec<f64>) -> String {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    format!("{:.1} ({:.1}..{:.1})", v[v.len() / 2], v[0], v[v.len() - 1])
}

fn prefix() -> String {
    format!("graphs/{}/resident/v1/", Uuid::from_u128(GRAPH))
}

/// Keys held under the graph's prefix that the head does not name, and keys
/// it names that are missing; `head`, `policy` and `swept` aside.
fn exact<B: Backend + Clone + Send + Sync + 'static>(backend: &B) -> (usize, usize) {
    let store = AddressableGraphStore::new(backend.clone(), Uuid::from_u128(GRAPH));
    let named: BTreeSet<String> = block_on(store.diag_head_keys())
        .unwrap()
        .into_iter()
        .collect();
    let p = prefix();
    let aside = [format!("{p}head"), format!("{p}policy"), format!("{p}swept")];
    let held: BTreeSet<String> = block_on(backend.list(&p))
        .unwrap()
        .into_iter()
        .filter(|k| !aside.contains(k))
        .collect();
    (
        held.difference(&named).count(),
        named.difference(&held).count(),
    )
}

fn open<B: Backend + Clone + Send + Sync + 'static>(backend: &B) -> Result<Graph, StoreError> {
    let view = block_on(
        AddressableGraphStore::new(backend.clone(), Uuid::from_u128(GRAPH))
            .open(Default::default()),
    )?;
    Ok(view.graph().clone())
}

type Row = (Batch, f64, diag::Timings, f64, diag::Timings);

fn run<B: Backend + Clone + Send + Sync + 'static>(
    n: usize,
    base: &Graph,
    label: &str,
    inner: B,
    check: bool,
) {
    let rounds = std::env::var("EDGE_ROUNDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4usize);
    let backend = Counting {
        inner,
        batches: Default::default(),
    };
    let store = AddressableGraphStore::new(backend.clone(), Uuid::from_u128(GRAPH));
    diag::take();
    let t = Instant::now();
    block_on(store.write_recorded_graph(base)).expect("seed publishes");
    let took = t.elapsed();
    let ops = backend.batches.lock().unwrap().last().unwrap().clone();
    let seed = count(&ops);
    println!(
        "{n}\t{label}\tseed\trecord_puts {}\tcatalog_puts {}\tcatalog_bytes {}\tput_bytes {}\tms {}",
        seed.record_puts,
        seed.catalog_puts,
        seed.catalog_bytes,
        seed.put_bytes,
        ms(took)
    );
    for (name, bytes) in fields(&ops) {
        println!("{n}\t{label}\tfield\t{name}\t{bytes}");
    }
    if check {
        diag::take();
        let t = Instant::now();
        open(&backend).expect("seed reader opens");
        let r = diag::take();
        println!(
            "{n}\t{label}\tseed_reader\tms {}\tread_catalog {}\tselect {}\tmaterialize {}\tfootprint_enc {}",
            ms(t.elapsed()),
            nms(r.read_catalog),
            nms(r.select),
            nms(r.materialize),
            nms(r.footprint_encode)
        );
    }
    println!(
        "{n}\t{label}\tpub\tedit\trecord_puts\trecord_bytes\tcatalog_puts\tcatalog_bytes\tput_bytes\tdeletes\tpublish_ms\tprepare_ms\tsnapshot\treload\trecords\tcat_encode\tcat_hash\tcommit_ms\tdecide_head\tdecide_rest\treader_ms\tread_catalog\tselect\tmaterialize\tfootprint_enc\textra\tmissing"
    );
    let mut g = base.clone();
    let mut inserted = None;
    let mut rows: Vec<Row> = vec![];
    for i in 0..rounds * 5 {
        let (name, _) = edit(&mut g, &mut inserted, i, n);
        diag::take();
        let t = Instant::now();
        block_on(store.write_recorded_graph(&g)).expect("publishes");
        let took = t.elapsed();
        let w = diag::take();
        let b = count(backend.batches.lock().unwrap().last().unwrap());
        let prepare = w.snapshot + w.reload + w.records + w.catalog_encode + w.catalog_hash;
        let commit = took.as_nanos().saturating_sub(prepare);
        let mut reader = String::from("-");
        let mut r = diag::Timings::default();
        let (mut extra, mut missing) = (0, 0);
        if check {
            let t = Instant::now();
            let view = open(&backend).expect("reader opens");
            reader = ms(t.elapsed());
            r = diag::take();
            assert!(state(&view) == state(&g), "pub {i} {name}: state differs");
            (extra, missing) = exact(&backend);
            assert!(
                (extra, missing) == (0, 0),
                "pub {i} {name}: store holds {extra} unnamed, misses {missing}"
            );
        }
        println!(
            "{n}\t{label}\t{i}\t{name}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{reader}\t{}\t{}\t{}\t{}\t{extra}\t{missing}",
            b.record_puts,
            b.record_bytes,
            b.catalog_puts,
            b.catalog_bytes,
            b.put_bytes,
            b.deletes,
            ms(took),
            nms(prepare),
            nms(w.snapshot),
            nms(w.reload),
            nms(w.records),
            nms(w.catalog_encode),
            nms(w.catalog_hash),
            nms(commit),
            nms(w.decide_head),
            nms(w.decide_rest),
            nms(r.read_catalog),
            nms(r.select),
            nms(r.materialize),
            nms(r.footprint_encode)
        );
        rows.push((b, took.as_secs_f64() * 1e3, w, commit as f64 / 1e6, r));
    }
    summary(n, label, &rows, check);
    if check {
        controls(n, label, &backend);
    }
}

fn summary(n: usize, label: &str, rows: &[Row], check: bool) {
    let col = |f: &dyn Fn(&Row) -> f64| median(rows.iter().map(f).collect());
    let enc = |r: &Row| (r.2.catalog_encode + r.2.catalog_hash) as f64 / 1e6;
    let prep = |r: &Row| {
        (r.2.snapshot + r.2.reload + r.2.records + r.2.catalog_encode + r.2.catalog_hash) as f64
            / 1e6
    };
    let lines: Vec<(&str, String)> = vec![
        ("catalog_bytes", col(&|r| r.0.catalog_bytes as f64)),
        ("catalog_puts", col(&|r| r.0.catalog_puts as f64)),
        ("put_bytes", col(&|r| r.0.put_bytes as f64)),
        (
            "catalog_share_of_put_bytes_pct",
            col(&|r| 100.0 * r.0.catalog_bytes as f64 / r.0.put_bytes as f64),
        ),
        ("publish_ms", col(&|r| r.1)),
        ("prepare_ms", col(&prep)),
        ("cat_encode_plus_hash_ms", col(&enc)),
        ("cat_encode_plus_hash_share_of_publish_pct", col(&|r| 100.0 * enc(r) / r.1)),
        ("commit_ms", col(&|r| r.3)),
        ("commit_share_of_publish_pct", col(&|r| 100.0 * r.3 / r.1)),
        ("decide_head_ms", col(&|r| r.2.decide_head as f64 / 1e6)),
        ("decide_rest_ms", col(&|r| r.2.decide_rest as f64 / 1e6)),
    ];
    for (name, value) in lines {
        println!("{n}\t{label}\tsummary\t{name}\t{value}");
    }
    if check {
        let reads: Vec<(&str, String)> = vec![
            ("reader_read_catalog_ms", col(&|r| r.4.read_catalog as f64 / 1e6)),
            ("reader_select_ms", col(&|r| r.4.select as f64 / 1e6)),
            ("reader_materialize_ms", col(&|r| r.4.materialize as f64 / 1e6)),
            ("reader_footprint_encode_ms", col(&|r| r.4.footprint_encode as f64 / 1e6)),
        ];
        for (name, value) in reads {
            println!("{n}\t{label}\tsummary\t{name}\t{value}");
        }
    }
}

/// The negative controls: the checks above must be able to fail.
fn controls<B: Backend + Clone + Send + Sync + 'static>(n: usize, label: &str, backend: &B) {
    let store = AddressableGraphStore::new(backend.clone(), Uuid::from_u128(GRAPH));
    let named = block_on(store.diag_head_keys()).unwrap();
    let victim = named
        .iter()
        .find(|k| k.contains("/rows/"))
        .or_else(|| named.iter().find(|k| k.contains("/catalog/")))
        .unwrap()
        .clone();
    let p = prefix();
    let stray = format!("{p}rows/stray-control");
    block_on(backend.put(&stray, b"{}")).unwrap();
    let (extra, missing) = exact(backend);
    println!("{n}\t{label}\tcontrol\tstray key: exact check extra {extra} missing {missing} (must be 1 0)");
    assert_eq!((extra, missing), (1, 0), "stray control");
    block_on(backend.delete(&stray)).unwrap();
    let bytes = block_on(backend.get(&victim)).unwrap().unwrap();
    let mut bent = bytes.clone();
    let at = bent.len() / 2;
    bent[at] = if bent[at] == b'0' { b'1' } else { b'0' };
    block_on(backend.put(&victim, &bent)).unwrap();
    let bent_open = open(backend).err().map(|e| e.to_string());
    let short = victim.trim_start_matches(&p).to_owned();
    println!("{n}\t{label}\tcontrol\tchanged byte in {short}: reader {bent_open:?}");
    assert!(bent_open.is_some(), "changed-byte control opened");
    block_on(backend.delete(&victim)).unwrap();
    let gone = open(backend).err().map(|e| e.to_string());
    println!("{n}\t{label}\tcontrol\tdeleted {short}: reader {gone:?}");
    assert!(gone.is_some(), "deleted-key control opened");
    block_on(backend.put(&victim, &bytes)).unwrap();
    open(backend).expect("restored store opens");
    println!("{n}\t{label}\tcontrol\trestored: reader opens");
}

fn main() {
    let dir = std::env::var("EDGE_DIR").ok();
    let dir_check = std::env::var("CAT_CHECK").is_ok_and(|v| v == "1");
    let memory = std::env::var("CAT_MEMORY").map_or(true, |v| v != "0");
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
        if memory {
            run(n, &base, "memory", MemoryBackend::new(), true);
        }
        if let Some(dir) = &dir {
            let path = std::path::PathBuf::from(dir).join(format!("catalog-{n}"));
            let _ = std::fs::remove_dir_all(&path);
            let backend = DirectoryBackend::open(&path).expect("directory opens");
            run(n, &base, "directory", backend, dir_check);
            let _ = std::fs::remove_dir_all(&path);
        }
    }
}
