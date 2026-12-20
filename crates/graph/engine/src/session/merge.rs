use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use uuid::Uuid;

use super::SessionGraph;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MergePart {
    Node(Uuid),
    Edges(Uuid, Uuid),
    ResourceFacet(Uuid, String),
    Other,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MergeTouch {
    pub nodes: BTreeSet<Uuid>,
    pub edges: BTreeSet<(Uuid, Uuid)>,
    pub shown_surfaces: BTreeSet<Uuid>,
    pub session_level: bool,
}

pub trait MergeGraph: SessionGraph<Part: Ord + Serialize + DeserializeOwned> {

    fn part_of(edit: &Self::Delta) -> Option<Self::Part>;
    fn part_node(part: &Self::Part) -> Option<Uuid>;
    fn part_kind(part: &Self::Part) -> MergePart;
    fn part_value(&self, part: &Self::Part) -> Option<Value>;
    fn part_edits(
        &self,
        part: &Self::Part,
        value: Option<&Value>,
    ) -> Result<Vec<Self::Delta>, String>;

    fn node_ids(&self) -> BTreeSet<Uuid>;
    fn has_node(&self, id: Uuid) -> bool;
    fn copied_from(&self, id: Uuid, container: &str) -> Option<Uuid>;
    fn recreate_node_edits(&self, id: Uuid) -> Option<Vec<Self::Delta>>;
    fn incident_edge_edits(&self, nodes: &[Uuid]) -> Vec<Self::Delta>;

    fn merged_from_edit(node: Uuid, origin: Uuid, container: Option<String>)
    -> Option<Self::Delta>;
    fn remap_ids(edit: &Self::Delta, names: &BTreeMap<String, String>) -> Self::Delta;
    fn touched(edits: &[Self::Delta]) -> MergeTouch;
    fn replay_scratch(&mut self, edits: &[Self::Delta]);
}
