// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Deleting what a publication supersedes, in its own transaction, and the
//! one sweep the first collecting publication runs (engine split D173,
//! D175). The rules are in the [module docs](super).
use super::*;
use muniment::{TransactionReader, WriteOp};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

/// The record the one sweep leaves under the graph's prefix.
const SWEPT: &str = "swept";

/// The keys a publication names under `prefix`, spelled as its writers spell
/// them: records, navigation rows, pending owners and the catalog itself.
fn named_keys(prefix: &str, generation: &str, catalog: &Catalog) -> HashSet<String> {
    let mut keys = HashSet::new();
    keys.insert(format!("{prefix}catalog/{generation}"));
    for digest in &catalog.chunks {
        keys.insert(format!("{prefix}rows/{digest}"));
    }
    keys.extend(catalog.entries.iter().map(|row| record_at(prefix, row)));
    for (kind, digests) in [
        ("entry", &catalog.navigation.entries),
        ("visit", &catalog.navigation.visits),
        ("owner", &catalog.navigation.owners),
    ] {
        for digest in digests {
            keys.insert(format!("{prefix}navigation/{kind}/{digest}"));
        }
    }
    for (id, digest) in &catalog.pending.owners {
        keys.insert(format!("{prefix}pending/{id}/{digest}"));
    }
    keys
}

/// The key of the record `row` names.
fn record_at(prefix: &str, row: &IndexRow) -> String {
    let layer = match row.address {
        GraphAddress::Surface(_) => "surface",
        GraphAddress::Resource(_) => "resource",
    };
    format!("{prefix}nodes/{layer}/{}/{}", row.address.id(), row.hash)
}

/// Each chunk's record keys by the chunk's digest (version 3).
type Known = HashMap<String, Vec<String>>;
fn known_chunks(prefix: &str, catalog: &Catalog) -> Known {
    let mut start = 0;
    let mut known = Known::new();
    for (digest, &end) in catalog.chunks.iter().zip(&catalog.bounds) {
        let keys = catalog.entries[start..end]
            .iter()
            .map(|row| record_at(prefix, row))
            .collect();
        known.insert(digest.clone(), keys);
        start = end;
    }
    known
}

/// What the head names, read in a transaction. `None` with no head, or one
/// whose catalog cannot be read: then nothing is held and nothing collected.
/// A chunk the new catalog also names (`known`) is not read: the same digest
/// is the same rows, so its record keys are the new catalog's.
fn named_by_head(
    reader: &dyn TransactionReader,
    prefix: &str,
    known: &Known,
) -> Option<HashSet<String>> {
    let generation: String = decode(&reader.get(&format!("{prefix}head")).ok()??).ok()?;
    let bytes = reader
        .get(&format!("{prefix}catalog/{generation}"))
        .ok()??;
    let catalog = parse_catalog(&bytes, &generation).ok()?;
    let mut keys = named_keys(prefix, &generation, &catalog);
    for digest in &catalog.chunks {
        match known.get(digest) {
            Some(records) => keys.extend(records.iter().cloned()),
            None if super::diag::broken("unread-chunks") => {},
            None => {
                let chunk = reader.get(&format!("{prefix}rows/{digest}")).ok()??;
                let rows: Vec<IndexRow> = checked(&chunk, digest).ok()?;
                keys.extend(rows.iter().map(|row| record_at(prefix, row)));
            },
        }
    }
    Some(keys)
}

/// A prepared publication's writes, decided against the head inside the
/// transaction that commits them.
pub(crate) struct StagedPublication {
    ops: Vec<WriteOp>,
    prefix: String,
    /// What the new catalog names, when the store collects.
    collect: Option<HashSet<String>>,
    /// The new catalog's chunks and their record keys.
    known: Known,
}
impl StagedPublication {
    /// The writes to commit against `reader`'s snapshot: every put less those
    /// the head names (D171), then, when collecting, a delete for each key the
    /// head names that the new catalog does not (D173). Both come from one
    /// read of the head. The first collecting publication on a store also
    /// sweeps what earlier publications left (see [`sweep`]).
    pub(crate) fn decide(mut self, reader: &dyn TransactionReader) -> Vec<WriteOp> {
        let at = std::time::Instant::now();
        let held = named_by_head(reader, &self.prefix, &self.known);
        super::diag::add(at, |t| &mut t.decide_head);
        let at = std::time::Instant::now();
        let swept = (self.collect.as_ref()).and_then(|named| sweep(reader, &self.prefix, named));
        if swept.is_some() {
            // The sweep's deletes already cover what the head supersedes.
            self.collect = None;
        }
        let mut ops = match &held {
            Some(held) => self.against(held),
            None => self.ops,
        };
        ops.extend(swept.into_iter().flatten());
        super::diag::add(at, |t| &mut t.decide_rest);
        ops
    }
    fn against(self, held: &HashSet<String>) -> Vec<WriteOp> {
        let mut ops = self.ops;
        ops.retain(|op| !matches!(op, WriteOp::Put { key, .. } if held.contains(key)));
        if let Some(named) = &self.collect {
            let mut superseded: Vec<&String> =
                held.iter().filter(|key| !named.contains(*key)).collect();
            superseded.sort();
            ops.extend(
                superseded
                    .into_iter()
                    .map(|key| WriteOp::Delete { key: key.clone() }),
            );
        }
        ops
    }
}

