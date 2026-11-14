// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! What history costs, headless (engine split P8 step 3, D148 and F3).
//!
//! Builds the chain graph of `mere-kernel`'s `adapter_scale` (N nodes, each
//! with one `next` statement to its successor and one literal property)
//! through a pandect session over a `MemoryBackend`, in 20 changes plus the
//! closing edge, setting a view after each and flushing, then checkpointing
//! at cursor `N`. It then times:
//!
//! - `graph_at` and `view_at` at the live cursor, at `N` (the checkpoint),
//!   one entry past it, and at the middle change boundary;
//! - a pinned view, `graph_at` then `IndexedDataset::for_graph`, against a
//!   live dataset kept current by `refresh` after each session edit (with the
//!   session edit itself timed);
//! - `Journal::prefix_digest`, and three running digests over the same
//!   canonical encoding: buffered bytes (equal to `prefix_digest`), length
//!   last (O(1) finalize at the head) and chained (O(1) at any cursor);
//! - `GraphSession::pin` at the same cursors, its first `dataset()`, and
//!   dropping the pin, indexed and not;
//! - reopen, and a checkpoint-plus-tail replay for comparison.
//!
//! Every timing has an assertion beside it, with a positive control.
//!
//! `cargo run --release -p pandect --example history_cost -- 10000 100000`

mod canonical;
mod digests;
mod modes;

use digests::digests;
use modes::{journal_only, scaling};

use std::time::{Duration, Instant, SystemTime};

use kernel::graph::apply::add_node;
use kernel::graph::{
    AttributedDelta, Author, CapturedDelta, Graph, GraphJournal, NodeKey, SemanticStatementSpec, Seq,
};
use std::sync::{Arc, Mutex};
use kernel::rdf::touched_sources;
use kernel::types::NodeProperty;
use mere::dataset::{IndexedDataset, Refresh};
use muniment::MemoryBackend;
use pandect::{GraphSession, MereSessions, ViewKey, ViewState};
use pollster::block_on;
use serde_json::{Value, json};

const NEXT: &str = "https://example.test/vocab#next";
const SCHEMA: &str = "p8.measure/v1";
const CHUNKS: usize = 20;
/// Not muniment's definition: the two running variants below are new shapes.
const DOMAIN_LAST: &str = "p8 measure running digest, length last";
const DOMAIN_CHAIN: &str = "p8 measure running digest, chained";

fn author() -> Author {
    Author::person("persona-p8").via("p8-measure")
}

/// Graph state as pandect's replay check compares it: the snapshot at a fixed
/// time and the facet store.
fn state(graph: &Graph) -> Value {
    serde_json::to_value((graph.to_snapshot_at(0), graph.facets())).expect("state serializes")
}

fn view(label: impl Into<Value>) -> ViewState {
    ViewState::new(SCHEMA, json!({ "at": label.into() }))
}

fn row(scale: usize, name: &str, mut samples: Vec<Duration>) {
    samples.sort();
    let at = |i: usize| format!("{:.4}", samples[i].as_secs_f64() * 1000.0);
    println!(
        "{scale}\t{name}\t{}\t{}\t{}\t{}",
        samples.len(),
        at(samples.len() / 2),
        at(0),
        at(samples.len() - 1)
    );
}

fn info(scale: usize, name: &str, value: impl std::fmt::Display) {
    println!("{scale}\t{name}\t{value}\t\t\t");
}

fn ok(scale: usize, name: &str) {
    println!("{scale}\tinvariant\t{name}\tok\t\t");
}

struct Built {
    sessions: MereSessions<MemoryBackend>,
    session: GraphSession<MemoryBackend>,
    keys: Vec<NodeKey>,
    key: ViewKey,
    mid: (Seq, Graph, ViewState),
    at_n: (Seq, Graph, ViewState),
}

fn statement(predicate: impl Into<String>) -> SemanticStatementSpec {
    SemanticStatementSpec {
        predicate: predicate.into(),
        ..Default::default()
    }
}

