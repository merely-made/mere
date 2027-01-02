#![doc(html_root_url = "https://docs.rs/mere/0.1.0")]

use model::{GraphScope, NodeProperty, SemanticStatement};
use oxrdf::{GraphName, Literal, NamedNode, Quad, Term, Triple};
use serde_json::{Map, Value};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

pub mod checkpoint;
// The writers need a part of it, the rules all of it.
#[cfg_attr(not(feature = "query"), allow(dead_code))]
mod cores;
pub mod reifier;
mod resource_metadata;

use reifier::statement_reifier_id;

pub mod model;

pub mod projection;

pub mod session;

pub use model::ResourceGraph;
pub use projection::{ProjectionKey, ProjectionSource, RdfSource, SourceQuads};

pub mod acquire;

pub mod dataset;

#[cfg(feature = "query")]
pub mod entailment;

pub mod formats;

#[cfg(feature = "identity")]
pub mod identity;

pub mod owl;
pub mod profile;

#[cfg(feature = "query")]
pub mod query;

#[cfg(feature = "query")]
pub mod rules;

pub mod values;

pub use acquire::ingest::{
    ContextCache, EdgeContribution, GraphContribution, ImportEnvelope, IngestError,
    NodeContribution, SubjectIdentity, from_jsonld, from_jsonld_envelope,
    from_jsonld_envelope_with_contexts, from_jsonld_envelope_with_contexts_and_base_iri,
    from_jsonld_with_contexts, from_jsonld_with_contexts_and_base_iri, from_quads,
    from_quads_envelope, is_bundled_context, referenced_context_urls,
};
pub use formats::canon::{
    CanonError, CanonHash, CanonOptions, Canonical, CanonicalLines, CanonicalRows,
    DEFAULT_MAX_HNDQ_CALLS, DEFAULT_MAX_PERMUTATIONS, SortedNQuadsError, canonical_lines,
    canonical_nquads, canonical_ntriples, canonical_rows, canonicalize, canonicalize_quads,
    sorted_lines, sorted_nquads,
};
pub use formats::parse::{
    JsonLdOptions, ProcessingMode, TextDirection, load, parse_jsonld, parse_nquads, parse_ntriples,
    parse_rdfxml, parse_trig, parse_turtle,
};
pub use formats::serialize::{
    from_nquads, from_nquads_envelope, from_trig, from_trig_envelope, to_nquads,
    to_nquads_with_history, to_trig, to_trig_with_history,
};
pub use profile::vocab::{Alignment, alignment, vocabulary_alignment_quads};

pub const SCHEMA_NAME: &str = "https://schema.org/name";
pub const SCHEMA_KEYWORDS: &str = "https://schema.org/keywords";
pub const RDF_TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
pub const RDF_REIFIES: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#reifies";
pub const RDFS_LABEL: &str = "http://www.w3.org/2000/01/rdf-schema#label";
pub const PROV_WAS_ATTRIBUTED_TO: &str = "http://www.w3.org/ns/prov#wasAttributedTo";
pub const PROV_GENERATED_AT_TIME: &str = "http://www.w3.org/ns/prov#generatedAtTime";
pub const PROV_INVALIDATED_AT_TIME: &str = "http://www.w3.org/ns/prov#invalidatedAtTime";
pub const PROV_WAS_INVALIDATED_BY: &str = "http://www.w3.org/ns/prov#wasInvalidatedBy";
pub const PROV_WAS_ASSOCIATED_WITH: &str = "http://www.w3.org/ns/prov#wasAssociatedWith";
pub const PROV_WAS_GENERATED_BY: &str = "http://www.w3.org/ns/prov#wasGeneratedBy";
pub const PROV_WAS_DERIVED_FROM: &str = "http://www.w3.org/ns/prov#wasDerivedFrom";
pub const PROV_ACTIVITY: &str = "http://www.w3.org/ns/prov#Activity";
pub const MERE_LAST_ASSERTED_AT: &str = "https://mere.computer/ns/lastAssertedAt";
pub const MERE_METHOD_VERSION: &str = "https://mere.computer/ns/methodVersion";
pub const MERE_LIFECYCLE_VERSION: &str = "https://mere.computer/ns/assertionLifecycleVersion";
pub const MERE_ASSERTED_GRAPH_KIND: &str = "https://mere.computer/ns/assertedGraphKind";
pub const MERE_ASSERTED_GRAPH_NAME: &str = "https://mere.computer/ns/assertedGraphName";
pub const ASSERTION_HISTORY_GRAPH_IRI: &str = "https://mere.computer/ns/graph#history";
pub const WITHDRAWAL_ACTIVITY_PREFIX: &str = "urn:mere:withdrawal-activity:v1:";
pub const XSD_STRING: &str = "http://www.w3.org/2001/XMLSchema#string";
pub const XSD_DATETIME: &str = "http://www.w3.org/2001/XMLSchema#dateTime";
pub const GRAPH_SCOPE_SOURCE: &str = "https://mere.computer/ns/graph#source";
pub const GRAPH_SCOPE_USER: &str = "https://mere.computer/ns/graph#user";
pub const GRAPH_SCOPE_AGENT: &str = "https://mere.computer/ns/graph#agent";
pub const GRAPH_SCOPE_MOOT: &str = "https://mere.computer/ns/graph#moot";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AssertionProjection {
    #[default]
    Held,
    History,
}

