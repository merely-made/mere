// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! The journal-prefix digest, and three running digests over the same
//! canonical encoding, each asserted at every measured cursor.

use super::*;

/// Muniment v1 over buffered canonical bytes: equal to `prefix_digest`.
fn v1_from(buffer: &[u8], offsets: &[usize], cursor: usize) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new_derive_key(canonical::DOMAIN);
    hasher.update(&(cursor as u64).to_le_bytes());
    hasher.update(&buffer[..offsets[cursor]]);
    *hasher.finalize().as_bytes()
}

/// The length-last variant recomputed from scratch.
fn last_from(buffer: &[u8], offsets: &[usize], cursor: usize) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new_derive_key(DOMAIN_LAST);
    hasher.update(&buffer[..offsets[cursor]]);
    hasher.update(&(cursor as u64).to_le_bytes());
    *hasher.finalize().as_bytes()
}

fn chain_step(prev: &[u8; 32], framed: &[u8]) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new_derive_key(DOMAIN_CHAIN);
    hasher.update(prev);
    hasher.update(framed);
    *hasher.finalize().as_bytes()
}

/// The chained variant recomputed from scratch.
fn chain_from(buffer: &[u8], offsets: &[usize], cursor: usize) -> [u8; 32] {
    let mut h = [0u8; 32];
    for i in 0..cursor {
        h = chain_step(&h, &buffer[offsets[i]..offsets[i + 1]]);
    }
    h
}

/// One entry framed as `prefix_digest` frames it: length, then encoding.
fn frame(entry: &AttributedDelta, scratch: &mut Vec<u8>, out: &mut Vec<u8>) {
    scratch.clear();
    canonical::encode_into(entry, scratch).expect("entry encodes");
    out.extend((scratch.len() as u64).to_le_bytes());
    out.extend_from_slice(scratch);
}

pub fn digests(
    n: usize,
    journal: &GraphJournal,
    cursors: &[(&str, Seq)],
    v1_before: &[(Seq, [u8; 32])],
) {
    let log = journal.log();
    let entries = journal.entries();
    let reps = if n >= 100_000 { 5 } else { 11 };
    let prefix = |c: Seq| *log.prefix_digest(c.index()).unwrap().unwrap().as_bytes();

    for (name, c) in cursors {
        let samples = (0..reps)
            .map(|_| {
                let t = Instant::now();
                let d = log.prefix_digest(c.index()).unwrap();
                let e = t.elapsed();
                assert!(d.is_some());
                e
            })
            .collect();
        row(n, &format!("prefix_digest_{name}"), samples);
    }
    // A prefix keeps its digest as the log grows (taken before the later edits).
    for (c, before) in v1_before {
        assert_eq!(prefix(*c), *before, "a prefix digest moved after appends");
    }
    ok(n, "prefix_digest_stable_across_later_appends");

    // (a) Buffered canonical bytes: per-append encode, finalize hashes the prefix.
    let mut scratch = Vec::new();
    let mut buffer = Vec::new();
    let mut offsets = vec![0usize];
    let t = Instant::now();
    for entry in entries {
        frame(entry, &mut scratch, &mut buffer);
        offsets.push(buffer.len());
    }
    let append = t.elapsed();
    info(
        n,
        "running_buffered_append_us_per_entry",
        format!("{:.3}", append.as_secs_f64() * 1e6 / entries.len() as f64),
    );
    info(n, "running_buffered_bytes", buffer.len());
    for (name, c) in cursors {
        let samples = (0..reps)
            .map(|_| {
                let t = Instant::now();
                let d = v1_from(&buffer, &offsets, c.index());
                let e = t.elapsed();
                assert_eq!(d, prefix(*c), "buffered running digest equals prefix_digest");
                e
            })
            .collect();
        row(n, &format!("running_buffered_finalize_{name}"), samples);
    }
    ok(n, "running_buffered_equals_prefix_digest_at_every_cursor");

    // (b) Length last: one hasher updated per append; finalize clones it.
    let wanted: Vec<usize> = cursors.iter().map(|(_, c)| c.index()).collect();
    let mut hasher = blake3::Hasher::new_derive_key(DOMAIN_LAST);
    let mut at_cursor = Vec::new();
    let mut finalize = Vec::new();
    let mut framed = Vec::new();
    let mut take = |hasher: &blake3::Hasher, i: usize, at: &mut Vec<(usize, [u8; 32])>| {
        if wanted.contains(&i) {
            let t = Instant::now();
            let mut h = hasher.clone();
            h.update(&(i as u64).to_le_bytes());
            let d = *h.finalize().as_bytes();
            finalize.push(t.elapsed());
            at.push((i, d));
        }
    };
    let t = Instant::now();
    for (i, entry) in entries.iter().enumerate() {
        take(&hasher, i, &mut at_cursor);
        framed.clear();
        frame(entry, &mut scratch, &mut framed);
        hasher.update(&framed);
    }
    let append = t.elapsed();
    take(&hasher, entries.len(), &mut at_cursor);
    info(
        n,
        "running_last_append_us_per_entry",
        format!("{:.3}", append.as_secs_f64() * 1e6 / entries.len() as f64),
    );
    row(n, "running_last_finalize", finalize);
    for (i, d) in &at_cursor {
        assert_eq!(*d, last_from(&buffer, &offsets, *i), "length-last running equals its batch");
        assert_ne!(*d, v1_from(&buffer, &offsets, *i), "length-last is not muniment v1");
    }
    assert_ne!(at_cursor[0].1, at_cursor[1].1, "control: cursors differ");
    ok(n, "running_last_equals_its_batch_and_differs_from_v1");

    // (c) Chained: one 32-byte digest per entry; any cursor is a lookup.
    let mut chain: Vec<[u8; 32]> = Vec::with_capacity(entries.len() + 1);
    chain.push([0u8; 32]);
    let t = Instant::now();
    for entry in entries {
        framed.clear();
        frame(entry, &mut scratch, &mut framed);
        let next = chain_step(chain.last().unwrap(), &framed);
        chain.push(next);
    }
    let append = t.elapsed();
    info(
        n,
        "running_chain_append_us_per_entry",
        format!("{:.3}", append.as_secs_f64() * 1e6 / entries.len() as f64),
    );
    info(n, "running_chain_bytes", chain.len() * 32);
    for (_, c) in cursors {
        assert_eq!(chain[c.index()], chain_from(&buffer, &offsets, c.index()));
    }
    assert_ne!(chain[cursors[0].1.index()], chain[cursors[1].1.index()]);
    ok(n, "running_chain_equals_its_batch");
}