fn build(n: usize) -> Built {
    let sessions = MereSessions::new(MemoryBackend::new());
    let mut session = sessions.begin(author(), None);
    let key = ViewKey::new("measure", "main").expect("view key");
    let mut keys: Vec<NodeKey> = Vec::with_capacity(n);
    let chunk = n.div_ceil(CHUNKS);
    let mut mid = None;
    let t = Instant::now();
    for j in 0..CHUNKS {
        let (a, b) = (j * chunk, ((j + 1) * chunk).min(n));
        if a >= b {
            break;
        }
        let prev = keys.last().copied();
        let (new, _) = session
            .edit_now(author(), |graph| {
                let new: Vec<NodeKey> = (a..b)
                    .map(|i| {
                        let id = Some(uuid::Uuid::from_u128(i as u128 + 1));
                        add_node(graph, id, format!("https://n.test/{i}"), Default::default())
                    })
                    .collect();
                let mut from = prev;
                for &to in &new {
                    if let Some(from) = from {
                        graph
                            .assert_semantic_statement(from, to, statement(NEXT))
                            .expect("chain statement applies");
                    }
                    from = Some(to);
                }
                for (offset, &node) in new.iter().enumerate() {
                    let property = NodeProperty::new(
                        "https://schema.org/position".to_string(),
                        (a + offset).to_string(),
                    );
                    graph.append_node_properties(node, vec![property]);
                }
                new
            })
            .expect("chunk applies");
        keys.extend(new);
        session
            .set_view_now(author(), key.clone(), view(j))
            .expect("view sets");
        block_on(session.flush(SystemTime::now())).expect("chunk stores");
        if j == CHUNKS / 2 - 1 {
            let cursor = session.journal().live_cursor();
            mid = Some((cursor, session.graph().clone(), view(j)));
        }
    }
    let (first, last) = (keys[0], keys[n - 1]);
    session
        .edit_now(author(), |graph| {
            graph
                .assert_semantic_statement(last, first, statement(NEXT))
                .expect("closing statement applies")
        })
        .expect("closing edge applies");
    session
        .set_view_now(author(), key.clone(), view("n"))
        .expect("view sets");
    block_on(session.checkpoint()).expect("checkpoint at N");
    let build = t.elapsed();
    let cursor = session.journal().live_cursor();
    eprintln!(
        "build {n}: {:.1} ms through {} changes, {} journal entries",
        build.as_secs_f64() * 1000.0,
        session.changes().len(),
        cursor.index()
    );
    info(n, "build_ms", format!("{:.1}", build.as_secs_f64() * 1000.0));
    info(n, "journal_entries_at_n", cursor.index());
    Built {
        at_n: (cursor, session.graph().clone(), view("n")),
        mid: mid.expect("a middle boundary"),
        sessions,
        session,
        keys,
        key,
    }
}

