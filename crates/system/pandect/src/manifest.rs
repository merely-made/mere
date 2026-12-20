use std::path::PathBuf;
use std::time::SystemTime;

use catchment::{GraphId, SessionId};
pub use identity::PersonaId;
use mere::model::clock::wall_clock_now;
use serde::{Deserialize, Serialize};

pub const MANIFEST_SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CodicilId(pub String);

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct GraphSessionManifest {
    pub schema_version: u32,
    pub session_id: SessionId,
    pub root_graph_id: GraphId,
    #[serde(default)]
    pub sub_graph_refs: Vec<GraphId>,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub persona_id: PersonaId,
    pub created_at: SystemTime,
    pub updated_at: SystemTime,
    #[serde(default)]
    pub parent_session: Option<SessionId>,
    #[serde(default, alias = "consolidated_engrams")]
    pub consolidated_codicils: Vec<CodicilId>,
    #[serde(default)]
    pub last_consolidated_at: Option<SystemTime>,
    #[serde(default, skip_serializing_if = "serde_json::Map::is_empty")]
    pub extension: serde_json::Map<String, serde_json::Value>,
    #[serde(default)]
    pub storage_path: Option<PathBuf>,
    #[serde(default)]
    pub forked_at: Option<u64>,
    #[serde(default)]
    pub trashed: Option<TrashMark>,
    #[serde(default)]
    pub source_codicil: Option<CodicilId>,
    #[serde(default)]
    pub codicil_read_only: bool,
    #[serde(default)]
    pub picked_from: Option<PickedFrom>,
    #[serde(default)]
    pub lineage: Lineage,
    #[serde(default)]
    pub merged: Option<MergedMark>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub core_pack: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lineage {
    #[default]
    Fork,
    Branch,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MergedMark {
    pub into: SessionId,
    pub through: u64,
    pub at: SystemTime,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PickedFrom {
    pub session: SessionId,
    pub at: u64,
    pub container: uuid::Uuid,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrashMark {
    pub by: mere::model::author::Author,
    pub at: SystemTime,
}

impl GraphSessionManifest {
    pub fn new(session_id: SessionId, root_graph_id: GraphId) -> Self {
        let now = wall_clock_now();
        Self {
            schema_version: MANIFEST_SCHEMA_VERSION,
            session_id,
            root_graph_id,
            sub_graph_refs: Vec::new(),
            display_name: None,
            persona_id: PersonaId::default_persona(),
            created_at: now,
            updated_at: now,
            parent_session: None,
            consolidated_codicils: Vec::new(),
            last_consolidated_at: None,
            extension: serde_json::Map::new(),
            storage_path: None,
            forked_at: None,
            trashed: None,
            source_codicil: None,
            codicil_read_only: false,
            picked_from: None,
            lineage: Lineage::Fork,
            merged: None,
            core_pack: Some(mere::profile::core::digest().to_owned()),
        }
    }

    pub fn touch(&mut self) {
        self.updated_at = wall_clock_now();
    }

    pub fn set_parent(&mut self, parent: SessionId) {
        self.parent_session = Some(parent);
    }

    pub fn record_consolidation(&mut self, codicil: CodicilId) {
        self.consolidated_codicils.push(codicil);
        self.last_consolidated_at = Some(wall_clock_now());
    }
}

pub const OLD_HOST_KEYS: [&str; 3] = ["active_workers", "engine_profile", "policy"];

pub const HOST_FIELDS_AT_TOP_LEVEL: &str =
    "host fields at the top level, before the extension slot";

impl GraphSessionManifest {
    pub fn extension_get<T: serde::de::DeserializeOwned>(&self, key: &str) -> Option<T> {
        self.extension
            .get(key)
            .and_then(|value| serde_json::from_value(value.clone()).ok())
    }

    pub fn extension_set<T: Serialize>(
        &mut self,
        key: &str,
        value: &T,
    ) -> Result<(), serde_json::Error> {
        self.extension
            .insert(key.to_owned(), serde_json::to_value(value)?);
        Ok(())
    }
}

impl Serialize for GraphSessionManifest {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        GraphSessionManifest::serialize(self, serializer)
    }
}

impl<'de> Deserialize<'de> for GraphSessionManifest {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let object = serde_json::Map::<String, serde_json::Value>::deserialize(deserializer)?;
        if OLD_HOST_KEYS.iter().any(|key| object.contains_key(*key)) {
            return Err(mere::model::old_form::refuse(HOST_FIELDS_AT_TOP_LEVEL));
        }
        GraphSessionManifest::deserialize(serde_json::Value::Object(object))
            .map_err(D::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn fixture_session() -> SessionId {
        SessionId::from_uuid(Uuid::from_u128(0x1234_5678_90ab_cdef_1234_5678_90ab_cdef))
    }

    fn fixture_graph() -> GraphId {
        GraphId::from_uuid(Uuid::from_u128(0xabcd_ef01_2345_6789_abcd_ef01_2345_6789))
    }

    #[test]
    fn manifest_new_carries_schema_version_and_ids() {
        let m = GraphSessionManifest::new(fixture_session(), fixture_graph());
        assert_eq!(m.schema_version, MANIFEST_SCHEMA_VERSION);
        assert_eq!(m.session_id, fixture_session());
        assert_eq!(m.root_graph_id, fixture_graph());
        assert!(m.sub_graph_refs.is_empty());
        assert!(m.parent_session.is_none());
        assert!(m.consolidated_codicils.is_empty());
        assert_eq!(m.persona_id, PersonaId::default_persona());
        assert!(m.extension.is_empty());
    }

    #[test]
    fn manifest_round_trips_through_serde_json() {
        let mut m = GraphSessionManifest::new(fixture_session(), fixture_graph());
        m.display_name = Some("research-session".to_string());
        m.set_parent(SessionId::from_uuid(Uuid::from_u128(0xdeadbeef)));
        m.record_consolidation(CodicilId("codicil-hash-abc123".to_string()));
        m.extension_set("engine_profile", &"SessionScoped").unwrap();

        let json = serde_json::to_string(&m).expect("serialize");
        let restored: GraphSessionManifest = serde_json::from_str(&json).expect("deserialize");

        assert_eq!(restored.session_id, m.session_id);
        assert_eq!(restored.root_graph_id, m.root_graph_id);
        assert_eq!(restored.display_name, m.display_name);
        assert_eq!(restored.parent_session, m.parent_session);
        assert_eq!(restored.consolidated_codicils, m.consolidated_codicils);
        assert_eq!(restored.extension, m.extension);
        assert_eq!(
            restored
                .extension_get::<String>("engine_profile")
                .as_deref(),
            Some("SessionScoped")
        );
    }

    #[test]
    fn manifest_reads_the_legacy_consolidated_engrams_field() {
        let mut manifest = GraphSessionManifest::new(fixture_session(), fixture_graph());
        manifest.record_consolidation(CodicilId("legacy-id".to_string()));
        let mut value = serde_json::to_value(&manifest).unwrap();
        let object = value.as_object_mut().unwrap();
        let codicils = object.remove("consolidated_codicils").unwrap();
        object.insert("consolidated_engrams".to_string(), codicils);

        let restored: GraphSessionManifest = serde_json::from_value(value).unwrap();
        assert_eq!(
            restored.consolidated_codicils,
            vec![CodicilId("legacy-id".to_string())]
        );
    }

    #[test]
    fn manifest_loads_minimal_legacy_shape_via_serde_default() {
        let minimal = format!(
            r#"{{
                "schema_version": 1,
                "session_id": "{}",
                "root_graph_id": "{}",
                "created_at": {{ "secs_since_epoch": 0, "nanos_since_epoch": 0 }},
                "updated_at": {{ "secs_since_epoch": 0, "nanos_since_epoch": 0 }}
            }}"#,
            fixture_session().as_uuid(),
            fixture_graph().as_uuid(),
        );
        let restored: GraphSessionManifest =
            serde_json::from_str(&minimal).expect("legacy-shape deserialize");
        assert_eq!(restored.session_id, fixture_session());
        assert_eq!(restored.root_graph_id, fixture_graph());
        assert!(restored.sub_graph_refs.is_empty());
        assert!(restored.consolidated_codicils.is_empty());
        assert!(restored.extension.is_empty());
        assert_eq!(restored.persona_id, PersonaId::default_persona());
        assert_eq!(restored.picked_from, None);
        assert_eq!(
            restored.lineage,
            Lineage::Fork,
            "old sessions read as forks"
        );
        assert_eq!(restored.merged, None);
    }

    #[test]
    fn lineage_and_the_merged_mark_round_trip() {
        let mut manifest = GraphSessionManifest::new(fixture_session(), fixture_graph());
        manifest.lineage = Lineage::Branch;
        manifest.merged = Some(MergedMark {
            into: SessionId::from_uuid(Uuid::from_u128(5)),
            through: 4,
            at: SystemTime::UNIX_EPOCH,
        });
        let json = serde_json::to_value(&manifest).expect("serialize");
        assert_eq!(json["lineage"], "branch");
        let back: GraphSessionManifest = serde_json::from_value(json).expect("deserialize");
        assert_eq!(back.lineage, Lineage::Branch);
        assert_eq!(back.merged, manifest.merged);
    }

    #[test]
    fn a_part_picked_before_the_pick_record_still_loads_with_its_fork_fields() {
        let parent = SessionId::from_uuid(uuid::Uuid::from_u128(7));
        let legacy = format!(
            r#"{{
                "schema_version": 1,
                "session_id": "{}",
                "root_graph_id": "{}",
                "created_at": {{ "secs_since_epoch": 0, "nanos_since_epoch": 0 }},
                "updated_at": {{ "secs_since_epoch": 0, "nanos_since_epoch": 0 }},
                "parent_session": "{}",
                "forked_at": 3
            }}"#,
            fixture_session().as_uuid(),
            fixture_graph().as_uuid(),
            parent.as_uuid(),
        );
        let restored: GraphSessionManifest =
            serde_json::from_str(&legacy).expect("legacy pick deserialize");
        assert_eq!(restored.parent_session, Some(parent));
        assert_eq!(restored.forked_at, Some(3));
        assert_eq!(restored.picked_from, None);
        let mut picked = restored.clone();
        picked.picked_from = Some(PickedFrom {
            session: parent,
            at: 3,
            container: uuid::Uuid::from_u128(9),
        });
        let json = serde_json::to_string(&picked).expect("serialize");
        let back: GraphSessionManifest = serde_json::from_str(&json).expect("round trip");
        assert_eq!(back.picked_from, picked.picked_from);
    }

    #[test]
    fn a_manifest_with_host_fields_at_the_top_level_is_refused_by_name() {
        let manifest = GraphSessionManifest::new(fixture_session(), fixture_graph());
        let current = serde_json::to_value(&manifest).unwrap();
        assert!(serde_json::from_value::<GraphSessionManifest>(current.clone()).is_ok());
        for key in OLD_HOST_KEYS {
            let mut old = current.clone();
            old.as_object_mut()
                .unwrap()
                .insert(key.into(), serde_json::json!([]));
            let error = serde_json::from_value::<GraphSessionManifest>(old)
                .unwrap_err()
                .to_string();
            assert_eq!(
                mere::model::old_form::form_in(&error),
                Some(HOST_FIELDS_AT_TOP_LEVEL),
                "{key}: {error}"
            );
        }
    }

    #[test]
    fn touch_advances_updated_at() {
        let mut m = GraphSessionManifest::new(fixture_session(), fixture_graph());
        let original = m.updated_at;
        std::thread::sleep(std::time::Duration::from_millis(2));
        m.touch();
        assert!(m.updated_at > original);
    }

    #[test]
    fn record_consolidation_bumps_last_consolidated_at() {
        let mut m = GraphSessionManifest::new(fixture_session(), fixture_graph());
        assert!(m.last_consolidated_at.is_none());
        m.record_consolidation(CodicilId("e1".to_string()));
        assert!(m.last_consolidated_at.is_some());
        assert_eq!(m.consolidated_codicils.len(), 1);
    }

    #[test]
    fn default_persona_is_stable_across_calls() {
        let a = PersonaId::default_persona();
        let b = PersonaId::default_persona();
        assert_eq!(a, b);
    }
}
