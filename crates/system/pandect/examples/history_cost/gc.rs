// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! DROPPABLE `gc` mode (engine split D171 assessment): superseded publication
//! records in a `DirectoryBackend`.
//!
//! On the chain graph at `n`, `GC_PUBS` publications (default 50) each apply
//! one edit of a five-step cycle: an accepted note (a new shown Surface with a
//! title, body and mime hint, plus a ledger Resource), a facet on an existing
//! node, a statement between two existing nodes, a navigation on an existing
//! node, and removing the facet set two steps before (the record's earlier
//! digest comes back). Two runs over fresh directories:
//!
//! - `keep`: skip held writes only, as D171 lands. Per publication: keys
//!   added and keys the previous head named that the new one does not, with
//!   their bytes. Then candidate (a), a sweep from the head: list, delete,
//!   reader opens.
//! - `collect`: candidate (b), each publication deletes in its own
//!   transaction what the previous head named and the new one does not.
//!   After every publication a fresh full reader opens and a long-lived
//!   reader refreshes; the files on disk must equal the head's named keys
//!   plus `head`. Negative control: deleting one record the head names must
//!   make a reader fail, and putting it back must let it open.
//!
//! `gclist` mode times `list` over a synthetic store laid out as a
//! publication of `n` Surfaces and `n` Resources (one directory per node).

use crate::{Built, build, info, ok, row, statement};
use kernel::graph::apply::{GraphDelta, apply_graph_delta};
use kernel::graph::{Graph, ResourceNode};
use kernel::persistence::{PersistedResourceFacet, PersistedResourceRecord};
use muniment::{Backend, DirectoryBackend};
use pandect::addressable_graph::{AddressableGraphStore, publish_phases};
use pollster::block_on;
use std::collections::HashSet;
use std::path::Path;
use std::time::{Duration, Instant};
use uuid::Uuid;

const GRAPH: u128 = 0x6c;

fn store(b: &DirectoryBackend) -> AddressableGraphStore<DirectoryBackend> {
    AddressableGraphStore::new(b.clone(), Uuid::from_u128(GRAPH))
}

/// The first publication, applied in chunks: muniment main checks each put
/// against every planned path, quadratic in one 2N-file batch (D171), and
/// this is setup, not what is measured. Records first, catalog and head last.
fn seed(b: &DirectoryBackend, graph: &Graph) -> String {
    let prepared = store(b).prepare_recorded_graph(graph).expect("prepares");
    let ops = prepared.ops();
    let (records, tail) = ops.split_at(ops.len() - 2);
    for chunk in records.chunks(500) {
        block_on(b.apply(chunk)).expect("seed chunk");
    }
    block_on(b.apply(tail)).expect("seed head");
    prepared.generation().to_owned()
}

/// Apply edit `i` of the cycle to `g`.
fn edit(g: &mut Graph, i: usize, n: usize) -> &'static str {
    let node = |k: usize| Uuid::from_u128((k % n) as u128 + 1);
    let key = |g: &Graph, k: usize| g.get_node_key_by_id(node(k)).expect("chain node");
    match i % 5 {
        0 => {
            let id = Uuid::from_u128(0x5eed_0000 + i as u128);
            let ledger = format!("https://ledger.test/op/{i}");
            let resource_id = ResourceNode::for_term(&ledger).id();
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
                GraphDelta::ReplaySetNodeMimeHintById {
                    node_id: id,
                    mime_hint: Some("text/djot".into()),
                },
                GraphDelta::ReplaySetResourceRecordById {
                    resource_id,
                    record: Some(PersistedResourceRecord {
                        canonical_iri: ledger,
                        facets: vec![PersistedResourceFacet {
                            facet: "https://example.test/operation".into(),
                            value_json: format!("{{\"op\":{i}}}"),
                        }],
                    }),
                },
            ] {
                let _ = apply_graph_delta(g, delta);
            }
            "note"
        },
        1 => {
            let _ = apply_graph_delta(
                g,
                GraphDelta::ReplaySetNodeFacetById {
                    node_id: node(i * 7919),
                    facet: "gc.flag".into(),
                    value: serde_json::json!(i),
                },
            );
            "facet"
        },
        2 => {
            let (from, to) = (key(g, i * 104_729 + 3), key(g, i * 15_485_863 + 11));
            g.assert_semantic_statement(from, to, statement("https://example.test/vocab#see"))
                .expect("statement applies");
            "statement"
        },
        3 => {
            let _ = apply_graph_delta(
                g,
                GraphDelta::ReplayNavigateNodeById {
                    node_id: node(i * 31),
                    url: format!("https://n.test/{}?visit={i}", (i * 31) % n),
                    transition: hodograph::TransitionKind::UrlTyped,
                    timestamp_ms: 1_000 + i as u64,
                    last_session_visited: 0,
                },
            );
            "navigate"
        },
        _ => {
            // Undo step 1 of this cycle: the node's earlier record digest returns.
            let _ = apply_graph_delta(
                g,
                GraphDelta::ReplayRemoveNodeFacetById {
                    node_id: node((i - 3) * 7919),
                    facet: "gc.flag".into(),
                },
            );
            "revert"
        },
    }
}

