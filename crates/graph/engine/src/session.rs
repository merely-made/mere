use std::fmt;
use std::sync::Arc;

use periplus::FacetStore;
use serde::Serialize;
use serde::de::DeserializeOwned;
use uuid::Uuid;

use crate::model::{
    Attributed, Author, CoverageNote, PersistedEdge, PersistedResourceRecord, ResourceDelta,
    ResourceStore,
};
use crate::projection::RdfSource;

mod changes;
mod journal;
mod merge;
mod replay_point;
mod visibility;

pub use changes::{ChangeEdits, ChangeSet, Left, LeftReason};
pub use journal::SessionJournal;
pub use merge::{MergeGraph, MergePart, MergeTouch};
pub use replay_point::ReplayPoint;
pub use visibility::PersonalView;

pub type Recorder<D> = Arc<dyn Fn(&D) + Send + Sync + 'static>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayRefused {
    pub position: usize,
    pub reason: crate::model::resource_rules::ContentError,
}

impl fmt::Display for ReplayRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "replayed entry {} refused: {}",
            self.position, self.reason
        )
    }
}

impl std::error::Error for ReplayRefused {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnRefusal {
    Stop,
    Drop,
}

pub trait SessionGraph: RdfSource + Clone + Default + Sized + 'static {
    type Delta: Clone
        + fmt::Debug
        + PartialEq
        + Serialize
        + DeserializeOwned
        + Send
        + Sync
        + From<ResourceDelta>
        + 'static;
    type Edit;
    type Snapshot: Clone + fmt::Debug + Serialize + DeserializeOwned;
    type Held: Clone + fmt::Debug + Default + PartialEq + Serialize + DeserializeOwned;
    type Part: Clone + fmt::Debug + PartialEq;
    type Carry: Clone;

    fn to_snapshot(&self) -> Self::Snapshot;
    fn snapshot_json(
        &self,
        rest: impl AsyncFn(),
    ) -> impl Future<Output = Result<Vec<u8>, String>> {
        async move {
            let bytes = serde_json::to_vec(&self.to_snapshot());
            rest().await;
            bytes.map_err(|error| error.to_string())
        }
    }
    fn from_snapshot(snapshot: &Self::Snapshot, recorded: bool) -> Result<Self, String>;
    fn facets(&self) -> &FacetStore<Uuid>;
    fn install_facets(&mut self, facets: FacetStore<Uuid>) -> Result<(), String>;

    fn carry_from(baseline: &Self) -> Self::Carry;
    fn replay_carried(
        &mut self,
        carry: &mut Self::Carry,
        entries: &[Attributed<Self::Delta>],
        on_refusal: OnRefusal,
    ) -> Result<(), ReplayRefused>;
    fn repair_checkpoint(carry: &Self::Carry, graph: &mut Self);
    fn replay_tail(&mut self, entries: &[Attributed<Self::Delta>]) -> Result<(), ReplayRefused>;
    fn replay_as(&mut self, author: &Author, deltas: &[Self::Delta]);
    fn replay_matches(replay: &Self, candidate: &Self) -> Result<bool, String>;

    fn edit_of(delta: &Self::Delta, author: &Author) -> Result<Self::Edit, String>;
    fn apply(&mut self, edit: Self::Edit) -> Result<(), String>;
    fn set_recorder(&mut self, recorder: Option<Recorder<Self::Delta>>);
    fn write_as<R>(&mut self, author: Author, write: impl FnOnce(&mut Self) -> R) -> R;

    fn revert(
        change: &[Self::Delta],
        before: &Self,
        after: &Self,
        live: &Self,
    ) -> (Vec<Self::Delta>, Vec<Self::Part>);
    fn reaches(edits: &[Self::Delta], part: &Self::Part) -> bool;

    fn current_session(&self) -> u64;
    fn set_current_session(&mut self, launch: u64);
    fn set_browsing_idle_gap_ms(&mut self, idle_gap_ms: u64);
    fn observation_revision(&self) -> u64;
    fn clear_semantic_context(&mut self);
    fn copy_semantic_context_from(&mut self, other: &Self);

    fn held(&self) -> Self::Held;
    fn restore_held(&mut self, held: Self::Held);
    fn retained(held: Self::Held) -> Self::Held;
    fn known_coverage(&self) -> &CoverageNote;
    fn set_known_coverage(&mut self, note: CoverageNote);

    fn resources(&self) -> &ResourceStore;
    fn validate_handles(&self) -> Result<(), String>;

    fn write_resource_record(
        &mut self,
        author: &Author,
        id: Uuid,
        record: Option<PersistedResourceRecord>,
    ) -> Result<(), String> {
        let delta = Self::Delta::from(ResourceDelta::ReplaySetResourceRecordById {
            resource_id: id.to_string(),
            record,
        });
        self.apply(Self::edit_of(&delta, author)?)
    }

    fn write_resource_edges(
        &mut self,
        author: &Author,
        from: Uuid,
        to: Uuid,
        edges: Vec<PersistedEdge>,
    ) -> Result<(), String> {
        let delta = Self::Delta::from(ResourceDelta::ReplaySetResourceEdgesByIds {
            from_resource_id: from.to_string(),
            to_resource_id: to.to_string(),
            edges,
        });
        self.apply(Self::edit_of(&delta, author)?)
    }
}
