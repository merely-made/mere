// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! The two side modes: `journal` (the same journal on a bare kernel graph,
//! for scales a session cannot reach) and `scaling` (where `graph_at`'s time
//! goes).

use super::*;

/// The same writes as `build`, on a bare kernel graph whose recorder feeds a
/// `GraphJournal` (no session, so no per-change replay check): the journal a
/// session would hold, at a scale the session cannot reach today. Then the
/// live dataset's refresh after kernel edits, and the digests.
pub fn journal_only(n: usize) {
    let mut graph = Graph::default();
    let sink: Arc<Mutex<Vec<CapturedDelta>>> = Arc::default();
    let into = sink.clone();
    graph.set_recorder(Some(Arc::new(move |delta: &CapturedDelta| {
        into.lock().unwrap().push(delta.clone());
    })));
    let mut journal = GraphJournal::new();
    let drain = |journal: &mut GraphJournal| {
        for delta in std::mem::take(&mut *sink.lock().unwrap()) {
            journal.record_as(author(), delta);
        }
    };
    let chunk = n.div_ceil(CHUNKS);
    let mut keys: Vec<NodeKey> = Vec::with_capacity(n);
    let mut mid = Seq(0);
    let t = Instant::now();
    for j in 0..CHUNKS {
        let (a, b) = (j * chunk, ((j + 1) * chunk).min(n));
        if a >= b {
            break;
        }
        let prev = keys.last().copied();
        graph.write_as(author(), |graph| {
            let new: Vec<NodeKey> = (a..b)
                .map(|i| {
                    let id = Some(uuid::Uuid::from_u128(i as u128 + 1));
                    add_node(graph, id, format!("https://n.test/{i}"), Default::default())
                })
                .collect();
            let mut from = prev;
            for &to in &new {
                if let Some(from) = from {
                    graph.assert_semantic_statement(from, to, statement(NEXT)).expect("chain");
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
            keys.extend(new);
        });
        drain(&mut journal);
        if j == CHUNKS / 2 - 1 {
            mid = journal.live_cursor();
        }
    }
    let (first, last) = (keys[0], keys[n - 1]);
    graph.write_as(author(), |graph| {
        graph.assert_semantic_statement(last, first, statement(NEXT)).expect("closing");
    });
    drain(&mut journal);
    info(n, "journal_only_build_ms", format!("{:.1}", t.elapsed().as_secs_f64() * 1000.0));
    let n_c = journal.live_cursor();
    info(n, "journal_entries_at_n", n_c.index());
    let v1_before = vec![
        (mid, *journal.log().prefix_digest(mid.index()).unwrap().unwrap().as_bytes()),
        (n_c, *journal.log().prefix_digest(n_c.index()).unwrap().unwrap().as_bytes()),
    ];

    // Option (b) at the kernel: a live dataset refreshed after each edit.
    let t = Instant::now();
    let mut live = IndexedDataset::for_graph(&graph);
    info(n, "index_build_ms", format!("{:.1}", t.elapsed().as_secs_f64() * 1000.0));
    info(n, "index_bytes", live.memory_bytes());
    info(n, "refresh_bytes", live.refresh_bytes());
    let reps = if n >= 100_000 { 7 } else { 21 };
    let (mut edit_a, mut refresh_a, mut edit_w, mut refresh_w) = (vec![], vec![], vec![], vec![]);
    let refresh = |graph: &Graph, journal: &mut GraphJournal, live: &mut IndexedDataset| {
        let t = Instant::now();
        let first = journal.live_cursor();
        drain(journal);
        let entries = &journal.entries()[first.index()..];
        let touched = touched_sources(entries.iter().map(|e| &e.delta)).expect("in place");
        let outcome = live.refresh(graph, &touched);
        let e = t.elapsed();
        assert_eq!(outcome, Refresh::Incremental, "an edit refreshes in place");
        assert!(live.is_current(graph));
        e
    };
    for r in 0..reps {
        let (from, to) = (keys[(r * 131) % n], keys[(r * 131 + 7) % n]);
        let t = Instant::now();
        let id = graph.write_as(author(), |graph| {
            graph
                .assert_semantic_statement(from, to, statement(format!("https://example.test/vocab#later{r}")))
                .expect("later assert")
                .1
                .statement_id
        });
        edit_a.push(t.elapsed());
        assert!(!live.is_current(&graph), "control: the edit moved the graph");
        refresh_a.push(refresh(&graph, &mut journal, &mut live));
        let t = Instant::now();
        let withdrawn = graph.write_as(author(), |graph| graph.withdraw_semantic_assertion(&id, None, None));
        edit_w.push(t.elapsed());
        assert!(withdrawn);
        refresh_w.push(refresh(&graph, &mut journal, &mut live));
    }
    row(n, "kernel_edit_assert", edit_a);
    row(n, "refresh_incremental_after_assert", refresh_a);
    row(n, "kernel_edit_withdraw", edit_w);
    row(n, "refresh_incremental_after_withdraw", refresh_w);
    live.verify_against_fresh(&graph).expect("the refreshed live dataset equals a fresh build");
    ok(n, "live_refreshed_equals_fresh");
    let live_c = journal.live_cursor();
    info(n, "journal_entries_at_live", live_c.index());
    digests(n, &journal, &[("live", live_c), ("n", n_c), ("mid", mid)], &v1_before);
}

/// Where `graph_at`'s time goes: the journal's entry kinds, and `graph_at` at
/// eight evenly spaced cursors (linear replay grows linearly with the cursor).
pub fn scaling(n: usize) {
    let built = build(n);
    let session = &built.session;
    let mut kinds = std::collections::BTreeMap::<String, usize>::new();
    for entry in session.journal().entries() {
        let name = format!("{:?}", entry.delta);
        let name = name.split([' ', '{', '(']).next().unwrap_or("").to_string();
        *kinds.entry(name).or_default() += 1;
    }
    for (kind, count) in kinds {
        info(n, &format!("entries_{kind}"), count);
    }
    let len = session.journal().live_cursor().index();
    let points = env("P8_POINTS", 8);
    for k in 1..=points {
        let c = Seq((len * k / points) as u64);
        let samples = (0..env("P8_REPS", 3))
            .map(|_| {
                let t = Instant::now();
                let graph = session.graph_at(c).expect("cursor");
                let e = t.elapsed();
                drop(graph);
                e
            })
            .collect();
        row(n, &format!("graph_at_cursor_{}", c.index()), samples);
    }
    if env("P8_PLAIN", 1) == 0 {
        return;
    }
    // The same entries through the public write path, without the replay
    // attribution `graph_at` keeps: per kind, and per eighth of the journal.
    let mut graph = Graph::default();
    let mut per_kind = std::collections::BTreeMap::<String, (usize, Duration)>::new();
    let mut eighths = vec![Duration::ZERO; 8];
    for (i, entry) in session.journal().entries().iter().enumerate() {
        let name = format!("{:?}", entry.delta);
        let name = name.split([' ', '{', '(']).next().unwrap_or("").to_string();
        let delta = entry.delta.replay_as(&entry.author).into_write().expect("writes");
        let t = Instant::now();
        let _ = kernel::graph::apply::apply_graph_delta(&mut graph, delta);
        let e = t.elapsed();
        let slot = per_kind.entry(name).or_default();
        slot.0 += 1;
        slot.1 += e;
        eighths[(i * 8 / len).min(7)] += e;
    }
    for (kind, (count, total)) in per_kind {
        info(
            n,
            &format!("plain_apply_us_per_{kind}"),
            format!("{:.2}", total.as_secs_f64() * 1e6 / count as f64),
        );
    }
    for (k, e) in eighths.iter().enumerate() {
        info(n, &format!("plain_apply_ms_eighth_{}", k + 1), format!("{:.2}", e.as_secs_f64() * 1000.0));
    }
    let replayed = session.graph_at(Seq(len as u64)).expect("live");
    info(n, "plain_apply_state_equals_graph_at", state(&graph) == state(&replayed));
}