impl<B: Backend> AddressableGraphStore<B> {
    /// `prepared`, staged to be decided inside the transaction that commits it.
    pub(crate) fn stage(&self, prepared: PreparedGraphPublication) -> StagedPublication {
        let prefix = self.key("");
        let (ops, generation, catalog) = prepared.into_parts();
        let collect =
            (self.backend.single_owner()).then(|| named_keys(&prefix, &generation, &catalog));
        let known = known_chunks(&prefix, &catalog);
        StagedPublication {
            ops,
            prefix,
            collect,
            known,
        }
    }
}

impl<B: Backend> AddressableGraphStore<B> {
    /// DROPPABLE (catalog assessment): every key the current head names.
    #[doc(hidden)]
    pub async fn diag_head_keys(&self) -> Result<Vec<String>, StoreError> {
        let (generation, catalog, _) = self.catalog().await?;
        let mut keys: Vec<String> = named_keys(&self.key(""), &generation, &catalog)
            .into_iter()
            .collect();
        keys.sort();
        Ok(keys)
    }
}

/// A transaction needs a `Sync` backend natively, as the session's commit does.
impl<B: crate::graph_session::LegacyTransactionBackend> AddressableGraphStore<B> {
    /// Commit `staged` in one transaction. A backend without transactions
    /// cannot decide under the writer's lock: it skips what the head held when
    /// read just before and deletes nothing.
    pub(super) async fn commit_staged(&self, staged: StagedPublication) -> Result<(), StoreError> {
        let slot = Arc::new(Mutex::new(Some(staged)));
        let taken = slot.clone();
        let committed = self
            .backend
            .transact(Box::new(move |reader: &dyn TransactionReader| {
                let staged = taken.lock().expect("staged publication").take();
                staged.map(|s| s.decide(reader)).unwrap_or_default()
            }))
            .await;
        if committed != Err(StoreError::NotTransactional) {
            return committed;
        }
        let staged = slot.lock().expect("staged publication").take();
        let Some(mut staged) = staged else {
            return Err(StoreError::NotTransactional);
        };
        staged.collect = None;
        let held = match self.catalog().await {
            Ok((generation, catalog, _)) => named_keys(&staged.prefix, &generation, &catalog),
            Err(_) => HashSet::new(),
        };
        self.backend.apply(&staged.against(&held)).await
    }
}

/// The key families a publication writes under the graph's prefix. The sweep
/// touches nothing else there: `head`, `policy` and a host's own keys beside
/// them (Graphshell's `host-settings`) stay.
const FAMILIES: &[&str] = &["nodes/", "catalog/", "rows/", "navigation/", "pending/"];

/// The one sweep (D173, "One sweep at open, once"), run by the first
/// collecting publication on a store inside its transaction: a delete for
/// every key in the publication's [families](FAMILIES) the new catalog
/// (`named`) does not name, and the `swept` record that stops it running
/// again. After this transaction the new head is what readers open, so what
/// it does not name there is garbage, whatever the old head was. `None` once
/// swept, or when the store cannot be read here (tried again next time).
fn sweep(
    reader: &dyn TransactionReader,
    prefix: &str,
    named: &HashSet<String>,
) -> Option<Vec<WriteOp>> {
    let swept = format!("{prefix}{SWEPT}");
    if reader.get(&swept).ok()?.is_some() {
        return None;
    }
    let mut garbage = Vec::new();
    for family in FAMILIES.iter() {
        let mut keys = reader.list(&format!("{prefix}{family}")).ok()?;
        keys.retain(|key| !named.contains(key));
        garbage.append(&mut keys);
    }
    garbage.sort();
    let mut ops: Vec<WriteOp> = garbage
        .into_iter()
        .map(|key| WriteOp::Delete { key })
        .collect();
    ops.push(WriteOp::Put {
        key: swept,
        value: encode(&1u8).ok()?,
    });
    Some(ops)
}
