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
//! The keyless read of key agreement judges the same way (D81), and an
//! operation the check refuses is left out under its code (D82).

use std::collections::{BTreeMap, HashSet};

use insigne::document::Dated;
use insigne::document::persona::PersonaDocument;
use muniment::Backend;
use p2panda_core::{Operation, Topic, VerifyingKey};
use p2panda_store::topics::TopicStore;
use stickleback::{CausalEntry, MunimentStore, ProcessError, causal_projection};

use super::listed::{check_presentation, presented};
use super::{
    PersonalEncryption, PersonalGraphError, PersonalGraphExt, StoredRecord, causal_entry_index,
    causal_known_operations, from_operation,
};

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

/// The operations among `order` that `check` refuses, by record index,
/// each named by its refusal code (D82). Any other failure is returned.
pub(super) fn refused(
    records: &[StoredRecord],
    order: &[usize],
    check: impl Fn(&Operation<PersonalGraphExt>) -> Result<(), ProcessError>,
) -> Result<BTreeMap<usize, LeftOut>, ProcessError> {
    let mut out = BTreeMap::new();
    for &index in order {
        let operation = &records[index].operation;
        match check(operation) {
            Ok(()) => {},
            Err(ProcessError::Rejected(reject)) => {
                let left = LeftOut {
                    operation: *operation.hash.as_bytes(),
                    author: *operation.header.verifying_key.as_bytes(),
                    reason: reject.code,
                };
                out.insert(index, left);
            },
            Err(other) => return Err(other),
        }
    }
    Ok(out)
}

/// A store's plaintext records, and those of them D74 leaves out (D81).
/// Judged over every operation's causal links, which headers carry, so a
/// sealed operation still counts as seen, as it does on a keyed device.
pub(super) async fn keyless<B: Backend + Clone + Send + Sync + 'static>(
    store: &MunimentStore<B, PersonalGraphExt>,
    graph: [u8; 32],
) -> Result<(Vec<StoredRecord>, BTreeMap<usize, LeftOut>), PersonalGraphError> {
    let by_author: BTreeMap<VerifyingKey, Vec<u64>> =
        TopicStore::<Topic, VerifyingKey, u64>::resolve(store, &Topic::from(graph)).await?;
    let (mut entries, mut records, mut record_of) = (Vec::new(), Vec::new(), Vec::new());
    for (author, mut logs) in by_author {
        logs.sort_unstable();
        logs.dedup();
        for log_id in logs {
            let held = store
                .get_log_entries(&author, &log_id, None, None)
                .await?
                .unwrap_or_default();
            for (operation, _) in held {
                let parents = operation.header.extensions.parents.clone();
                entries.push(CausalEntry::from_operation(&operation, log_id, parents));
                let clear = operation.header.extensions.encryption == PersonalEncryption::Plaintext;
                let record = clear.then(|| from_operation(&operation, None).ok()).flatten();
                record_of.push(record.map(|record| {
                    records.push(StoredRecord {
                        operation,
                        record,
                        log_id,
                    });
                    records.len() - 1
                }));
            }
        }
    }
    let causal = causal_projection(&entries)?;
    let order: Vec<usize> = causal.order.iter().filter_map(|&at| record_of[at]).collect();
    let out = left_out(graph, &records, &order, &causal_entry_index(&entries));
    Ok((records, out))
}
