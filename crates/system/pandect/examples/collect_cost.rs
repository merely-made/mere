// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! THROWAWAY (branch publish-collect-measure, never landed): engine split
//! D173 costs at N nodes on a DirectoryBackend. `collect <n>`: PUBS mixed
//! publications on a single-owner store, timing each publication, the
//! in-transaction decision and the new catalog's key set, checking the files
//! equal the head's keys every 10th, and a full reader at the end. `sweep <n>`:
//! PUBS publications declared shared (garbage accrues), then one sweep at
//! open, timed, and the files checked.
use kernel::graph::Graph;
use kernel::graph::apply::{self, GraphDelta, apply_graph_delta};
use kernel::graph::fixtures::GraphFixtures;
use muniment::{Backend, DirectoryBackend, WriteOp};
use pandect::addressable_graph::{
    AddressableGraphStore, Ownership, ResidencyRoots, collect_timings,
};
use std::time::{Duration, Instant};
use uuid::Uuid;

const GRAPH: Uuid = Uuid::from_u128(0xd173);

fn seed(n: u128) -> Graph {
    let mut graph = Graph::new();
    for i in 1..=n {
        let key = apply::add_node(
            &mut graph,
            Some(Uuid::from_u128(i)),
            format!("https://collect.test/{i}"),
            Default::default(),
        );
        apply_graph_delta(
            &mut graph,
            GraphDelta::SetNodeTitle {
                key,
                title: format!("node {i}"),
            },
        );
        graph
            .facets_mut()
            .set(
                Uuid::from_u128(i),
                portolan::FacetId::new("bench.mark"),
                serde_json::json!("a"),
                &portolan::AcceptAll,
            )
            .unwrap();
    }
    graph
}

/// Publication `step` of the cycle: note, facet, navigation, title, revert of
/// the facet.
fn edit(graph: &mut Graph, n: u128, step: usize) -> &'static str {
    let target = Uuid::from_u128(1 + (step as u128 * 7919) % n);
    let key = graph.get_node_key_by_id(target).unwrap();
    match step % 5 {
        0 => {
            let id = Uuid::from_u128(1_000_000 + step as u128);
            let key = apply::add_node(
                graph,
                Some(id),
                format!("https://note.test/{step}"),
                Default::default(),
            );
            apply_graph_delta(
                graph,
                GraphDelta::SetNodeTitle {
                    key,
                    title: format!("note {step}"),
                },
            );
            "note"
        },
        1 | 4 => {
            // Step 1 moves a node's mark off "a"; step 4 puts the same node's
            // mark back, so its earlier record digest returns.
            let value = if step % 5 == 1 {
                serde_json::json!(format!("b{step}"))
            } else {
                serde_json::json!("a")
            };
            let target = Uuid::from_u128(1 + ((step - step % 5 + 1) as u128 * 7919) % n);
            graph
                .facets_mut()
                .set(
                    target,
                    portolan::FacetId::new("bench.mark"),
                    value,
                    &portolan::AcceptAll,
                )
                .unwrap();
            if step % 5 == 1 { "facet" } else { "revert" }
        },
        2 => {
            apply_graph_delta(
                graph,
                GraphDelta::ReplayNavigateNodeById {
                    node_id: target,
                    url: format!("https://collect.test/{step}"),
                    transition: kernel::graph::NodeHistoryTransitionKind::UrlTyped,
                    timestamp_ms: step as u64,
                    last_session_visited: 0,
                },
            );
            "navigation"
        },
        _ => {
            apply_graph_delta(
                graph,
                GraphDelta::SetNodeTitle {
                    key,
                    title: format!("retitled {step}"),
                },
            );
            "title"
        },
    }
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn median(mut v: Vec<f64>) -> (f64, f64, f64) {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    (v[v.len() / 2], v[0], v[v.len() - 1])
}

async fn files(backend: &DirectoryBackend) -> usize {
    backend
        .list(&format!("graphs/{GRAPH}/resident/v1/"))
        .await
        .unwrap()
        .len()
}

fn head_keys(graph: &Graph) -> usize {
    AddressableGraphStore::new(muniment::MemoryBackend::new(), GRAPH)
        .prepare_recorded_graph(graph)
        .unwrap()
        .ops()
        .iter()
        .filter(|op| matches!(op, WriteOp::Put { .. }))
        .count()
}

