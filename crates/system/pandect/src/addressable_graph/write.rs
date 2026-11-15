// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use super::*;
use kernel::graph::{CoverageLayer, ResourceNode};
use kernel::persistence::{PersistedEdge, PersistedShownResource};
use muniment::WriteOp;
use std::collections::HashMap;
use std::time::Instant;

/// DROPPABLE (engine split D167 assessment): per-phase timings of the last
/// publications on this thread, and a switch back to the linear scans.
#[doc(hidden)]
pub mod publish_phases {
    use std::cell::{Cell, RefCell};
    use std::time::Duration;
    thread_local! {
        static PHASES: RefCell<Vec<(&'static str, Duration)>> = const { RefCell::new(Vec::new()) };
        static LEGACY: Cell<bool> = const { Cell::new(false) };
        static SKIP: Cell<bool> = const { Cell::new(false) };
        static WRITTEN: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
        static COLLECT: Cell<bool> = const { Cell::new(false) };
        static DELETED: Cell<usize> = const { Cell::new(0) };
    }
    /// gc prototype (candidate b): skip held writes and delete what the
    /// previous head named and the new one does not, in one transaction.
    pub fn set_collect(on: bool) {
        COLLECT.with(|l| l.set(on));
    }
    /// Deletes of the last collecting publication.
    pub fn last_deleted() -> usize {
        DELETED.with(|d| d.get())
    }
    pub(super) fn set_deleted(n: usize) {
        DELETED.with(|d| d.set(n));
    }
    /// Prototype: leave out writes whose content-addressed key the current
    /// head's catalog already names.
    pub fn set_skip_existing(on: bool) {
        SKIP.with(|l| l.set(on));
    }
    pub(super) fn skip_existing() -> bool {
        SKIP.with(|l| l.get())
    }
    /// (written, prepared) writes of the last `write_recorded_graph`.
    pub fn last_written() -> (usize, usize) {
        WRITTEN.with(|w| w.get())
    }
    pub(super) fn set_written(written: usize, prepared: usize) {
        WRITTEN.with(|w| w.set((written, prepared)));
    }
    pub fn take() -> Vec<(&'static str, Duration)> {
        PHASES.with(|p| std::mem::take(&mut *p.borrow_mut()))
    }
    pub fn set_legacy_scan(on: bool) {
        LEGACY.with(|l| l.set(on));
    }
    pub(super) fn legacy() -> bool {
        LEGACY.with(|l| l.get())
    }
    pub(super) fn record(name: &'static str, d: Duration) {
        PHASES.with(|p| p.borrow_mut().push((name, d)));
    }
}
use publish_phases::record;

/// Edge indices by endpoint, each list in edge order; a self-loop once.
fn edges_by_endpoint(edges: &[PersistedEdge]) -> HashMap<&str, Vec<usize>> {
    let mut map: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, e) in edges.iter().enumerate() {
        map.entry(e.from_node_id.as_str()).or_default().push(i);
        if e.to_node_id != e.from_node_id {
            map.entry(e.to_node_id.as_str()).or_default().push(i);
        }
    }
    map
}
fn edges_of(
    edges: &[PersistedEdge],
    index: Option<&HashMap<&str, Vec<usize>>>,
    id: &str,
) -> Vec<(usize, PersistedEdge)> {
    match index {
        Some(index) => index
            .get(id)
            .map(|is| is.iter().map(|&i| (i, edges[i].clone())).collect())
            .unwrap_or_default(),
        None => edges
            .iter()
            .enumerate()
            .filter(|(_, e)| e.from_node_id == id || e.to_node_id == id)
            .map(|(i, e)| (i, e.clone()))
            .collect(),
    }
}

