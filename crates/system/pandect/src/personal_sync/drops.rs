// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! A dropped device's operations stay up to the drop (persona document D74).
//!
//! A listed author stands under the persona document of its newest own
//! presentation at or before an operation. A presentation *drops* it when
//! its persona document is the same persona's, newer, and no longer lists
//! the author's device with the same document key. The *first drops* have
//! no other drop among their causal ancestors. An operation is kept when
//! nothing drops its author, or when it is a causal ancestor of a first
//! drop. An author's own presentation of a newer document that lists it
//! again starts a new standing, so what it writes from there is kept.
//! Every input is the stored set, so every device folds the same answer.

use std::collections::{BTreeMap, HashSet};

use insigne::document::Dated;
use insigne::document::persona::PersonaDocument;
use stickleback::CausalEntry;

use super::listed::{check_presentation, presented};
use super::{StoredRecord, causal_known_operations};

/// The reason an operation by a dropped writer is left out.
pub const WRITER_DROPPED: &str = "writer-dropped";

/// A stored operation the projection leaves out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftOut {
    pub operation: [u8; 32],
    pub author: [u8; 32],
    /// A stable reason, such as [`WRITER_DROPPED`].
    pub reason: &'static str,
}

/// One checked presentation.
struct Stand {
    index: usize,
    operation: [u8; 32],
    author: [u8; 32],
    seq_num: u64,
    master: [u8; 32],
    tag: String,
    key: [u8; 32],
    persona: Dated<PersonaDocument>,
}

impl Stand {
    /// Whether `self` drops an author standing at `under`.
    fn drops(&self, under: &Stand) -> bool {
        self.master == under.master
            && self.persona.replaces(&under.persona) == Ok(true)
            && self.persona.document().device_key(&under.tag) != Some(&under.key)
    }
}

fn stands(graph: [u8; 32], records: &[StoredRecord], order: &[usize]) -> Vec<Stand> {
    let mut stands = Vec::new();
    for &index in order {
        let stored = &records[index];
        let Some((persona, device)) = presented(&stored.record) else {
            continue;
        };
        let Ok(listed) = check_presentation(graph, &stored.operation, persona, device) else {
            continue;
        };
        let Ok(persona) = PersonaDocument::parse_signed(persona) else {
            continue;
        };
        let Some(key) = persona.document().device_key(&listed.tag).copied() else {
            continue;
        };
        stands.push(Stand {
            index,
            operation: *stored.operation.hash.as_bytes(),
            author: *stored.operation.header.verifying_key.as_bytes(),
            seq_num: u64::from(stored.operation.header.seq_num),
            master: listed.master,
            tag: listed.tag,
            key,
            persona,
        });
    }
    stands
}

/// The operations left out, in operation-hash order.
pub(super) fn by_operation(left_out: BTreeMap<usize, LeftOut>) -> Vec<LeftOut> {
    let mut left_out: Vec<LeftOut> = left_out.into_values().collect();
    left_out.sort_by_key(|left| left.operation);
    left_out
}

/// The operations among `order` that D74 leaves out, by record index.
pub(super) fn left_out(
    graph: [u8; 32],
    records: &[StoredRecord],
    order: &[usize],
    by_hash: &BTreeMap<[u8; 32], &CausalEntry<u64>>,
) -> BTreeMap<usize, LeftOut> {
    let stands = stands(graph, records, order);
    let mut ancestors = BTreeMap::<usize, HashSet<[u8; 32]>>::new();
    let mut ancestors_of = |stand: &Stand| -> HashSet<[u8; 32]> {
        ancestors
            .entry(stand.index)
            .or_insert_with(|| {
                let direct = by_hash.get(&stand.operation).into_iter().flat_map(|entry| {
                    entry.parents.iter().copied().chain(entry.backlink)
                });
                let mut known = causal_known_operations(by_hash, stand.operation, direct);
                known.remove(&stand.operation);
                known
            })
            .clone()
    };
    let mut out = BTreeMap::new();
    for &index in order {
        let operation = &records[index].operation;
        if operation.header.extensions.persona.is_none() {
            continue;
        }
        let author = *operation.header.verifying_key.as_bytes();
        let seq_num = u64::from(operation.header.seq_num);
        let Some(under) = stands
            .iter()
            .filter(|stand| stand.author == author && stand.seq_num <= seq_num)
            .max_by_key(|stand| stand.seq_num)
        else {
            continue;
        };
        let drops: Vec<&Stand> = stands.iter().filter(|stand| stand.drops(under)).collect();
        if drops.is_empty() {
            continue;
        }
        let hash = *operation.hash.as_bytes();
        let mut kept = false;
        for drop in &drops {
            let seen = ancestors_of(drop);
            let first = !drops
                .iter()
                .any(|other| other.index != drop.index && seen.contains(&other.operation));
            if first && seen.contains(&hash) {
                kept = true;
                break;
            }
        }
        if !kept {
            let left = LeftOut {
                operation: hash,
                author,
                reason: WRITER_DROPPED,
            };
            out.insert(index, left);
        }
    }
    out
}
