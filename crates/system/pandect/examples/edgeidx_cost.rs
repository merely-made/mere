// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! DROPPABLE (engine split D173 edge-index assessment).
//!
//! On the chain graph at `n` (`n` Surfaces each showing a Resource, a `next`
//! statement from each Resource to the next and one closing it, a literal
//! property on each Surface: history_cost's shape built without a session),
//! `EDGE_ROUNDS` rounds (default 4) of five publications each:
//!
//! - `insert`: a statement on a new pair between two existing Resources;
//! - `withdraw`: that statement withdrawn (it stays as a tombstone);
//! - `undo`: that pair's edges set to none (the edge leaves the column);
//! - `append`: a statement on a new pair that sorts after every pair;
//! - `note`: an accepted note (new Surface and ledger Resource, no edge).
//!
//! Each publication runs on two stores, records with the snapshot index
//! (main) and without it (the candidate, catalog version 2). Per publication:
//! the writes D171's skip leaves, the keys the new head stops naming (D173's
//! deletes) and their bytes, and which records were rewritten; after each, a
//! fresh full reader must rebuild the writer's exact edge columns and graph
//! state. Then a migration (an indexed store republished plain), a dual read
//! (indexed records read through the pair rebuild), and two controls: the
//! reader against the graph before the last edit, and a broken pair order.
//!
//! `EDGE_DIR=<path>` repeats both stores in a `DirectoryBackend` for timings.
//!
//! `cargo run --release -p pandect --example edgeidx_cost -- 1000 10000`

use kernel::graph::apply::{GraphDelta, add_node, apply_graph_delta};
use kernel::graph::{Author, Graph, ResourceNode, SemanticStatementSpec};
use kernel::persistence::{PersistedResourceFacet, PersistedResourceRecord};
use kernel::types::NodeProperty;
use muniment::{Backend, DirectoryBackend, MemoryBackend, WriteOp};
use pandect::addressable_graph::{AddressableGraphStore, edgeidx};
use pollster::block_on;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::{Duration, Instant};
use uuid::Uuid;

const NEXT: &str = "https://example.test/vocab#next";
const SEE: &str = "https://example.test/vocab#see";
const GRAPH: u128 = 0xd173;

fn author() -> Author {
    Author::person("edgeidx-bench").via("edgeidx-bench")
}

fn spec(predicate: &str) -> SemanticStatementSpec {
    SemanticStatementSpec {
        predicate: predicate.into(),
        ..Default::default()
    }
}

