// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use super::*;
use hodograph::{EntrySnapshot, OwnerSnapshot, StemmaSnapshot, VisitSnapshot};
use kernel::graph::history::NodeHistoryOwner;
use kernel::persistence::{GraphSnapshot, PersistedEdge, PersistedNode, PersistedResourceRecord};
pub(super) type Navigation = StemmaSnapshot<String, String, NodeHistoryOwner, ()>;
pub(super) type Entry = EntrySnapshot<String, String>;
pub(super) type Visit = VisitSnapshot<()>;
pub(super) type Owner = OwnerSnapshot<NodeHistoryOwner>;
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct IndexRow {
    pub address: GraphAddress,
    pub hash: String,
    pub shown: Option<Uuid>,
    pub pinned: bool,
    pub declaration: bool,
}
/// A catalog in memory, and versions 1 and 2's stored form. From version 3
/// the rows are stored in chunks a [root](Root) names in order (`chunks`),
/// so `entries` is not stored in the root.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Catalog {
    pub version: u8,
    pub globals: GraphSnapshot,
    pub entries: Vec<IndexRow>,
    pub navigation: NavigationIndex,
    pub orphan_facets: NodeFacetStore,
    pub pending: PendingIndex,
    /// The digests of the row chunks, in row order (version 3).
    #[serde(skip)]
    pub chunks: Vec<String>,
    /// Where each chunk's rows end in `entries`, beside `chunks`.
    #[serde(skip)]
    pub bounds: Vec<usize>,
    /// Each row's position by address, built on the first lookup once the
    /// rows are complete (catalog assessment: `row` was a scan, so a full
    /// reader's selection was quadratic).
    #[serde(skip)]
    pub index: std::sync::OnceLock<BTreeMap<GraphAddress, usize>>,
}
/// A version 3 catalog as stored: the rows' chunks by digest in order, the
/// rest whole. Its digest is the generation, so the generation still names
/// every row through the chunk digests.
#[derive(Serialize)]
pub(super) struct Root<'a> {
    pub version: u8,
    pub globals: &'a GraphSnapshot,
    pub chunks: &'a [String],
    pub navigation: &'a NavigationIndex,
    pub orphan_facets: &'a NodeFacetStore,
    pub pending: &'a PendingIndex,
}
/// Any stored catalog: rows inline (versions 1 and 2) or chunked (3).
#[derive(Deserialize)]
struct Stored {
    version: u8,
    globals: GraphSnapshot,
    #[serde(default)]
    entries: Option<Vec<IndexRow>>,
    #[serde(default)]
    chunks: Option<Vec<String>>,
    navigation: NavigationIndex,
    orphan_facets: NodeFacetStore,
    pending: PendingIndex,
}
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct PendingIndex {
    pub retention: kernel::graph::PendingLinkRetention,
    pub owners: Vec<(Uuid, String)>,
}
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct NavigationIndex {
    pub entries: Vec<String>,
    pub visits: Vec<String>,
    pub owners: Vec<String>,
    pub identities: Vec<NodeHistoryOwner>,
    pub digest: String,
}
/// The catalog version this binary writes. Version 2 records list their
/// edges without version 1's snapshot index (engine split D175); version 3
/// stores the rows in content-defined chunks (catalog assessment, DROPPABLE).
pub(super) const VERSION: u8 = 3;
/// Rows per chunk on average: a row closes its chunk when its address hashes
/// to 0 modulo this, so a chunk's bounds depend only on which rows exist.
pub(super) const CHUNK_TARGET: u32 = 128;
/// Whether the row at `address` closes its chunk.
pub(super) fn closes(address: GraphAddress) -> bool {
    let tag: &[u8] = match address {
        GraphAddress::Surface(_) => b"s",
        GraphAddress::Resource(_) => b"r",
    };
    let mut hasher = blake3::Hasher::new();
    hasher.update(tag);
    hasher.update(address.id().as_bytes());
    let digest = hasher.finalize();
    let head: [u8; 4] = digest.as_bytes()[..4].try_into().expect("four bytes");
    u32::from_le_bytes(head) % super::diag::chunk_target(CHUNK_TARGET) == 0
}
/// A stored node. Each edge with both endpoints in the stratum is listed by
/// both endpoints' records, in snapshot order; the reader merges the two copies
/// by pair and restores the snapshot's order from content (D175).
#[derive(Clone, Serialize, Deserialize)]
pub(super) enum StoredNode {
    Surface {
        node: PersistedNode,
        facets: Vec<(String, serde_json::Value)>,
        edges: Vec<PersistedEdge>,
    },
    Resource {
        record: PersistedResourceRecord,
        edges: Vec<PersistedEdge>,
    },
}
impl StoredNode {
    pub fn edges(&self) -> &[PersistedEdge] {
        match self {
            Self::Surface { edges, .. } | Self::Resource { edges, .. } => edges,
        }
    }
}
/// A version 1 record: each edge with its position in the snapshot's edge
/// column. It still loads, the position ignored; the next publication
/// rewrites it.
#[derive(Deserialize)]
#[cfg_attr(test, derive(Serialize))]
pub(super) enum StoredNodeV1 {
    Surface {
        node: PersistedNode,
        facets: Vec<(String, serde_json::Value)>,
        edges: Vec<(usize, PersistedEdge)>,
    },
    Resource {
        record: PersistedResourceRecord,
        edges: Vec<(usize, PersistedEdge)>,
    },
}
impl From<StoredNodeV1> for StoredNode {
    fn from(node: StoredNodeV1) -> Self {
        let plain =
            |edges: Vec<(usize, PersistedEdge)>| edges.into_iter().map(|(_, e)| e).collect();
        match node {
            StoredNodeV1::Surface {
                node,
                facets,
                edges,
            } => Self::Surface {
                node,
                facets,
                edges: plain(edges),
            },
            StoredNodeV1::Resource { record, edges } => Self::Resource {
                record,
                edges: plain(edges),
            },
        }
    }
}
pub(super) fn fail(message: impl Into<String>) -> StoreError {
    StoreError::Codec(message.into())
}
pub(super) fn encode<T: Serialize + ?Sized>(value: &T) -> Result<Vec<u8>, StoreError> {
    serde_json::to_vec(value).map_err(|e| fail(e.to_string()))
}
pub(super) fn decode<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T, StoreError> {
    serde_json::from_slice(bytes).map_err(|e| fail(e.to_string()))
}
pub(super) fn hash(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}
pub(super) fn checked<T: serde::de::DeserializeOwned>(
    bytes: &[u8],
    digest: &str,
) -> Result<T, StoreError> {
    if hash(bytes) != digest {
        return Err(fail("addressable record checksum mismatch"));
    }
    decode(bytes)
}
/// The catalog stored at `generation`, checked: its digest and a version
/// this binary reads (1 to 3). A version 3 catalog comes back with its rows
/// still to read: pass each of `chunks` to [`add_chunk`], then [`finish`].
pub(super) fn parse_catalog(bytes: &[u8], generation: &str) -> Result<Catalog, StoreError> {
    let stored: Stored = checked(bytes, generation)?;
    let (entries, chunks) = match (stored.version, stored.entries, stored.chunks) {
        (1 | 2, Some(entries), None) => (entries, vec![]),
        (3, None, Some(chunks)) => (vec![], chunks),
        _ => return Err(fail("unsupported addressable graph version")),
    };
    Ok(Catalog {
        version: stored.version,
        globals: stored.globals,
        entries,
        navigation: stored.navigation,
        orphan_facets: stored.orphan_facets,
        pending: stored.pending,
        chunks,
        bounds: vec![],
        index: Default::default(),
    })
}
/// Append the rows of the chunk stored as `bytes` under `digest`, checked.
pub(super) fn add_chunk(catalog: &mut Catalog, bytes: &[u8], digest: &str) -> Result<(), StoreError> {
    let rows: Vec<IndexRow> = checked(bytes, digest)?;
    if rows.is_empty() {
        return Err(fail("empty catalog chunk"));
    }
    catalog.entries.extend(rows);
    catalog.bounds.push(catalog.entries.len());
    Ok(())
}
/// One row per address.
pub(super) fn finish(catalog: Catalog) -> Result<Catalog, StoreError> {
    let unique: BTreeSet<_> = catalog.entries.iter().map(|e| e.address).collect();
    if unique.len() != catalog.entries.len() {
        return Err(fail("duplicate catalog address"));
    }
    Ok(catalog)
}
impl Catalog {
    pub fn row(&self, address: GraphAddress) -> Option<&IndexRow> {
        let index = self.index.get_or_init(|| {
            (self.entries.iter().enumerate())
                .map(|(i, e)| (e.address, i))
                .collect()
        });
        index.get(&address).map(|&i| &self.entries[i])
    }
}
impl<B: Backend> AddressableGraphStore<B> {
    pub(super) fn record_key(&self, address: GraphAddress, digest: &str) -> String {
        let layer = match address {
            GraphAddress::Surface(_) => "surface",
            GraphAddress::Resource(_) => "resource",
        };
        self.key(&format!("nodes/{layer}/{}/{digest}", address.id()))
    }
    pub(super) fn chunk_key(&self, digest: &str) -> String {
        self.key(&format!("rows/{digest}"))
    }
    pub(super) async fn required(&self, key: &str) -> Result<Vec<u8>, StoreError> {
        self.backend
            .get(key)
            .await?
            .ok_or_else(|| fail(format!("missing addressable record: {key}")))
    }
    pub(super) async fn catalog(&self) -> Result<(String, Catalog, usize), StoreError> {
        let generation: String = decode(&self.required(&self.key("head")).await?)?;
        let bytes = self
            .required(&self.key(&format!("catalog/{generation}")))
            .await?;
        let mut catalog = parse_catalog(&bytes, &generation)?;
        let mut size = bytes.len();
        for digest in catalog.chunks.clone() {
            let chunk = self.required(&self.chunk_key(&digest)).await?;
            size += chunk.len();
            add_chunk(&mut catalog, &chunk, &digest)?;
        }
        Ok((generation, finish(catalog)?, size))
    }
    /// The record `row` names, decoded as its catalog's `version` wrote it.
    pub(super) async fn node(&self, row: &IndexRow, version: u8) -> Result<StoredNode, StoreError> {
        let bytes = self
            .required(&self.record_key(row.address, &row.hash))
            .await?;
        match version {
            1 => checked::<StoredNodeV1>(&bytes, &row.hash).map(StoredNode::from),
            _ => checked(&bytes, &row.hash),
        }
    }
}
