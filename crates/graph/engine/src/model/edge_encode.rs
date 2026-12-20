use super::{EdgePayload, PersistedEdge, PersistedSemanticStatement, SemanticStatement};
use uuid::Uuid;

pub fn persisted_edge_for_ids(from: Uuid, to: Uuid, payload: &EdgePayload) -> PersistedEdge {
    persisted_edge_with_ids(from.to_string(), to.to_string(), payload)
}

pub fn persisted_assertion(statement: &SemanticStatement) -> PersistedSemanticStatement {
    PersistedSemanticStatement {
        statement_id: statement.statement_id.clone(),
        predicate: statement.predicate.clone(),
        label: statement.label.clone(),
        basis: statement.basis.clone(),
        graph_scope: statement.graph_scope.clone(),
        provenance_iri: statement.provenance_iri.clone(),
        asserted_at_ms: statement.asserted_at_ms,
        first_asserted_ms: statement.first_asserted_ms,
        withdrawn: statement.withdrawn.clone(),
    }
}

pub fn persisted_edge_with_ids(
    from_node_id: String,
    to_node_id: String,
    payload: &EdgePayload,
) -> PersistedEdge {
    let vocabulary = payload.vocabulary();
    let assertions = payload
        .assertions()
        .iter()
        .filter(|statement| !vocabulary.is_session_only(&statement.predicate))
        .map(persisted_assertion)
        .collect();
    PersistedEdge::of(from_node_id, to_node_id, assertions)
}
