use super::Author;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LegacyResourceOriginResolution {
    pub statement_id: String,
    pub from_resource_id: Uuid,
    pub to_resource_id: Uuid,
}

pub const LEGACY_CONTENT_ORIGINS: &str = "semantic.legacy-content-origins/v1";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LegacyContentOrigin {
    pub kind: String,
    pub record_id: String,
    pub surface_id: Uuid,
    pub original_url: String,
    pub author: Option<Author>,
    pub uncertainty: Option<String>,
    pub original: serde_json::Value,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stored_legacy_shapes_are_the_kernels() {
        let id = Uuid::from_u128(1);
        let origin = LegacyResourceOriginResolution {
            statement_id: "s".into(),
            from_resource_id: id,
            to_resource_id: id,
        };
        let one = "00000000-0000-0000-0000-000000000001";
        assert_eq!(
            serde_json::to_string(&origin).unwrap(),
            format!(
                r#"{{"statement_id":"s","from_resource_id":"{one}","to_resource_id":"{one}"}}"#
            )
        );
        let note = LegacyContentOrigin {
            kind: "tag".into(),
            record_id: "r".into(),
            surface_id: id,
            original_url: "https://a.test/".into(),
            author: None,
            uncertainty: None,
            original: serde_json::json!({"n": 1}),
        };
        assert_eq!(
            serde_json::to_string(&note).unwrap(),
            format!(
                r#"{{"kind":"tag","record_id":"r","surface_id":"{one}","original_url":"https://a.test/","author":null,"uncertainty":null,"original":{{"n":1}}}}"#
            )
        );
        let moved = LegacyResourceOriginResolution {
            statement_id: "t".into(),
            ..origin.clone()
        };
        assert_ne!(
            serde_json::to_string(&moved).unwrap(),
            serde_json::to_string(&origin).unwrap()
        );
    }
}
