use super::{EdgePayload, PersistedEdge, SemanticStatement};

pub fn payload_from_persisted(pedge: &PersistedEdge) -> EdgePayload {
    let mut payload = EdgePayload::new();
    restore_persisted_payload(&mut payload, pedge);
    payload
}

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
