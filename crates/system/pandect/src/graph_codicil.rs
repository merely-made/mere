pub use eidetic::ManifestId;
use eidetic::{ProvenanceOrigin, ProvenanceRecord, Result, SchemaRef, Store, Timestamp};
use mere::session::SessionGraph;
pub type GraphCandidate<G> = G;

use crate::graph_placement::PlacementProfile;
use crate::{Change, GraphSessionManifest, NodeFacetStore, ViewEntry, ViewState};

pub const GRAPH_SNAPSHOT_SCHEMA_ID: &[u8] = b"mere.graph-snapshot/v4";
pub const LEGACY_GRAPH_SNAPSHOT_SCHEMA_ID: &[u8] = b"mere.graph-snapshot/v1";
pub const V2_GRAPH_SNAPSHOT_SCHEMA_ID: &[u8] = b"mere.graph-snapshot/v2";
pub const V3_PROFILED_GRAPH_SNAPSHOT_SCHEMA_ID: &[u8] = b"mere.graph-snapshot/v3";
pub const PROFILED_GRAPH_SNAPSHOT_SCHEMA_ID: &[u8] = b"mere.graph-snapshot-profiled/v4";

pub fn profiled_graph_snapshot_schema_ref() -> SchemaRef {
    SchemaRef::from_id(ManifestId::of_blob(PROFILED_GRAPH_SNAPSHOT_SCHEMA_ID))
}

pub fn graph_snapshot_schema_ref() -> SchemaRef {
    SchemaRef::from_id(ManifestId::of_blob(GRAPH_SNAPSHOT_SCHEMA_ID))
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(bound = "")]
pub struct GraphCodicil<G: SessionGraph> {
    pub snapshot: G::Snapshot,
    #[serde(default)]
    pub facets: NodeFacetStore,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sessions: Vec<ArchivedSession<G>>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(bound = "")]
pub struct ArchivedSession<G: SessionGraph> {
    pub manifest: GraphSessionManifest,
    pub baseline: G::Snapshot,
    pub baseline_facets: NodeFacetStore,
    pub journal: Vec<mere::model::Attributed<G::Delta>>,
    pub changes: Vec<Change>,
    pub views: Vec<ArchivedView>,
}

impl<G: SessionGraph> std::fmt::Debug for GraphCodicil<G>
where
    G::Snapshot: std::fmt::Debug,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GraphCodicil")
            .field("snapshot", &self.snapshot)
            .field("facets", &self.facets)
            .field("sessions", &self.sessions)
            .finish()
    }
}

impl<G: SessionGraph> std::fmt::Debug for ArchivedSession<G>
where
    G::Snapshot: std::fmt::Debug,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ArchivedSession")
            .field("manifest", &self.manifest)
            .field("baseline", &self.baseline)
            .field("baseline_facets", &self.baseline_facets)
            .field("journal", &self.journal)
            .field("changes", &self.changes)
            .field("views", &self.views)
            .finish()
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ArchivedView {
    pub app: String,
    pub view: String,
    pub state: ViewState,
    pub log: Vec<ViewEntry>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(bound = "")]
pub struct ProfiledGraphCodicil<G: SessionGraph> {
    #[serde(flatten)]
    pub codicil: GraphCodicil<G>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement: Option<PlacementProfile>,
}

impl<G: SessionGraph> std::fmt::Debug for ProfiledGraphCodicil<G> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProfiledGraphCodicil")
            .field("codicil", &self.codicil)
            .field("placement", &self.placement)
            .finish()
    }
}

#[path = "graph_codicil_hook.rs"]
mod hook;
pub use hook::{
    BARE_SNAPSHOT, CodicilHook, list_graph_codicils_with, load_profiled_graph_codicil_sealed_with,
    open_codicil_as_session_sealed_with, save_graph_snapshot_codicil_sealed_with,
    save_profiled_graph_codicil_sealed_with, save_profiled_session_codicil_checked_with,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RedactionPolicy {
    pub include_thumbnails: bool,
    pub include_favicons: bool,
    pub include_session_state: bool,
}

impl Default for RedactionPolicy {
    fn default() -> Self {
        Self {
            include_thumbnails: false,
            include_favicons: false,
            include_session_state: false,
        }
    }
}

const PRIVATE_RUNTIME_FACETS:&[&str]=&["web.scroll","web.form_draft","web.viewer","web.compat","web.content","web.page_scale"];

impl RedactionPolicy {
    pub fn include_all() -> Self {
        Self {
            include_thumbnails: true,
            include_favicons: true,
            include_session_state: true,
        }
    }

    pub(crate) fn allows_facet(&self,facet:&str)->bool{
        self.include_session_state || !PRIVATE_RUNTIME_FACETS.contains(&facet)
    }

    fn apply_facets(&self, facets: &mut NodeFacetStore) {
        if self.include_session_state {
            return;
        }

        let nodes = facets.iter().map(|(node, _)| *node).collect::<Vec<_>>();
        for node in nodes {
            for &facet in PRIVATE_RUNTIME_FACETS {
                facets.remove(&node, &periplus::FacetId::new(facet));
            }
        }
    }
}

fn graph_codicil_provenance(created_at: Timestamp) -> ProvenanceRecord {
    ProvenanceRecord {
        origin: ProvenanceOrigin::Generated,
        upstream: Vec::new(),
        tooling: Some(concat!("pandect/graph-codicil@", env!("CARGO_PKG_VERSION")).to_string()),
        generated_at: created_at,
    }
}

pub fn codicil_short_id(id: &str) -> &str {
    id.get(..12).unwrap_or(id)
}

pub fn opened_codicil_session_name(source: Option<&str>, codicil: &str) -> String {
    format!(
        "{} (from {})",
        source.unwrap_or("Session"),
        codicil_short_id(codicil)
    )
}

pub fn parse_codicil_id(id: &str) -> std::result::Result<ManifestId, String> {
    eidetic::Hash::parse(id)
        .map(ManifestId)
        .map_err(|e| e.to_string())
}

pub fn archive_timestamp() -> Timestamp {
    Timestamp(
        mere::model::clock::wall_clock_now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64,
    )
}
