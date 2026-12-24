pub mod assertion_handles;
pub mod author;
pub mod change_log;
pub mod clock;
pub mod coverage;
pub mod edge_data;
pub mod edge_decode;
pub mod edge_encode;
pub mod edge_payload;
pub mod frozen;
pub mod frozen_rules;
pub mod journal_delta;
pub mod legacy;
pub mod old_form;
pub mod persistence_edge;
#[cfg(test)]
pub(crate) mod placement_table;
pub mod predicate_declarations;
pub mod predicate_registry;
pub mod relation;
pub mod resource;
pub mod resource_content;
pub mod resource_graph;
pub mod resource_rules;
pub mod shared;
pub use shared::Shared;
mod resource_handles;
pub mod resource_record;
pub mod resource_store;
pub mod types;
pub mod uuid_archive;
pub use uuid_archive::UuidAsBytes;

pub use author::{Author, AuthorKind, USER_AUTHOR};
pub use change_log::ChangeLog;
pub use coverage::{CoverageLayer, CoverageLimit, CoverageNote};
pub use edge_data::{
    AssertionData, RelationAssertion, RelationAssertionSpec, SemanticData, SemanticStatement,
    SemanticStatementSpec, StatementAssert,
};
pub use edge_payload::{EdgePayload, SemanticDataView};
pub use frozen::{
    FROZEN_LINK, FROZEN_SELECTION, FrozenLink, FrozenLinkEndpoint, FrozenLinkSource,
    FrozenSelection, FrozenSourceBinding, FrozenSourceRevision,
};
pub use journal_delta::{Attributed, JournalDelta, ResourceDelta};
pub use persistence_edge::{
    PersistedEdge, PersistedSemanticEdgeData, PersistedSemanticStatement, PersistedSubKinds,
};
pub use predicate_registry::{GraphStratum, built_in_predicate_stratum, default_predicate_stratum};
pub use relation::{RelationSelector, Vocabulary};
pub use resource::{ResourceNode, TAGGED_WITH_IRI};
pub use resource_content::{
    ClassificationOrigin, ClassificationVariant, RESOURCE_CLASSIFICATIONS, RESOURCE_PROPERTIES,
    TAG_CONCEPT, TagConcept, tag_concept_iri,
};
pub use resource_graph::ResourceGraph;
pub use resource_record::{PersistedResourceFacet, PersistedResourceRecord};
pub use resource_store::ResourceStore;
pub use types::{
    AssertionBasis, AssertionMethod, AssertionWithdrawal, ClassificationProvenance,
    ClassificationScheme, ClassificationStatus, GraphScope, NodeClassification, NodeProperty,
    mint_local_statement_id, seed_statement_minter,
};