/// The first publication, in chunks so no one batch is huge (setup only).
async fn first(
    store: &AddressableGraphStore<DirectoryBackend>,
    backend: &DirectoryBackend,
    graph: &Graph,
) {
    let t = Instant::now();
    let prepared = store.prepare_recorded_graph(graph).unwrap();
    let ops = prepared.ops().to_vec();
    let (head, rest) = ops.split_last().unwrap();
    for chunk in rest.chunks(500) {
        backend.apply(chunk).await.unwrap();
    }
    backend.apply(std::slice::from_ref(head)).await.unwrap();
    println!(
        "seed publication: {} writes in {:.0} ms",
        ops.len(),
        ms(t.elapsed())
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(String::as_str).unwrap_or("collect");
    let n: u128 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(10_000);
    let bulk: usize = std::env::var("BULK")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let pubs: usize = std::env::var("PUBS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(50);
    let dir = std::env::var("COLLECT_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    let root = dir.join(format!("collect-{mode}-{n}"));
    let _ = std::fs::remove_dir_all(&root);
    pollster::block_on(async {
        let backend = DirectoryBackend::open(&root).unwrap();
        let mut graph = seed(n);
        let ownership = if mode == "collect" {
            Ownership::SingleOwner
        } else {
            Ownership::Shared
        };
        let store = AddressableGraphStore::new(backend.clone(), GRAPH).with_ownership(ownership);
        first(&store, &backend, &graph).await;
        println!(
            "mode {mode} n {n} pubs {pubs} files after seed {}",
            files(&backend).await
        );
        let (mut publish, mut decide, mut stage) = (vec![], vec![], vec![]);
        for step in 0..pubs {
            let kind = edit(&mut graph, n, step);
            // BULK: also retitle this many nodes, so a run without collection
            // leaves garbage on the assessment's scale (51,407 files at 10k).
            for j in 0..bulk {
                let id = Uuid::from_u128(1 + ((step * bulk + j) as u128) % n);
                let key = graph.get_node_key_by_id(id).unwrap();
                apply_graph_delta(
                    &mut graph,
                    GraphDelta::SetNodeTitle {
                        key,
                        title: format!("bulk {step}"),
                    },
                );
            }
            let t = Instant::now();
            let generation = store.write_recorded_graph(&graph).await.unwrap();
            let total = t.elapsed();
            let t = collect_timings::last();
            let (s, d, written, deleted) = (t.stage, t.decide, t.writes, t.deletes);
            publish.push(ms(total));
            decide.push(ms(d));
            stage.push(ms(s));
            println!(
                "pub {step:>3} {kind:<10} publish {:>8.1} ms  stage {:>6.1} ms  decide {:>6.1} ms  writes {written:>5} deletes {deleted:>5}",
                ms(total),
                ms(s),
                ms(d)
            );
            if mode == "collect" && (step % 10 == 9 || step + 1 == pubs) {
                let (held, named) = (files(&backend).await, head_keys(&graph));
                assert_eq!(
                    held,
                    named + 1,
                    "files equal the head's keys and swept after pub {step}"
                );
                println!("  files {held} = head's keys {named} + swept ({generation})");
            }
        }
        let (m, lo, hi) = median(publish);
        println!("publish median {m:.1} ms ({lo:.1} to {hi:.1})");
        let (m, lo, hi) = median(stage);
        println!("stage (new catalog's keys) median {m:.1} ms ({lo:.1} to {hi:.1})");
        let (m, lo, hi) = median(decide);
        println!("decide (in transaction) median {m:.1} ms ({lo:.1} to {hi:.1})");
        if mode == "sweep" {
            // The store as every store was before collection; its owner's
            // first collecting publication sweeps it in its own transaction.
            let before = files(&backend).await;
            let owner = AddressableGraphStore::new(backend.clone(), GRAPH)
                .with_ownership(Ownership::SingleOwner);
            for (label, step) in [
                ("first collecting publication (sweeps)", pubs),
                ("next publication (swept already)", pubs + 1),
            ] {
                let kind = edit(&mut graph, n, step);
                let t = Instant::now();
                owner.write_recorded_graph(&graph).await.unwrap();
                let total = t.elapsed();
                let c = collect_timings::last();
                let after = files(&backend).await;
                println!(
                    "{label}: {kind}, {before} files before, {after} after (head's keys {} + swept), publish {:.0} ms, decide {:.0} ms of which sweep {:.0} ms (list {:.0} ms), writes {} deletes {}",
                    head_keys(&graph),
                    ms(total),
                    ms(c.decide),
                    ms(c.sweep),
                    ms(c.list),
                    c.writes,
                    c.deletes
                );
                assert_eq!(after, head_keys(&graph) + 1);
            }
        }
        let t = Instant::now();
        let view = AddressableGraphStore::new(backend.clone(), GRAPH)
            .open(ResidencyRoots::default())
            .await
            .unwrap();
        assert_eq!(view.graph().nodes().count(), graph.nodes().count());
        println!(
            "full reader {:.0} ms, {} nodes",
            ms(t.elapsed()),
            view.graph().nodes().count()
        );
    });
    let _ = std::fs::remove_dir_all(&root);
}
