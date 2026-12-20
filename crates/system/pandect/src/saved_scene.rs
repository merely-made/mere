use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::cartography_geometry::CartographyGeometry;

pub const SAVED_SCENE_FACET: &str = "graphshell.saved-scene/v4";
pub const SAVED_SCENE_FACET_V3: &str = "graphshell.saved-scene/v3";
pub const SAVED_SCENE_FACET_V2: &str = "graphshell.saved-scene/v2";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedSceneV2 {
    pub name: String,
    pub selected: Vec<Uuid>,
    pub layout_strategy: Option<String>,
    pub physics_paused: bool,
    pub physics_damping: f32,
    #[serde(default = "default_physics_law")]
    pub physics_law: String,
    #[serde(default)]
    pub physics_overlays: Vec<String>,
    #[serde(default = "default_physics_kind_source")]
    pub physics_kind_source: String,
    #[serde(default = "default_physics_group_source")]
    pub physics_group_source: String,
    #[serde(default = "default_physics_mass_source")]
    pub physics_mass_source: String,
    #[serde(default = "default_physics_depth_source")]
    pub physics_depth_source: String,
    #[serde(default = "default_anchor_stiffness")]
    pub arrangement_pull: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrangement_roles: Option<SavedRolesV1>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dynamics: Option<SavedDynamics>,
    pub camera_offset: (f32, f32),
    pub camera_zoom: f32,
    pub default_handler: String,
    pub cartography: CartographyGeometry,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedRolesV1 {
    pub default: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub groups: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub items: BTreeMap<Uuid, String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SavedDynamics(Value);

impl SavedDynamics {
    pub fn from_value(value: Value) -> Self {
        Self(value)
    }

    pub fn value(&self) -> &Value {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedSceneV3 {
    pub name: String,
    pub selected: Vec<Uuid>,
    pub physics_paused: bool,
    pub dynamics: SavedDynamics,
    pub camera_offset: (f32, f32),
    pub camera_zoom: f32,
    pub default_handler: String,
    pub cartography: CartographyGeometry,
}

fn default_anchor_stiffness() -> f32 {
    12.0
}

fn default_physics_law() -> String {
    "spring.rapier".into()
}

fn default_physics_kind_source() -> String {
    "site".into()
}

fn default_physics_group_source() -> String {
    "site".into()
}

fn default_physics_mass_source() -> String {
    "degree".into()
}

fn default_physics_depth_source() -> String {
    "roots".into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dynamics_ride_as_the_value_they_were_written() {
        let value = serde_json::json!({"future": {"nested": [1, 2]}});
        let json = serde_json::to_value(SavedDynamics::from_value(value.clone())).unwrap();
        assert_eq!(json, value);
    }
}