fn walk(dir: &Path) -> (usize, u64) {
    let mut out = (0, 0);
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            let path = e.path();
            if path.is_dir() {
                let (f, b) = walk(&path);
                out.0 += f;
                out.1 += b;
            } else if !e.file_name().to_string_lossy().starts_with(".muniment") {
                out.0 += 1;
                out.1 += e.metadata().map(|m| m.len()).unwrap_or(0);
            }
        }
    }
    out
}

fn bytes_of(b: &DirectoryBackend, keys: &HashSet<String>) -> u64 {
    keys.iter()
        .map(|k| block_on(b.get(k)).ok().flatten().map_or(0, |v| v.len() as u64))
        .sum()
}

fn open_full(b: &DirectoryBackend) -> Result<pandect::addressable_graph::ResidentGraph<DirectoryBackend>, String> {
    block_on(store(b).open(Default::default())).map_err(|e| e.to_string())
}

pub fn gc(n: usize) {
    let Built { session, .. } = build(n);
    let base = session.graph().clone();
    drop(session);
    let root = std::path::PathBuf::from(std::env::var("GC_DIR").expect("GC_DIR"));
    let pubs = crate::env("GC_PUBS", 50);
    info(n, "pubs", pubs);
    keep(n, &base, &root.join(format!("gc-keep-{n}")), pubs);
    collect(n, &base, &root.join(format!("gc-collect-{n}")), pubs);
}

