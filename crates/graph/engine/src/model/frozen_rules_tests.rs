// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

/// A frozen payload's statements as stored, and as today's types re-encode them.
fn keys_hold(stored: serde_json::Value) -> Result<(), String> {
    let edges: Vec<PersistedEdge> =
        serde_json::from_value(stored["statements"].clone()).map_err(|e| e.to_string())?;
    let mut known = serde_json::json!({ "statements": edges });
    known_edge_keys(&mut known);
    validate_retained_keys(&stored, &known)
}

#[test]
fn a_frozen_payload_written_before_l7_is_refused_by_name() {
    let core = crate::profile::core::iri(crate::profile::core::ids::REL_CITES);
    let uuid = crate::model::relation::stored::predicate_uuid(core);
    let edge = |record: serde_json::Value| {
        serde_json::json!({ "statements": [{
            "from_node_id": "a", "to_node_id": "b", "assertions": [record],
        }]})
    };
    // Before D28: a core predicate by IRI alone, with its old sub-kind name.
    let before = edge(serde_json::json!({
        "statement_id": "s", "predicate": core, "recognized_sub_kind": "Cites",
        "provenance_iri": "urn:a",
    }));
    let refused = keys_hold(before).unwrap_err();
    assert_eq!(
        crate::model::old_form::form_in(&refused),
        Some(crate::model::old_form::PREDICATE_TEXT)
    );
    // Control: the current form holds, and a key no engine wrote is refused.
    let current = edge(serde_json::json!({
        "statement_id": "s", "predicate_uuid": uuid, "provenance_iri": "urn:a",
    }));
    assert_eq!(keys_hold(current), Ok(()));
    let foreign = edge(serde_json::json!({
        "statement_id": "s", "predicate_uuid": uuid, "provenance_iri": "urn:a", "invented": 1,
    }));
    assert!(keys_hold(foreign).is_err());
}
