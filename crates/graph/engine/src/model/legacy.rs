// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! The legacy shapes current files still store: a placement's endpoint
//! choices, which `placement.json` writes as an empty list, and the content
//! origins a resource merge carries. Held unchanged (engine split lane 4); the
//! legacy translation receipt that also named the source mere is refused by
//! name (long-runs D78).

use super::Author;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// An explicit endpoint choice for an ambiguous carried handle. No raw handle is aliased.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LegacyResourceOriginResolution {
    pub statement_id: String,
    pub from_resource_id: Uuid,
    pub to_resource_id: Uuid,
}

/// Where a legacy surface's content came from, kept on the resource it moved to.
pub const LEGACY_CONTENT_ORIGINS: &str = "semantic.legacy-content-origins/v1";

/// One legacy surface record's origin, as the legacy content migration keeps it.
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

    /// The stored shapes, field for field: a placement's origins and a
    /// resource's content origins are written as these JSON objects.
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
        // Control: the comparison sees a changed field.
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