fn build(n: usize) -> Graph {
    let mut graph = Graph::new();
    graph
        .write_as(author(), |g| {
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

/// Position of `pair` in the sorted pair column, and the column's length.
fn position(g: &Graph, pair: (Uuid, Uuid)) -> (usize, usize) {
    let all = pairs(g);
    (all.iter().take_while(|p| **p < pair).count(), all.len())
}

struct Cycle {
    inserted: Option<((Uuid, Uuid), String)>,
}

/// Apply edit `i` of the cycle; returns its name and where its pair sorts.
fn edit(g: &mut Graph, c: &mut Cycle, i: usize, n: usize) -> (&'static str, String) {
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
                    c.inserted = Some(((from, to), done.statement_id));
                    let (at, of) = position(g, (from, to));
                    return ("insert", format!("{at}/{of}"));
                }
                k += 1;
            }
        },
        1 => {
            let ((pair, id)) = c.inserted.clone().expect("an insert");
            assert!(
                g.write_as(author(), |g| g.withdraw_semantic_assertion(&id, Some(1), None)),
                "withdraw applies"
            );
            let (at, of) = position(g, pair);
            ("withdraw", format!("{at}/{of}"))
        },
        2 => {
            let ((from, to), _) = c.inserted.take().expect("an insert");
            let (at, of) = position(g, (from, to));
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
            ("undo", format!("{at}/{of}"))
        },
        3 => {
            // A new pair after every pair: from the greatest Resource to one
            // above every target it already has.
            let all: BTreeSet<Uuid> = g.to_snapshot_at(0)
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
                    let (at, of) = position(g, (from, to));
                    return ("append", format!("{at}/{of}"));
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

/// One store's view of what its head names: key -> value length.
type Named = HashMap<String, usize>;

fn named(ops: &[WriteOp]) -> Named {
    ops.iter()
        .filter_map(|op| match op {
            WriteOp::Put { key, value } if !key.ends_with("/head") => {
                Some((key.clone(), value.len()))
            },
            _ => None,
        })
        .collect()
}

fn address_of(key: &str) -> Option<String> {
    // .../nodes/<layer>/<uuid>/<digest>
    let i = key.find("/nodes/")?;
    let rest = &key[i + 7..];
    let cut = rest.rfind('/')?;
    Some(rest[..cut].to_owned())
}

#[derive(Default)]
struct Delta {
    puts: usize,
    record_puts: usize,
    put_bytes: usize,
    gone: usize,
    gone_records: usize,
    gone_bytes: usize,
    rewritten: BTreeSet<String>,
}

fn delta(before: &Named, after: &Named) -> Delta {
    let mut d = Delta::default();
    for (k, len) in after {
        if !before.contains_key(k) {
            d.puts += 1;
            d.put_bytes += len;
            if let Some(a) = address_of(k) {
                d.record_puts += 1;
                d.rewritten.insert(a);
            }
        }
    }
    for (k, len) in before {
        if !after.contains_key(k) {
            d.gone += 1;
            d.gone_bytes += len;
            if address_of(k).is_some() {
                d.gone_records += 1;
            }
        }
    }
    d
}

fn state(g: &Graph) -> Vec<u8> {
    serde_json::to_vec(&(g.to_snapshot_at(0), g.facets())).expect("state")
}

fn columns(g: &Graph) -> Vec<u8> {
    let s = g.to_snapshot_at(0);
    serde_json::to_vec(&(&s.edges, &s.resource_edges)).expect("columns")
}

/// A fresh full reader: (columns it materialized, its graph state, open time).
fn read<B: Backend + Clone>(b: &B) -> Result<(Vec<u8>, Vec<u8>, Duration), String> {
    let t = Instant::now();
    let view = block_on(AddressableGraphStore::new(b.clone(), Uuid::from_u128(GRAPH)).open(Default::default()))
        .map_err(|e| e.to_string())?;
    let elapsed = t.elapsed();
    let last = edgeidx::take_last().ok_or("no columns")?;
    Ok((last, state(view.graph()), elapsed))
}

struct Store<B> {
    backend: B,
    plain: bool,
    head: Named,
}

impl<B: Backend + Clone> Store<B> {
    fn publish(&mut self, g: &Graph) -> (Delta, Duration) {
        edgeidx::set_plain(self.plain);
        let store = AddressableGraphStore::new(self.backend.clone(), Uuid::from_u128(GRAPH));
        let t = Instant::now();
        let prepared = store.prepare_recorded_graph(g).expect("prepares");
        let next = named(prepared.ops());
        drop(prepared);
        block_on(store.write_recorded_graph(g)).expect("publishes");
        let took = t.elapsed();
        let d = delta(&self.head, &next);
        self.head = next;
        edgeidx::set_plain(false);
        (d, took)
    }
}

fn seed<B: Backend + Clone>(b: &B, g: &Graph, plain: bool) -> Named {
    edgeidx::set_plain(plain);
    let store = AddressableGraphStore::new(b.clone(), Uuid::from_u128(GRAPH));
    let prepared = store.prepare_recorded_graph(g).expect("prepares");
    let ops = prepared.ops();
    let (records, tail) = ops.split_at(ops.len() - 2);
    for chunk in records.chunks(500) {
        block_on(b.apply(chunk)).expect("seed chunk");
    }
    block_on(b.apply(tail)).expect("seed head");
    edgeidx::set_plain(false);
    named(ops)
}

fn info(n: usize, name: &str, value: impl std::fmt::Display) {
    println!("{n}\t{name}\t{value}");
}

fn ms(d: Duration) -> String {
    format!("{:.1}", d.as_secs_f64() * 1000.0)
}

fn median(mut v: Vec<Duration>) -> String {
    if v.is_empty() {
        return "-".into();
    }
    v.sort();
    format!("{} ({}..{})", ms(v[v.len() / 2]), ms(v[0]), ms(v[v.len() - 1]))
}

fn run<B: Backend + Clone>(n: usize, base: &Graph, label: &str, make: &dyn Fn(bool) -> B, check: bool) {
    let rounds = std::env::var("EDGE_ROUNDS").ok().and_then(|v| v.parse().ok()).unwrap_or(4usize);
    let mut stores: Vec<Store<B>> = [false, true]
        .into_iter()
        .map(|plain| {
            let backend = make(plain);
            let t = Instant::now();
            let head = seed(&backend, base, plain);
            info(n, &format!("{label}_seed_ms_{}", if plain { "plain" } else { "indexed" }), ms(t.elapsed()));
            Store { backend, plain, head }
        })
        .collect();
    let bytes = |s: &Store<B>| s.head.values().sum::<usize>();
    info(n, &format!("{label}_live_bytes_indexed"), bytes(&stores[0]));
    info(n, &format!("{label}_live_bytes_plain"), bytes(&stores[1]));
    let records = |s: &Store<B>| s.head.keys().filter(|k| address_of(k).is_some()).count();
    info(n, &format!("{label}_live_records"), records(&stores[0]));
    println!("{n}\t{label}\tpub\tedit\tpair_at\tmode\tputs\trecord_puts\tput_bytes\tsuperseded\tsuperseded_records\tsuperseded_bytes\tpublish_ms\treader_ms");
    let mut g = base.clone();
    let mut prev = base.clone();
    let mut cycle = Cycle { inserted: None };
    let mut totals: BTreeMap<(&str, bool), (usize, usize, usize, usize, Vec<Duration>)> = BTreeMap::new();
    let mut spurious: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    let mut opens: [Vec<Duration>; 2] = [vec![], vec![]];
    for i in 0..rounds * 5 {
        prev = g.clone();
        let (name, at) = edit(&mut g, &mut cycle, i, n);
        let want_columns = if check { columns(&g) } else { vec![] };
        let want_state = if check { state(&g) } else { vec![] };
        let mut rewritten = vec![];
        for (m, s) in stores.iter_mut().enumerate() {
            let (d, took) = s.publish(&g);
            let mut reader = String::from("-");
            if check {
                let (cols, st, open) = read(&s.backend).expect("reader opens");
                assert!(cols == want_columns, "{label} pub {i} {name} plain={}: columns differ", s.plain);
                assert!(st == want_state, "{label} pub {i} {name} plain={}: state differs", s.plain);
                opens[m].push(open);
                reader = ms(open);
            }
            println!(
                "{n}\t{label}\t{i}\t{name}\t{at}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{reader}",
                if s.plain { "plain" } else { "indexed" },
                d.puts, d.record_puts, d.put_bytes, d.gone, d.gone_records, d.gone_bytes, ms(took)
            );
            let t = totals.entry((name, s.plain)).or_default();
            t.0 += d.record_puts;
            t.1 += d.puts;
            t.2 += d.gone_bytes;
            t.3 += 1;
            t.4.push(took);
            rewritten.push(d.rewritten);
        }
        // Records rewritten with the index and not without it: their content
        // is unchanged, so a RecordUnchanged observation of them goes Stale.
        let extra = rewritten[0].difference(&rewritten[1]).count();
        let missing = rewritten[1].difference(&rewritten[0]).count();
        assert_eq!(missing, 0, "plain never rewrites a record indexed does not");
        spurious.entry(name).or_default().push(extra);
    }
    println!("{n}\t{label}\tsummary\tedit\tmode\tpubs\tmean_record_puts\tmean_puts\tmean_superseded_bytes\tpublish_ms_median(min..max)\tmean_spurious_records");
    for ((name, plain), (rp, p, gb, count, times)) in totals {
        let sp = &spurious[name];
        println!(
            "{n}\t{label}\tsummary\t{name}\t{}\t{count}\t{:.1}\t{:.1}\t{:.0}\t{}\t{}",
            if plain { "plain" } else { "indexed" },
            rp as f64 / count as f64,
            p as f64 / count as f64,
            gb as f64 / count as f64,
            median(times),
            if plain { "-".into() } else { format!("{:.1}", sp.iter().sum::<usize>() as f64 / sp.len() as f64) },
        );
    }
    if check {
        info(n, &format!("{label}_reader_open_indexed_ms"), median(opens[0].clone()));
        info(n, &format!("{label}_reader_open_plain_ms"), median(opens[1].clone()));
        // Control: the reader does not match the graph before the last edit.
        let (cols, st, _) = read(&stores[1].backend).expect("reader opens");
        assert!(st != state(&prev) || cols != columns(&prev), "changed-graph control");
        info(n, &format!("{label}_control_changed_graph"), "differs ok");
        // Control: a broken pair order is caught.
        edgeidx::set_break(true);
        let broken = read(&stores[1].backend).map(|(c, _, _)| c);
        edgeidx::set_break(false);
        assert!(broken.as_ref().is_ok_and(|c| *c != columns(&g)), "broken order control");
        info(n, &format!("{label}_control_broken_order"), "differs ok");
        // Dual read: the indexed store read through the pair rebuild.
        edgeidx::set_pair_read(true);
        let (cols, st, _) = read(&stores[0].backend).expect("dual read opens");
        edgeidx::set_pair_read(false);
        assert!(cols == columns(&g) && st == state(&g), "dual read");
        info(n, &format!("{label}_dual_read_indexed_records"), "equal ok");
        // Migration: republish the indexed store without the index.
        let mut migrating = Store {
            backend: stores[0].backend.clone(),
            plain: true,
            head: stores[0].head.clone(),
        };
        let (d, took) = migrating.publish(&g);
        let (cols, st, _) = read(&migrating.backend).expect("migrated reader opens");
        assert!(cols == columns(&g) && st == state(&g), "migrated read");
        info(
            n,
            &format!("{label}_migration"),
            format!(
                "record_puts {} puts {} put_bytes {} superseded {} superseded_bytes {} publish_ms {} of {} records",
                d.record_puts, d.puts, d.put_bytes, d.gone, d.gone_bytes, ms(took), records(&migrating)
            ),
        );
    }
}

fn main() {
    let dir = std::env::var("EDGE_DIR").ok();
    for n in std::env::args().skip(1).filter_map(|a| a.parse::<usize>().ok()) {
        let t = Instant::now();
        let base = build(n);
        info(n, "build_ms", ms(t.elapsed()));
        let s = base.to_snapshot_at(0);
        info(n, "surfaces", s.nodes.len());
        info(n, "resources", s.resources.len());
        info(n, "surface_edges", s.edges.len());
        info(n, "resource_edges", s.resource_edges.len());
        run(n, &base, "memory", &|_| MemoryBackend::new(), true);
        if let Some(dir) = &dir {
            let root = std::path::PathBuf::from(dir);
            run(
                n,
                &base,
                "directory",
                &|plain| {
                    let path = root.join(format!("edgeidx-{n}-{}", if plain { "plain" } else { "indexed" }));
                    let _ = std::fs::remove_dir_all(&path);
                    DirectoryBackend::open(&path).expect("directory opens")
                },
                std::env::var("EDGE_DIR_CHECK").is_ok(),
            );
        }
    }
}