/// A complete publication prepared without touching storage. The caller owns
/// when, and in which batch, its writes are applied.
pub struct PreparedGraphPublication {
    ops: Vec<WriteOp>,
    generation: String,
    catalog: Catalog,
}
impl PreparedGraphPublication {
    pub fn ops(&self) -> &[WriteOp] {
        &self.ops
    }
    pub fn generation(&self) -> &str {
        &self.generation
    }
    /// The content hash of the complete stored record at `address`.
    pub fn record_digest(&self, address: GraphAddress) -> Option<&str> {
        self.catalog.row(address).map(|row| row.hash.as_str())
    }
    /// The Resource a Surface shows, from the complete catalog.
    pub fn shown_resource(&self, surface: Uuid) -> Option<Uuid> {
        self.catalog.row(GraphAddress::Surface(surface))?.shown
    }
}
impl<B: Backend> AddressableGraphStore<B> {
    /// Publish immutable records and catalog, then their head pointer. Existing
    /// resident readers retain their prior generation until an explicit refresh.
    pub async fn write_recorded_graph(&self, graph: &Graph) -> Result<String, StoreError> {
        let prepared = self.prepare_recorded_graph(graph)?;
        let t = Instant::now();
        let held = if publish_phases::skip_existing() {
            self.held_keys().await
        } else {
            Default::default()
        };
        let ops: Vec<WriteOp> = prepared
            .ops
            .iter()
            .filter(|op| !matches!(op, WriteOp::Put { key, .. } if held.contains(key)))
            .cloned()
            .collect();
        record("skip.held_keys", t.elapsed());
        publish_phases::set_written(ops.len(), prepared.ops.len());
        let t = Instant::now();
        self.backend.apply(&ops).await?;
        record("apply", t.elapsed());
        let t = Instant::now();
        let generation = prepared.generation.clone();
        drop(prepared);
        record("drop_prepared", t.elapsed());
        Ok(generation)
    }
    /// Encode a complete publication without writing. Refuses a residency-limited
    /// view, which cannot become complete truth.
    pub fn prepare_recorded_graph(
        &self,
        graph: &Graph,
    ) -> Result<PreparedGraphPublication, StoreError> {
        if graph
            .known_coverage()
            .limits
            .iter()
            .any(|l| l.layer == CoverageLayer::Residency)
        {
            return Err(fail(
                "cannot publish a residency-limited view as complete truth",
            ));
        }
        let t = Instant::now();
        let snapshot = graph.to_snapshot_at(0);
        record("snapshot", t.elapsed());
        let t = Instant::now();
        let mut loaded =
            Graph::try_from_recorded_snapshot(&snapshot).map_err(|e| fail(e.to_string()))?;
        record("reload_check.from_snapshot", t.elapsed());
        let t = Instant::now();
        loaded
            .install_facets(graph.facets().clone())
            .map_err(|e| fail(e.to_string()))?;
        record("reload_check.install_facets", t.elapsed());
        let t = Instant::now();
        drop(loaded);
        record("reload_check.drop", t.elapsed());
        let t = Instant::now();
        let mut catalog = Catalog {
            version: 1,
            globals: snapshot.clone(),
            entries: vec![],
            navigation: NavigationIndex {
                entries: vec![],
                visits: vec![],
                owners: vec![],
                identities: vec![],
                digest: hash(&encode(snapshot.navigation.snapshot())?),
            },
            orphan_facets: graph.facets().clone(),
            pending: PendingIndex {
                retention: graph.pending_link_state().retention,
                owners: vec![],
            },
        };
        catalog.globals.nodes.clear();
        catalog.globals.edges.clear();
        catalog.globals.resources.clear();
        catalog.globals.resource_edges.clear();
        catalog.globals.shown_resources.clear();
        catalog.globals.navigation = Default::default();
        record("catalog_init", t.elapsed());
        let legacy = publish_phases::legacy();
        let t = Instant::now();
        let (edge_index, shown_index, resource_edge_index) = if legacy {
            (None, None, None)
        } else {
            let mut shown: HashMap<&str, &PersistedShownResource> = HashMap::new();
            for b in &snapshot.shown_resources {
                shown.entry(b.surface_id.as_str()).or_insert(b);
            }
            (
                Some(edges_by_endpoint(&snapshot.edges)),
                Some(shown),
                Some(edges_by_endpoint(&snapshot.resource_edges)),
            )
        };
        record("index_build", t.elapsed());
        let mut ops = vec![];
        let (mut t_edges, mut t_shown, mut t_facets, mut t_pinned, mut t_encode) =
            Default::default();
        let lap = |acc: &mut std::time::Duration, t: &mut Instant| {
            let now = Instant::now();
            *acc += now - *t;
            *t = now;
        };
        for node in &snapshot.nodes {
            let mut t = Instant::now();
            let id = Uuid::parse_str(&node.node_id).map_err(|e| fail(e.to_string()))?;
            catalog.orphan_facets.remove_node(&id);
            let facets = graph
                .facets()
                .facets_of(&id)
                .map(|f| {
                    f.iter()
                        .map(|(k, v)| (k.as_str().to_owned(), v.clone()))
                        .collect()
                })
                .unwrap_or_default();
            lap(&mut t_facets, &mut t);
            let edges = edges_of(&snapshot.edges, edge_index.as_ref(), &node.node_id);
            lap(&mut t_edges, &mut t);
            let shown = match &shown_index {
                Some(index) => index.get(node.node_id.as_str()).copied(),
                None => snapshot
                    .shown_resources
                    .iter()
                    .find(|b| b.surface_id == node.node_id),
            }
            .map(|b| Uuid::parse_str(&b.resource_id))
            .transpose()
            .map_err(|e| fail(e.to_string()))?;
            lap(&mut t_shown, &mut t);
            let pinned = graph
                .get_node_key_by_id(id)
                .and_then(|k| graph.node_is_pinned(k))
                .unwrap_or(false);
            lap(&mut t_pinned, &mut t);
            let row = IndexRow {
                address: GraphAddress::Surface(id),
                hash: String::new(),
                shown,
                pinned,
                declaration: false,
            };
            self.append_node(
                &mut catalog,
                &mut ops,
                row,
                StoredNode::Surface {
                    node: node.clone(),
                    facets,
                    edges,
                },
            )?;
            lap(&mut t_encode, &mut t);
        }
        record("surface.facets", t_facets);
        record("surface.edges", t_edges);
        record("surface.shown", t_shown);
        record("surface.pinned", t_pinned);
        record("surface.encode_hash", t_encode);
        let (mut r_edges, mut r_encode) = Default::default();
        for record_ in &snapshot.resources {
            let mut t = Instant::now();
            let id = ResourceNode::for_term(&record_.canonical_iri).id();
            let edges = match resource_edge_index.as_ref() {
                Some(index) => edges_of(&snapshot.resource_edges, Some(index), &id.to_string()),
                // The original scan, formatting the id twice per edge.
                None => snapshot
                    .resource_edges
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| {
                        e.from_node_id == id.to_string() || e.to_node_id == id.to_string()
                    })
                    .map(|(i, e)| (i, e.clone()))
                    .collect(),
            };
            lap(&mut r_edges, &mut t);
            let declaration = record_.facets.iter().any(|f| {
                f.facet == kernel::graph::predicate_declarations::PREDICATE_DECLARATIONS_FACET
            });
            self.append_node(
                &mut catalog,
                &mut ops,
                IndexRow {
                    address: GraphAddress::Resource(id),
                    hash: String::new(),
                    shown: None,
                    pinned: false,
                    declaration,
                },
                StoredNode::Resource {
                    record: record_.clone(),
                    edges,
                },
            )?;
            lap(&mut r_encode, &mut t);
        }
        record("resource.edges", r_edges);
        record("resource.encode_hash", r_encode);
        let t = Instant::now();
        pending::write(
            self,
            &graph.retained_pending_link_state(),
            &mut catalog.pending,
            &mut ops,
        )?;
        record("pending", t.elapsed());
        let t = Instant::now();
        navigation::write(
            self,
            snapshot.navigation.snapshot(),
            &mut catalog.navigation,
            &mut ops,
        )?;
        record("navigation", t.elapsed());
        let t = Instant::now();
        let bytes = encode(&catalog)?;
        let generation = hash(&bytes);
        ops.push(WriteOp::Put {
            key: self.key(&format!("catalog/{generation}")),
            value: bytes,
        });
        ops.push(WriteOp::Put {
            key: self.key("head"),
            value: encode(&generation)?,
        });
        record("catalog_encode_hash", t.elapsed());
        let t = Instant::now();
        drop(edge_index);
        drop(shown_index);
        drop(resource_edge_index);
        drop(snapshot);
        record("drop_snapshot", t.elapsed());
        Ok(PreparedGraphPublication {
            ops,
            generation,
            catalog,
        })
    }
    /// DROPPABLE gc prototype (candidate a): delete every key under this
    /// graph's addressable prefix that is not `head`, `policy` or named by the
    /// head's catalog, in one batch. Returns (listed, deleted).
    pub async fn sweep(&self) -> Result<(usize, usize), StoreError> {
        let t = Instant::now();
        let listed = self.backend.list(&self.key("")).await?;
        record("sweep.list", t.elapsed());
        let t = Instant::now();
        let (generation, catalog, _) = self.catalog().await?;
        let keep = named(&self.key(""), &generation, &catalog);
        record("sweep.named", t.elapsed());
        let (head, policy) = (self.key("head"), self.key("policy"));
        let mut ops: Vec<WriteOp> = listed
            .iter()
            .filter(|k| **k != head && **k != policy && !keep.contains(*k))
            .map(|k| WriteOp::Delete { key: k.clone() })
            .collect();
        ops.sort_by(|a, b| match (a, b) {
            (WriteOp::Delete { key: a }, WriteOp::Delete { key: b }) => a.cmp(b),
            _ => std::cmp::Ordering::Equal,
        });
        let t = Instant::now();
        self.backend.apply(&ops).await?;
        record("sweep.apply", t.elapsed());
        Ok((listed.len(), ops.len()))
    }
    /// DROPPABLE: the keys the current head names, the catalog included.
    #[doc(hidden)]
    pub async fn head_named_keys(&self) -> Result<std::collections::HashSet<String>, StoreError> {
        let (generation, catalog, _) = self.catalog().await?;
        Ok(named(&self.key(""), &generation, &catalog))
    }
    /// The content-addressed keys the current head's catalog names: its
    /// records, navigation rows, pending owners and the catalog itself.
    async fn held_keys(&self) -> std::collections::HashSet<String> {
        let mut held = std::collections::HashSet::new();
        let Ok((generation, catalog, _)) = self.catalog().await else {
            return held;
        };
        held.insert(self.key(&format!("catalog/{generation}")));
        for row in &catalog.entries {
            held.insert(self.record_key(row.address, &row.hash));
        }
        for (kind, digests) in [
            ("entry", &catalog.navigation.entries),
            ("visit", &catalog.navigation.visits),
            ("owner", &catalog.navigation.owners),
        ] {
            for digest in digests {
                held.insert(self.key(&format!("navigation/{kind}/{digest}")));
            }
        }
        for (id, digest) in &catalog.pending.owners {
            held.insert(self.key(&format!("pending/{id}/{digest}")));
        }
        held
    }
    fn append_node(
        &self,
        catalog: &mut Catalog,
        ops: &mut Vec<WriteOp>,
        mut row: IndexRow,
        node: StoredNode,
    ) -> Result<(), StoreError> {
        let bytes = encode(&node)?;
        row.hash = hash(&bytes);
        ops.push(WriteOp::Put {
            key: self.record_key(row.address, &row.hash),
            value: bytes,
        });
        catalog.entries.push(row);
        Ok(())
    }
}
impl<B: Backend + Sync> AddressableGraphStore<B> {
    /// DROPPABLE gc prototype (candidate b): one transaction reads the head
    /// under the writer lock, leaves out Puts it names (skip held writes) and
    /// deletes what it names that the new publication does not (superseded
    /// records, navigation rows, pending owners and the old catalog). Both are
    /// decided against the same head, so every key the new head names is
    /// either still held or written in this batch.
    pub async fn write_recorded_graph_collecting(&self, graph: &Graph) -> Result<String, StoreError> {
        let prepared = self.prepare_recorded_graph(graph)?;
        let t = Instant::now();
        let prefix = self.key("");
        let new = named(&prefix, &prepared.generation, &prepared.catalog);
        record("gc.named_new", t.elapsed());
        let generation = prepared.generation.clone();
        let ops = prepared.ops;
        let prepared_len = ops.len();
        let tally: std::sync::Arc<std::sync::Mutex<(usize, usize, std::time::Duration)>> =
            Default::default();
        let sink = tally.clone();
        let t = Instant::now();
        self.backend
            .transact(Box::new(move |reader: &dyn muniment::TransactionReader| {
                let decide = Instant::now();
                let old = held_by_head(reader, &prefix).unwrap_or_default();
                let mut out: Vec<WriteOp> = ops
                    .into_iter()
                    .filter(|op| !matches!(op, WriteOp::Put { key, .. } if old.contains(key)))
                    .collect();
                let mut deletes: Vec<&String> = old.difference(&new).collect();
                deletes.sort();
                let removed = deletes.len();
                out.extend(deletes.into_iter().map(|key| WriteOp::Delete { key: key.clone() }));
                *sink.lock().expect("tally") = (out.len() - removed, removed, decide.elapsed());
                out
            }))
            .await?;
        let (written, removed, decide) = *tally.lock().expect("tally");
        record("gc.decide", decide);
        record("apply", t.elapsed());
        publish_phases::set_written(written, prepared_len);
        publish_phases::set_deleted(removed);
        Ok(generation)
    }
}
/// DROPPABLE gc prototype: the keys a publication names under `prefix`
/// (`graphs/<id>/resident/v1/`), as `record_key` and the navigation and
/// pending writers spell them, the catalog included.
fn named(prefix: &str, generation: &str, catalog: &Catalog) -> std::collections::HashSet<String> {
    let mut keys = std::collections::HashSet::new();
    keys.insert(format!("{prefix}catalog/{generation}"));
    for row in &catalog.entries {
        let layer = match row.address {
            GraphAddress::Surface(_) => "surface",
            GraphAddress::Resource(_) => "resource",
        };
        keys.insert(format!("{prefix}nodes/{layer}/{}/{}", row.address.id(), row.hash));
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
/// What the head names, read inside a transaction; `None` with no head or an
/// unreadable catalog (then nothing is skipped and nothing deleted).
fn held_by_head(
    reader: &dyn muniment::TransactionReader,
    prefix: &str,
) -> Option<std::collections::HashSet<String>> {
    let head = reader.get(&format!("{prefix}head")).ok()??;
    let generation: String = decode(&head).ok()?;
    let bytes = reader.get(&format!("{prefix}catalog/{generation}")).ok()??;
    let catalog: Catalog = checked(&bytes, &generation).ok()?;
    Some(named(prefix, &generation, &catalog))
}
