#![doc(html_root_url = "https://docs.rs/host-runtime/0.0.1")]

#[cfg(test)]
extern crate self as pandect;
#[cfg(test)]
#[path = "../tests/support/mod.rs"]
mod test_surface;

pub mod access;
pub mod authoring;
pub mod application_settings_store;
pub mod common_graph;
pub use catchment::shared_root;
pub mod facet_store;
pub use catchment::slot_guard;
pub mod document;
pub mod graph_codicil;
pub mod graph_placement;
pub mod graph_session;
pub mod history_page_settings;
pub mod merge_rules;
pub mod manifest;
pub mod network_settings;
mod personal_view;
pub use eidetic::memory as retention;
#[cfg(not(target_arch = "wasm32"))]
pub mod session_graph_store;
pub mod stored_theme;
#[cfg(all(feature = "personal-sync", not(target_arch = "wasm32")))]
pub mod domain_graph;
#[cfg(all(feature = "personal-sync", not(target_arch = "wasm32")))]
pub mod personal_sync;
pub mod product_codicil;
pub mod cartography_geometry;
pub mod saved_scene;
pub mod transfer;
#[cfg(all(feature = "personal-sync", not(target_arch = "wasm32")))]
pub mod transfer_offer;
pub mod view_state;

pub use application_settings_store::{
    APPLICATION_SETTINGS_DIR, APPLICATION_SETTINGS_FILENAME, ApplicationSettings, FilterListChoice,
    OmnibarEnter, ReaderColors, ShellbarEdge,
    application_settings_exist, application_settings_path, load_application_settings,
    save_application_settings,
};
pub use history_page_settings::{HistoryPageSettings, HistorySessions, NewTileOpens};
pub use network_settings::{
    FixedProxySettings, NetworkSettings, PrivateNameSettings, ProxyChoice, ProxyScriptSettings,
};
pub use eidetic::schema_facets::{
    ContentClassCodicil, SchemaFacetValidator, content_class_schema_definition,
    content_class_schema_ref, load_content_class, save_content_class,
};
pub use sporran::PERSONAS_DIR;
pub const SESSIONS_DIR: &str = "sessions";
pub use facet_store::{
    AcceptAll, ExpiringFacet, FacetError, FacetId, FacetValidator, NODE_FACETS_FILE,
    NodeFacetStore, NodeFacets, copy_node_facets, load_node_facets, node_facets_path,
    read_expiring_facet, save_node_facets,
};
pub use graph_session::{
    Applied, Change, ChangeKind, DEFAULT_CHECKPOINT_INTERVAL, DroppedChoice,
    GraphAdmissionValidator, GraphRevision, GraphSession, GraphValidator, Kept, MereSessions,
    MergeChoice, MergeConflict, MergeMatch, Merged, Pending, PendingMerge, PinnedView, Publication,
    PublicationHook, PublicationWrites, PublishedGeneration, RESOURCE_DIGEST_ALGORITHM,
    RESOURCE_DIGEST_VERSION, Refused, ResourceDigest, Reverted, SESSIONS_PREFIX, SessionBackend,
    SessionError, ViewEntry, ViewKey, branched_session_name, forked_session_name,
    picked_session_name,
};
pub use identity::StartupUnlockMode;
pub use catchment::{GraphId, SessionId};
pub use mere::model::author::{Author, AuthorKind};
pub use manifest::{
    CodicilId, GraphSessionManifest, HOST_FIELDS_AT_TOP_LEVEL, Lineage, MANIFEST_SCHEMA_VERSION,
    OLD_HOST_KEYS,
    MergedMark, PersonaId, PickedFrom, TrashMark,
};
pub use catchment::{
    DEFAULT_KEPT_BYTES, DomainId, KEEP_SETTING_SCHEMA, KEEP_SETTING_SLOT, KeepPageText, Keeping,
    MAX_KEPT_BYTES, MERE_RECORD_SCHEMA, MERES_DIR, MereBlobRef, MereId, MereRecord, PlainCustody,
    RESERVOIR_DB_FILENAME, RESERVOIR_DIR, RETAINED_DB_FILENAME, ReservoirError, RetainedCustody,
    RetainedText, SealedValues, SharedSealer, mere_dir, reservoir_dir, retained_path,
};
#[cfg(not(target_arch = "wasm32"))]
pub use catchment::{
    open_mere_archive_backend, open_mere_backend, open_mere_retained_backend,
    open_reservoir_backend,
};
pub type ReservoirStore<B> = catchment::ReservoirStore<B, Author>;
pub type MereApplicationAccess = catchment::MereApplicationAccess<Author>;
pub use cartography_geometry::{CartographyGeometry, SavedMosaic, SavedRegion};
pub use saved_scene::{
    SAVED_SCENE_FACET, SAVED_SCENE_FACET_V2, SAVED_SCENE_FACET_V3, SavedDynamics, SavedRolesV1,
    SavedSceneV2, SavedSceneV3,
};
pub use stored_theme::{FontStacks, StoredTheme};
pub use view_state::{UNTAGGED_VIEW_STATE, ViewState};