fn keep(n: usize, base: &Graph, dir: &Path, pubs: usize) {
    let _ = std::fs::remove_dir_all(dir);
    let b = DirectoryBackend::open(dir).expect("opens");
    let t = Instant::now();
    seed(&b, base);
    info(n, "keep_seed_ms", t.elapsed().as_millis());
    let (files0, bytes0) = walk(dir);
    info(n, "keep_files_after_first", files0);
    info(n, "keep_bytes_after_first", bytes0);
    publish_phases::set_skip_existing(true);
    publish_phases::set_collect(false);
    let mut g = base.clone();
    let mut publish = vec![];
    let mut kinds: std::collections::BTreeMap<&str, (usize, usize, usize, u64, usize)> = Default::default();
    let mut prev = block_on(store(&b).head_named_keys()).expect("head");
    for i in 0..pubs {
        let kind = edit(&mut g, i, n);
        let t = Instant::now();
        block_on(store(&b).write_recorded_graph(&g)).expect("publishes");
        publish.push(t.elapsed());
        let now = block_on(store(&b).head_named_keys()).expect("head");
        let added = now.difference(&prev).count();
        let gone: HashSet<String> = prev.difference(&now).cloned().collect();
        let records = gone.iter().filter(|k| k.contains("/nodes/")).count();
        let gone_bytes = bytes_of(&b, &gone);
        let e = kinds.entry(kind).or_default();
        e.0 += 1;
        e.1 += added;
        e.2 += gone.len();
        e.3 += gone_bytes;
        e.4 += records;
        prev = now;
    }
    row(n, "keep_publish", publish);
    for (kind, (count, added, gone, bytes, records)) in &kinds {
        info(n, &format!("keep_{kind}_per_pub_added_keys"), format!("{:.1}", *added as f64 / *count as f64));
        info(n, &format!("keep_{kind}_per_pub_superseded_keys"), format!("{:.1}", *gone as f64 / *count as f64));
        info(n, &format!("keep_{kind}_per_pub_superseded_records"), format!("{:.1}", *records as f64 / *count as f64));
        info(n, &format!("keep_{kind}_per_pub_superseded_bytes"), bytes / *count as u64);
    }
    let named = prev.len() + 1;
    let (files, bytes) = walk(dir);
    info(n, "keep_files_after", files);
    info(n, "keep_bytes_after", bytes);
    info(n, "keep_named_plus_head", named);
    info(n, "keep_garbage_files", files - named);
    // Candidate (a): a sweep from the head over the grown directory.
    publish_phases::take();
    let t = Instant::now();
    let (listed, deleted) = block_on(store(&b).sweep()).expect("sweeps");
    let total = t.elapsed();
    let phases = publish_phases::take();
    row(n, "sweep_total", vec![total]);
    for (name, d) in phases {
        row(n, &format!("phase.{name}"), vec![d]);
    }
    info(n, "sweep_listed", listed);
    info(n, "sweep_deleted", deleted);
    assert_eq!(deleted, files - named, "the sweep deletes exactly the garbage");
    let (files, _) = walk(dir);
    assert_eq!(files, named, "after the sweep only the head's keys remain");
    let reader = open_full(&b).expect("a reader opens after the sweep");
    assert_eq!(reader.graph().node_count(), g.node_count());
    ok(n, "sweep_leaves_head_whole");
    // Listing alone, three times, on the swept directory.
    let lists: Vec<Duration> = (0..3)
        .map(|_| {
            let t = Instant::now();
            let _ = block_on(b.list(&format!("graphs/{}/resident/v1/", Uuid::from_u128(GRAPH)))).unwrap();
            t.elapsed()
        })
        .collect();
    row(n, "list_swept", lists);
    publish_phases::set_skip_existing(false);
    drop(reader);
    drop(b);
    let _ = std::fs::remove_dir_all(dir);
}

fn collect(n: usize, base: &Graph, dir: &Path, pubs: usize) {
    let _ = std::fs::remove_dir_all(dir);
    let b = DirectoryBackend::open(dir).expect("opens");
    seed(&b, base);
    publish_phases::set_skip_existing(true);
    publish_phases::set_collect(true);
    let mut long = open_full(&b).expect("long-lived reader opens");
    let mut g = base.clone();
    let (mut publish, mut opens, mut refreshes, mut decides) = (vec![], vec![], vec![], vec![]);
    let (mut deleted, mut written, mut stale_missing, mut revert_rewrites) = (0, 0, 0usize, 0usize);
    for i in 0..pubs {
        let before = block_on(store(&b).head_named_keys()).expect("head");
        edit(&mut g, i, n);
        publish_phases::take();
        let t = Instant::now();
        let generation = block_on(store(&b).write_recorded_graph_collecting(&g)).expect("publishes");
        publish.push(t.elapsed());
        if let Some((_, d)) = publish_phases::take().into_iter().find(|(p, _)| *p == "gc.decide") {
            decides.push(d);
        }
        let (w, _) = publish_phases::last_written();
        let d = publish_phases::last_deleted();
        written += w;
        deleted += d;
        if i % 5 == 4 && w > 2 {
            revert_rewrites += 1;
        }
        // What a reader still mid-open on the previous head would miss now.
        stale_missing += before
            .iter()
            .filter(|k| block_on(b.get(k)).ok().flatten().is_none())
            .count();
        let t = Instant::now();
        let fresh = open_full(&b).unwrap_or_else(|e| panic!("publication {i}: a fresh reader fails: {e}"));
        opens.push(t.elapsed());
        assert_eq!(fresh.generation(), generation);
        assert_eq!(fresh.graph().node_count(), g.node_count());
        let t = Instant::now();
        block_on(long.refresh()).unwrap_or_else(|e| panic!("publication {i}: refresh fails: {e}"));
        refreshes.push(t.elapsed());
        assert_eq!(long.generation(), generation);
        let named = block_on(store(&b).head_named_keys()).expect("head").len() + 1;
        let (files, _) = walk(dir);
        assert_eq!(files, named, "publication {i}: the directory holds exactly the head's keys");
    }
    row(n, "collect_publish", publish);
    row(n, "collect_decide", decides);
    row(n, "collect_reader_open", opens);
    row(n, "collect_reader_refresh", refreshes);
    info(n, "collect_writes_total", written);
    info(n, "collect_deletes_total", deleted);
    info(n, "collect_stale_keys_missing_total", stale_missing);
    info(n, "collect_reverts_rewritten", format!("{revert_rewrites}/{}", pubs / 5));
    let (files, bytes) = walk(dir);
    info(n, "collect_files_after", files);
    info(n, "collect_bytes_after", bytes);
    ok(n, "collect_every_publication_reads_back_and_holds_only_named");
    // Negative control: delete one record the head names.
    let named = block_on(store(&b).head_named_keys()).expect("head");
    let victim = named.iter().filter(|k| k.contains("/nodes/surface/")).min().expect("a record").clone();
    let bytes = block_on(b.get(&victim)).unwrap().expect("held");
    block_on(b.delete(&victim)).unwrap();
    let failed = open_full(&b);
    assert!(failed.is_err(), "control: a reader must fail without a record the head names");
    info(n, "control_error", failed.err().unwrap());
    block_on(b.put(&victim, &bytes)).unwrap();
    open_full(&b).expect("control: the record restored, a reader opens");
    ok(n, "control_missing_named_record_fails_reader");
    publish_phases::set_collect(false);
    publish_phases::set_skip_existing(false);
    drop(long);
    drop(b);
    let _ = std::fs::remove_dir_all(dir);
}

