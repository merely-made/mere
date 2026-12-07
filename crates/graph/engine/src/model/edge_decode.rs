// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! An edge's runtime payload from its persisted form, the inverse of
//! [`edge_encode`](super::edge_encode). Moved from the kernel's snapshot
//! reader so the resource store (engine split D243) checks records itself.
//! An edge holding the sidecars engines wrote before assertion records does
//! not decode (graphshell long-runs D82), so only records are restored here.

use super::{EdgePayload, PersistedEdge, SemanticStatement};

/// Decode a standalone pair without changing carried assertion metadata.
pub fn payload_from_persisted(pedge: &PersistedEdge) -> EdgePayload {
    let mut payload = EdgePayload::new();
    restore_persisted_payload(&mut payload, pedge);
    payload
}

/// Merge a persisted edge's records; report structural insertions for
/// surface revisions.
pub fn restore_persisted_payload(payload: &mut EdgePayload, pedge: &PersistedEdge) -> usize {
    let mut structural_changes = 0;
    let mut ids: std::collections::BTreeSet<_> = payload
        .assertions()
        .iter()
        .map(|s| s.statement_id.clone())
        .collect();
    for record in pedge.retained_assertions() {
        if ids.insert(record.statement_id.clone()) {
            let mut record = runtime_assertion(record);
            record.normalize_basis_compat();
            payload.assertions.statements.push(record);
            structural_changes += 1;
        }
    }
    payload.assertions.rebuild_compat();
    structural_changes
}

pub fn runtime_assertion(statement: &super::PersistedSemanticStatement) -> SemanticStatement {
    SemanticStatement {
        statement_id: statement.statement_id.clone(),
        predicate: statement.predicate.clone(),
        label: statement.label.clone(),
        basis: statement.basis.clone(),
        graph_scope: statement.graph_scope.clone(),
        provenance_iri: statement.provenance_iri.clone(),
        first_asserted_ms: statement.first_asserted_ms,
        asserted_at_ms: statement.asserted_at_ms,
        withdrawn: statement.withdrawn.clone(),
    }
}