fn measure(n: usize) {
    let Built {
        sessions,
        mut session,
        keys,
        key,
        mid,
        at_n,
    } = build(n);
    let (mid_c, at_mid, view_mid) = mid;
    let (n_c, at_n_graph, view_n) = at_n;
    assert_ne!(state(&at_mid), state(&at_n_graph), "control: the comparator sees a difference");
    ok(n, "comparator_control_mid_differs_from_n");
    let v1_before = vec![
        (mid_c, *session.journal().log().prefix_digest(mid_c.index()).unwrap().unwrap().as_bytes()),
        (n_c, *session.journal().log().prefix_digest(n_c.index()).unwrap().unwrap().as_bytes()),
    ];

    // Option (b): a live dataset kept current by refresh after each edit.
    let t = Instant::now();
    let mut live = IndexedDataset::for_graph(session.graph());
    info(n, "index_build_ms", format!("{:.1}", t.elapsed().as_secs_f64() * 1000.0));
    info(n, "index_bytes", live.memory_bytes());
    info(n, "refresh_bytes", live.refresh_bytes());
    let reps = if n >= 100_000 { 7 } else { 21 };
    let (mut edit_a, mut refresh_a, mut edit_w, mut refresh_w) = (vec![], vec![], vec![], vec![]);
    let refresh = |session: &GraphSession<MemoryBackend>,
                       live: &mut IndexedDataset,
                       applied: pandect::Applied| {
        let t = Instant::now();
        let entries = &session.journal().entries()[applied.first.index()..applied.end.index()];
        let touched = touched_sources(entries.iter().map(|e| &e.delta)).expect("in place");
        let outcome = live.refresh(session.graph(), &touched);
        let e = t.elapsed();
        assert_eq!(outcome, Refresh::Incremental, "an edit refreshes in place");
        assert!(live.is_current(session.graph()));
        e
    };
    for r in 0..reps {
        let (from, to) = (keys[(r * 131) % n], keys[(r * 131 + 7) % n]);
        let t = Instant::now();
        let (id, applied) = session
            .edit_now(author(), |graph| {
                graph
                    .assert_semantic_statement(from, to, statement(format!("https://example.test/vocab#later{r}")))
                    .expect("later assert applies")
                    .1
                    .statement_id
            })
            .expect("later edit");
        edit_a.push(t.elapsed());
        assert!(!live.is_current(session.graph()), "control: the edit moved the graph");
        refresh_a.push(refresh(&session, &mut live, applied));
        let t = Instant::now();
        let (withdrawn, applied) = session
            .edit_now(author(), |graph| graph.withdraw_semantic_assertion(&id, None, None))
            .expect("later withdraw");
        edit_w.push(t.elapsed());
        assert!(withdrawn);
        refresh_w.push(refresh(&session, &mut live, applied));
    }
    row(n, "session_edit_assert", edit_a);
    row(n, "refresh_incremental_after_assert", refresh_a);
    row(n, "session_edit_withdraw", edit_w);
    row(n, "refresh_incremental_after_withdraw", refresh_w);
    live.verify_against_fresh(session.graph())
        .expect("the refreshed live dataset equals a fresh build");
    ok(n, "live_refreshed_equals_fresh");
    let view_later = view("later");
    session
        .set_view_now(author(), key.clone(), view_later.clone())
        .expect("view sets");
    block_on(session.flush(SystemTime::now())).expect("later edits store");
    let live_c = session.journal().live_cursor();
    info(n, "journal_entries_at_live", live_c.index());
    let after_n = Seq(n_c.0 + 1);

    // view_at at each cursor, with a control.
    let live_state = state(session.graph());
    let at_n_state = state(&at_n_graph);
    assert_eq!(session.view_at(&key, n_c), Some(&view_n));
    assert_eq!(session.view_at(&key, mid_c), Some(&view_mid));
    assert_eq!(session.view_at(&key, live_c), Some(&view_later));
    assert_ne!(session.view_at(&key, live_c), Some(&view_n), "control: the view moved");
    ok(n, "view_at_returns_the_view_set_at_each_cursor");

    // graph_at and the pinned dataset at each cursor. The first rep of each
    // cursor carries its assertions and controls; the timings are every rep.
    let cursors = [
        ("live", live_c),
        ("n_checkpoint", n_c),
        ("after_checkpoint", after_n),
        ("mid", mid_c),
    ];
    let reps = env("P8_REPS", if n >= 10_000 { 1 } else { 5 });
    for (name, c) in cursors {
        let (mut replay, mut index, mut total) = (vec![], vec![], vec![]);
        for r in 0..reps {
            let t0 = Instant::now();
            let graph = session.graph_at(c).expect("cursor within the journal");
            let t1 = Instant::now();
            let pinned = IndexedDataset::for_graph(&graph);
            let t2 = Instant::now();
            replay.push(t1 - t0);
            index.push(t2 - t1);
            total.push(t2 - t0);
            if r == 0 {
                let got = state(&graph);
                match name {
                    "live" => {
                        assert_eq!(got, live_state, "graph_at(live) is the live graph");
                        assert_ne!(got, at_n_state, "control: graph_at(N+k) differs from N");
                        live.verify_against_fresh(&graph)
                            .expect("the refreshed live dataset equals the pinned one at live");
                    },
                    "n_checkpoint" => {
                        assert_eq!(got, at_n_state, "graph_at(N) is the graph captured at N");
                        pinned.verify_against_fresh(&at_n_graph).expect("pinned at N");
                        assert!(
                            pinned.verify_against_fresh(session.graph()).is_err(),
                            "control: the pinned dataset at N differs from the live graph's"
                        );
                    },
                    "after_checkpoint" => {
                        assert_ne!(got, at_n_state, "control: one entry past N differs");
                    },
                    _ => {
                        assert_eq!(got, state(&at_mid), "graph_at(mid) is the graph captured at mid");
                        pinned.verify_against_fresh(&at_mid).expect("pinned at mid");
                    },
                }
                ok(n, &format!("graph_at_and_pinned_{name}"));
            }
            drop((graph, pinned));
        }
        row(n, &format!("graph_at_{name}"), replay);
        row(n, &format!("pinned_for_graph_{name}"), index);
        row(n, &format!("pinned_total_{name}"), total);
        let views: Vec<Duration> = (0..1001)
            .map(|_| {
                let t = Instant::now();
                let v = session.view_at(&key, c);
                let e = t.elapsed();
                assert!(v.is_some());
                e
            })
            .collect();
        row(n, &format!("view_at_{name}"), views);
    }

    // GraphSession::pin at each cursor (engine-split D163, D166): pin builds
    // graph_at only; the first dataset() builds the index; then the indexed
    // pin's drop, and an unindexed pin's. The first rep carries the
    // assertions, with a control.
    let pins = env("P8_PINS", reps);
    for (name, c) in cursors {
        let (mut pin_t, mut first_t, mut total_t) = (vec![], vec![], vec![]);
        let (mut drop_t, mut bare_drop_t) = (vec![], vec![]);
        for r in 0..pins {
            let t0 = Instant::now();
            let pin = session.pin(c).expect("pin within the journal");
            let t1 = Instant::now();
            pin.dataset();
            let t2 = Instant::now();
            pin_t.push(t1 - t0);
            first_t.push(t2 - t1);
            total_t.push(t2 - t0);
            if r == 0 {
                assert_eq!(pin.cursor(), c);
                let got = state(pin.graph());
                match name {
                    "live" => {
                        assert_eq!(got, live_state, "pin(live) is the live graph");
                        live.verify_against_fresh(pin.graph())
                            .expect("the live dataset equals the pin's graph at live");
                        pin.dataset()
                            .verify_against_fresh(session.graph())
                            .expect("the pin's dataset at live is the live graph's");
                    },
                    "n_checkpoint" => {
                        assert_eq!(got, at_n_state, "pin(N) is the graph captured at N");
                        assert!(
                            pin.dataset().verify_against_fresh(session.graph()).is_err(),
                            "control: the pin at N differs from the live graph's"
                        );
                    },
                    _ => assert_ne!(got, at_n_state, "control: off N differs from N"),
                }
                ok(n, &format!("pin_{name}"));
            }
            let t = Instant::now();
            drop(pin);
            drop_t.push(t.elapsed());
            let bare = session.pin(c).expect("pin within the journal");
            let t = Instant::now();
            drop(bare);
            bare_drop_t.push(t.elapsed());
        }
        row(n, &format!("pin_{name}"), pin_t);
        row(n, &format!("pin_first_dataset_{name}"), first_t);
        row(n, &format!("pin_with_dataset_{name}"), total_t);
        row(n, &format!("pin_drop_indexed_{name}"), drop_t);
        row(n, &format!("pin_drop_unindexed_{name}"), bare_drop_t);
    }

    // For comparison: replay from an in-memory checkpoint graph at N.
    let samples = (0..reps)
        .map(|_| {
            let t = Instant::now();
            let mut graph = at_n_graph.clone();
            session.journal().replay_from(n_c, &mut graph).expect("tail replays");
            let e = t.elapsed();
            drop(graph);
            e
        })
        .collect();
    row(n, "checkpoint_tail_to_live", samples);
    let mut tail = at_n_graph.clone();
    session.journal().replay_from(n_c, &mut tail).unwrap();
    info(n, "checkpoint_tail_state_equals_graph_at_live", state(&tail) == live_state);
    drop(tail);

    // Digests.
    digests(
        n,
        session.journal(),
        &[("live", live_c), ("n", n_c), ("mid", mid_c)],
        &v1_before,
    );

    // Reopen from the store: checkpoint at N plus the tail.
    let id = session.id();
    let reps = env("P8_OPENS", if n >= 10_000 { 1 } else { 3 });
    let mut opens = vec![];
    for r in 0..reps {
        let t = Instant::now();
        let reopened = block_on(sessions.open(id)).expect("reopens");
        opens.push(t.elapsed());
        if r == 0 {
            assert_eq!(state(reopened.graph()), live_state, "reopened is the live graph");
            assert_eq!(reopened.view_at(&key, n_c), Some(&view_n));
            assert_eq!(reopened.view_at(&key, live_c), Some(&view_later));
        }
    }
    row(n, "reopen", opens);
    ok(n, "reopen_equals_live_and_views_survive");
}

fn env(name: &str, default: usize) -> usize {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("journal") {
        println!("scale	measure	reps_or_value	median_ms	min_ms	max_ms");
        for n in std::env::args().skip(2).filter_map(|a| a.parse().ok()) {
            journal_only(n);
        }
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("scaling") {
        for n in std::env::args().skip(2).filter_map(|a| a.parse().ok()) {
            scaling(n);
        }
        return;
    }
    let scales: Vec<usize> = std::env::args()
        .skip(1)
        .filter_map(|a| a.parse().ok())
        .collect();
    let scales = if scales.is_empty() {
        vec![10_000, 100_000]
    } else {
        scales
    };
    println!("scale\tmeasure\treps_or_value\tmedian_ms\tmin_ms\tmax_ms");
    for n in scales {
        measure(n);
    }
}
