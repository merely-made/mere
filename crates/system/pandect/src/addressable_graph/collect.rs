// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Deleting what a publication supersedes, in its own transaction, and the
//! one sweep at open (engine split D173). The rules are in the
//! [module docs](super).
use super::*;
use muniment::{TransactionReader, WriteOp};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

/// The record the one sweep leaves under the graph's prefix.
const SWEPT: &str = "swept";

/// THROWAWAY (publish-collect-measure): timings of this process's last publication.
#[doc(hidden)]
pub mod collect_timings {
    use std::sync::Mutex;
    use std::time::Duration;
    #[derive(Clone, Copy, Default, Debug)]
    pub struct Last {
        pub stage: Duration,
        pub decide: Duration,
        pub sweep: Duration,
        pub list: Duration,
        pub writes: usize,
        pub deletes: usize,
    }
    pub(super) static LAST: Mutex<Last> = Mutex::new(Last {
        stage: Duration::ZERO,
        decide: Duration::ZERO,
        sweep: Duration::ZERO,
        list: Duration::ZERO,
        writes: 0,
        deletes: 0,
    });
    pub fn last() -> Last {
        *LAST.lock().unwrap()
    }
}

/// Whether every reader of a store goes through its one owner, which decides
/// whether publications collect what they supersede (engine split D173).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ownership {
    /// One owner serializes every reader: a `DirectoryBackend` by its
    /// exclusive lock, redb by its file lock, a `MemoryBackend` by living in
    /// one process. Publications delete what they supersede and the first
    /// open sweeps older garbage.
    SingleOwner,
    /// Other connections read the store (IndexedDB across tabs). Nothing is
    /// collected until protected readers exist (graph semantics Phase F).
    Shared,
}
impl Default for Ownership {
    /// Single-owner natively, where the backends on main each have one owner;
    /// shared in the browser, where other tabs can open the same IndexedDB.
    fn default() -> Self {
        if cfg!(target_arch = "wasm32") {
            Self::Shared
        } else {
            Self::SingleOwner
        }
    }
}

/// The keys a publication names under `prefix`, spelled as its writers spell
/// them: records, navigation rows, pending owners and the catalog itself.
fn named_keys(prefix: &str, generation: &str, catalog: &Catalog) -> HashSet<String> {
    let mut keys = HashSet::new();
    keys.insert(format!("{prefix}catalog/{generation}"));
    for row in &catalog.entries {
        let layer = match row.address {
            GraphAddress::Surface(_) => "surface",
            GraphAddress::Resource(_) => "resource",
        };
        let id = row.address.id();
        keys.insert(format!("{prefix}nodes/{layer}/{id}/{}", row.hash));
    }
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

/// What the head names, read in a transaction. `None` with no head, or one
/// whose catalog cannot be read: then nothing is held and nothing collected.
fn named_by_head(reader: &dyn TransactionReader, prefix: &str) -> Option<HashSet<String>> {
    let generation: String = decode(&reader.get(&format!("{prefix}head")).ok()??).ok()?;
    let bytes = reader
        .get(&format!("{prefix}catalog/{generation}"))
        .ok()??;
    let catalog = parse_catalog(&bytes, &generation).ok()?;
    Some(named_keys(prefix, &generation, &catalog))
}

/// A prepared publication's writes, decided against the head inside the
/// transaction that commits them.
pub(crate) struct StagedPublication {
    ops: Vec<WriteOp>,
    prefix: String,
    /// What the new catalog names, when the store collects.
    collect: Option<HashSet<String>>,
}
impl StagedPublication {
    /// The writes to commit against `reader`'s snapshot: every put less those
    /// the head names (D171), then, when collecting, a delete for each key the
    /// head names that the new catalog does not (D173). Both come from one
    /// read of the head. The first collecting publication on a store also
    /// sweeps what earlier publications left (see [`sweep`]).
    pub(crate) fn decide(mut self, reader: &dyn TransactionReader) -> Vec<WriteOp> {
        let t = std::time::Instant::now();
        let held = named_by_head(reader, &self.prefix);
        let ts = std::time::Instant::now();
        let swept = (self.collect.as_ref()).and_then(|named| sweep(reader, &self.prefix, named));
        let sweep_took = ts.elapsed();
        if swept.is_some() {
            // The sweep's deletes already cover what the head supersedes.
            self.collect = None;
        }
        let mut ops = match &held {
            Some(held) => self.against(held),
            None => self.ops,
        };
        ops.extend(swept.into_iter().flatten());
        {
            let mut last = collect_timings::LAST.lock().unwrap();
            last.decide = t.elapsed();
            last.sweep = sweep_took;
            last.writes = ops
                .iter()
                .filter(|op| matches!(op, WriteOp::Put { .. }))
                .count();
            last.deletes = ops.len() - last.writes;
        }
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
        let t = std::time::Instant::now();
        let collect = (self.ownership == Ownership::SingleOwner)
            .then(|| named_keys(&prefix, &generation, &catalog));
        *collect_timings::LAST.lock().unwrap() = collect_timings::Last {
            stage: t.elapsed(),
            ..Default::default()
        };
        StagedPublication {
            ops,
            prefix,
            collect,
        }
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
const FAMILIES: [&str; 4] = ["nodes/", "catalog/", "navigation/", "pending/"];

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
    let tl = std::time::Instant::now();
    let mut garbage = Vec::new();
    for family in FAMILIES {
        let mut keys = reader.list(&format!("{prefix}{family}")).ok()?;
        keys.retain(|key| !named.contains(key));
        garbage.append(&mut keys);
    }
    collect_timings::LAST.lock().unwrap().list = tl.elapsed();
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
