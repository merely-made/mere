// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! A view's state as the session stores it: a schema id and a value that
//! pandect keeps beside the journal without reading (engine split D44). The
//! host defines and edits the value (Graphshell's `incipit::view::ViewIntent`
//! is one, under `mere.view-intent/v2`).
//!
//! Stored as `{"schema": …, "value": …}`. An entry written before the split,
//! a bare view object with no schema, is an old form: refused by name and
//! left as it is (graphshell long-runs D88, B-M2).

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};

/// The form a view entry stored before view states carried a schema is in.
pub const UNTAGGED_VIEW_STATE: &str = "a view state with no schema";

/// One view's state: the schema its value follows, and the value.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct ViewState {
    pub schema: String,
    pub value: serde_json::Value,
}

impl ViewState {
    pub fn new(schema: impl Into<String>, value: serde_json::Value) -> Self {
        Self {
            schema: schema.into(),
            value,
        }
    }

    /// Encode `value` under `schema`.
    pub fn encode<T: Serialize>(
        schema: impl Into<String>,
        value: &T,
    ) -> Result<Self, serde_json::Error> {
        Ok(Self::new(schema, serde_json::to_value(value)?))
    }

    /// The value as `T` when it follows `schema`; `None` for another schema
    /// or a value that does not decode.
    pub fn decode<T: DeserializeOwned>(&self, schema: &str) -> Option<T> {
        (self.schema == schema)
            .then(|| serde_json::from_value(self.value.clone()).ok())
            .flatten()
    }
}

impl<'de> Deserialize<'de> for ViewState {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        if let serde_json::Value::Object(object) = &value
            && object.len() == 2
            && let (Some(serde_json::Value::String(schema)), Some(inner)) =
                (object.get("schema"), object.get("value"))
        {
            return Ok(Self::new(schema.clone(), inner.clone()));
        }
        Err(mere::model::old_form::refuse(UNTAGGED_VIEW_STATE))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_tagged_state_round_trips() {
        let state = ViewState::new("test.view/v1", json!({"focus": "n1"}));
        let stored = serde_json::to_string(&state).unwrap();
        assert_eq!(
            stored,
            r#"{"schema":"test.view/v1","value":{"focus":"n1"}}"#
        );
        assert_eq!(serde_json::from_str::<ViewState>(&stored).unwrap(), state);
    }

    #[test]
    fn a_pre_split_entry_is_refused_by_name() {
        let legacy = r#"{"hidden_relations":[],"focus":"n1","mirror_tiles":false}"#;
        let error = serde_json::from_str::<ViewState>(legacy)
            .unwrap_err()
            .to_string();
        assert_eq!(
            mere::model::old_form::form_in(&error),
            Some(UNTAGGED_VIEW_STATE),
            "{error}"
        );
        // A tagged state with a key besides the two is not a view state either.
        let extra = r#"{"schema":"a/v1","value":{},"focus":"n1"}"#;
        assert!(serde_json::from_str::<ViewState>(extra).is_err());
    }

    #[test]
    fn decode_checks_the_schema() {
        let state = ViewState::encode("a/v1", &json!({"x": 1})).unwrap();
        assert_eq!(
            state.decode::<serde_json::Value>("a/v1"),
            Some(json!({"x": 1}))
        );
        assert_eq!(state.decode::<serde_json::Value>("b/v1"), None);
    }
}