pub fn to_jsonld<S: RdfSource + ?Sized>(graph: &S) -> Value {
    formats::jsonld::export(graph, false)
}

pub fn to_jsonld_with_history<S: RdfSource + ?Sized>(graph: &S) -> Value {
    formats::jsonld::export_with_projection(graph, false, AssertionProjection::History)
}

pub fn to_jsonld_string<S: RdfSource + ?Sized>(graph: &S) -> String {
    serde_json::to_string_pretty(&to_jsonld(graph))
        .expect("a JSON-LD document of strings is always serializable")
}

pub fn graph_name_for_scope(scope: &GraphScope) -> Option<GraphName> {
    match scope {
        GraphScope::Default => Some(GraphName::DefaultGraph),
        GraphScope::Source => NamedNode::new(GRAPH_SCOPE_SOURCE).ok().map(GraphName::from),
        GraphScope::User => NamedNode::new(GRAPH_SCOPE_USER).ok().map(GraphName::from),
        GraphScope::Agent => NamedNode::new(GRAPH_SCOPE_AGENT).ok().map(GraphName::from),
        GraphScope::Moot => NamedNode::new(GRAPH_SCOPE_MOOT).ok().map(GraphName::from),
        GraphScope::Custom(iri) => NamedNode::new(iri.as_str().to_owned())
            .ok()
            .map(GraphName::from),
    }
}

pub fn push_quad(
    quads: &mut Vec<Quad>,
    subject: &NamedNode,
    predicate: &str,
    object: Term,
    graph_scope: &GraphScope,
) {
    if let (Ok(predicate), Some(graph_name)) = (
        NamedNode::new(predicate.to_owned()),
        graph_name_for_scope(graph_scope),
    ) {
        quads.push(Quad::new(subject.clone(), predicate, object, graph_name));
    }
}

fn literal_json_value(literal: &Literal) -> Value {
    let mut value = Map::new();
    value.insert(
        "@value".to_string(),
        Value::String(literal.value().to_string()),
    );
    if let Some(language) = literal.language() {
        value.insert("@language".to_string(), Value::String(language.to_string()));
    } else {
        let datatype = literal.datatype().as_str();
        if datatype != XSD_STRING {
            value.insert("@type".to_string(), Value::String(datatype.to_string()));
        }
    }
    Value::Object(value)
}

fn compact_literal_json_value(literal: &Literal) -> Value {
    if literal.language().is_none() && literal.datatype().as_str() == XSD_STRING {
        Value::String(literal.value().to_string())
    } else {
        literal_json_value(literal)
    }
}

pub fn dataset_quads<S: RdfSource + ?Sized>(graph: &S) -> Vec<Quad> {
    let mut seen = std::collections::HashSet::new();
    graph
        .held_quads()
        .filter(|quad| seen.insert(quad.clone()))
        .collect()
}

pub fn dataset_quads_with_history<S: RdfSource + ?Sized>(graph: &S) -> Vec<Quad> {
    let mut quads = dataset_quads(graph);
    quads.extend(graph.withdrawn_reifier_quads());
    let mut seen = std::collections::HashSet::new();
    quads.retain(|quad| seen.insert(quad.clone()));
    quads
}

pub fn to_jsonld_compact<S: RdfSource + ?Sized>(graph: &S) -> Value {
    formats::jsonld::export(graph, true)
}

#[path = "statement_metadata.rs"]
pub mod statement_metadata;

pub use statement_metadata::{
    asserted_at_literal, property_literal, push_semantic_statement_metadata_quads,
    push_statement_metadata_quads, withdrawal_activity_id,
};