/// `list` over a synthetic store shaped like one publication of `n` Surfaces
/// and `n` Resources: one directory per node, one record file in each.
pub fn gclist(n: usize) {
    let root = std::path::PathBuf::from(std::env::var("GC_DIR").expect("GC_DIR"));
    let dir = root.join(format!("gclist-{n}"));
    let _ = std::fs::remove_dir_all(&dir);
    let base = dir.join(format!("graphs/{}/resident/v1", Uuid::from_u128(GRAPH)));
    let t = Instant::now();
    for layer in ["surface", "resource"] {
        for i in 0..n {
            let d = base.join(format!("nodes/{layer}/{}", Uuid::from_u128(i as u128 + 1)));
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join(blake3::hash(&i.to_le_bytes()).to_hex().as_str()), b"{}").unwrap();
        }
    }
    std::fs::create_dir_all(base.join("catalog")).unwrap();
    std::fs::write(base.join("catalog").join("c"), b"{}").unwrap();
    std::fs::write(base.join("head"), b"\"c\"").unwrap();
    info(n, "gclist_populate_ms", t.elapsed().as_millis());
    let b = DirectoryBackend::open(&dir).expect("opens");
    let prefix = format!("graphs/{}/resident/v1/", Uuid::from_u128(GRAPH));
    let mut count = 0;
    let lists: Vec<Duration> = (0..3)
        .map(|_| {
            let t = Instant::now();
            count = block_on(b.list(&prefix)).unwrap().len();
            t.elapsed()
        })
        .collect();
    info(n, "gclist_keys", count);
    row(n, "gclist_list", lists);
    // Deleting a tenth of the records in one batch (the redo file path).
    let mut keys = block_on(b.list(&format!("{prefix}nodes/surface/"))).unwrap();
    keys.sort();
    keys.truncate(n / 10);
    let ops: Vec<muniment::WriteOp> = keys.into_iter().map(|key| muniment::WriteOp::Delete { key }).collect();
    let t = Instant::now();
    block_on(b.apply(&ops)).unwrap();
    row(n, &format!("gclist_delete_{}", ops.len()), vec![t.elapsed()]);
    drop(b);
    // The same keys in a MemoryBackend.
    let m = muniment::MemoryBackend::new();
    for layer in ["surface", "resource"] {
        for i in 0..n {
            block_on(m.put(&format!("{prefix}nodes/{layer}/{}/x", Uuid::from_u128(i as u128 + 1)), b"{}")).unwrap();
        }
    }
    let lists: Vec<Duration> = (0..3)
        .map(|_| {
            let t = Instant::now();
            let _ = block_on(m.list(&prefix)).unwrap();
            t.elapsed()
        })
        .collect();
    row(n, "gclist_memory_list", lists);
    let _ = std::fs::remove_dir_all(&dir);
}
