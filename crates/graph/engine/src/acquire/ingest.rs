use crate::model::{AssertionBasis, AssertionWithdrawal, GraphScope, NodeProperty};
use crate::reifier::statement_id_from_reifier;
use crate::{SCHEMA_KEYWORDS, SCHEMA_NAME};
use oxjsonld::{JsonLdContextCache, JsonLdParser, JsonLdRemoteDocument};
use oxrdf::{NamedOrBlankNode, Quad, Term};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

const RDF_TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
const XSD_STRING: &str = "http://www.w3.org/2001/XMLSchema#string";
const PROV_INVALIDATED_AT_TIME: &str = "http://www.w3.org/ns/prov#invalidatedAtTime";
const PROV_WAS_INVALIDATED_BY: &str = "http://www.w3.org/ns/prov#wasInvalidatedBy";
const PROV_WAS_ASSOCIATED_WITH: &str = "http://www.w3.org/ns/prov#wasAssociatedWith";
const PROV_WAS_GENERATED_BY: &str = "http://www.w3.org/ns/prov#wasGeneratedBy";
const PROV_WAS_DERIVED_FROM: &str = "http://www.w3.org/ns/prov#wasDerivedFrom";
const PROV_ACTIVITY: &str = "http://www.w3.org/ns/prov#Activity";
const MERE_LAST_ASSERTED_AT: &str = "https://mere.computer/ns/lastAssertedAt";
const MERE_METHOD_VERSION: &str = "https://mere.computer/ns/methodVersion";
const MERE_LIFECYCLE_VERSION: &str = "https://mere.computer/ns/assertionLifecycleVersion";
const MERE_ASSERTED_GRAPH_KIND: &str = "https://mere.computer/ns/assertedGraphKind";
const MERE_ASSERTED_GRAPH_NAME: &str = "https://mere.computer/ns/assertedGraphName";
const WITHDRAWAL_ACTIVITY_PREFIX: &str = "urn:mere:withdrawal-activity:v1:";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SubjectIdentity {
    #[default]
    ExactIri,
    Page,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeContribution {
    pub id: String,
    pub types: Vec<String>,
    pub title: Option<String>,
    pub tags: Vec<String>,
    pub properties: Vec<NodeProperty>,
}

impl NodeContribution {
    pub fn new(id: &str) -> Self {
        Self {
            id: id.to_string(),
            types: Vec::new(),
            title: None,
            tags: Vec::new(),
            properties: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EdgeContribution {
    pub subject: String,
    pub predicate: String,
    pub object: String,
    pub graph_scope: GraphScope,
    pub statement_id: Option<String>,
    pub label: Option<String>,
    pub provenance_iri: Option<String>,
    pub first_asserted_ms: Option<u64>,
    pub asserted_at_ms: Option<u64>,
    pub withdrawn: Option<AssertionWithdrawal>,
    pub basis: AssertionBasis,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GraphContribution {
    pub nodes: Vec<NodeContribution>,
    pub edges: Vec<EdgeContribution>,
}

pub mod envelope;
pub use envelope::ImportEnvelope;

#[derive(Debug)]
pub enum IngestError {
    Syntax(Box<crate::dataset::SyntaxError>),
    Parse(String),
}

impl std::fmt::Display for IngestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IngestError::Syntax(error) => write!(f, "RDF parse error: {error}"),
            IngestError::Parse(msg) => write!(f, "RDF parse error: {msg}"),
        }
    }
}

impl std::error::Error for IngestError {}

fn doc_namespace(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

fn skolemize(namespace: &str, blank_id: &str) -> String {
    format!("urn:mere:bnode:{namespace}:{blank_id}")
}

fn normalize_schema_org(iri: &str) -> String {
    match iri.strip_prefix("http://schema.org/") {
        Some(rest) => format!("https://schema.org/{rest}"),
        None => iri.to_string(),
    }
}

const TITLE_PREDICATES: &[&str] = &[
    SCHEMA_NAME,
    "http://purl.org/dc/terms/title",
    "http://purl.org/dc/elements/1.1/title",
    "https://www.w3.org/ns/activitystreams#name",
];

const TAGS_PREDICATES: &[&str] = &[
    SCHEMA_KEYWORDS,
    "http://purl.org/dc/terms/subject",
    "http://purl.org/dc/elements/1.1/subject",
];

fn is_title_predicate(predicate: &str) -> bool {
    TITLE_PREDICATES.contains(&predicate)
}

fn is_tags_predicate(predicate: &str) -> bool {
    TAGS_PREDICATES.contains(&predicate)
}

pub(crate) fn subject_iri(subject: &NamedOrBlankNode, namespace: &str) -> String {
    match subject {
        NamedOrBlankNode::NamedNode(node) => node.as_str().to_string(),
        NamedOrBlankNode::BlankNode(node) => skolemize(namespace, node.as_str()),
    }
}

fn route_resource(
    nodes: &mut BTreeMap<String, NodeContribution>,
    edges: &mut Vec<EdgeContribution>,
    subject: &str,
    predicate: &str,
    object: String,
    graph_scope: GraphScope,
) {
    if predicate == RDF_TYPE && graph_scope == GraphScope::Default {
        nodes
            .get_mut(subject)
            .expect("subject inserted before routing")
            .types
            .push(object);
    } else {
        edges.push(EdgeContribution {
            subject: subject.to_string(),
            predicate: predicate.to_string(),
            object,
            graph_scope,
            statement_id: None,
            label: None,
            provenance_iri: None,
            first_asserted_ms: None,
            asserted_at_ms: None,
            withdrawn: None,
            basis: AssertionBasis::default(),
        });
    }
}

pub(crate) fn scope_from_graph_name(graph_name: &oxrdf::GraphName, namespace: &str) -> GraphScope {
    match graph_name {
        oxrdf::GraphName::DefaultGraph => GraphScope::Default,
        oxrdf::GraphName::NamedNode(node) => match node.as_str() {
            "https://mere.computer/ns/graph#source" => GraphScope::Source,
            "https://mere.computer/ns/graph#user" => GraphScope::User,
            "https://mere.computer/ns/graph#agent" => GraphScope::Agent,
            "https://mere.computer/ns/graph#moot" => GraphScope::Moot,
            iri => GraphScope::Custom(iri.to_string()),
        },
        oxrdf::GraphName::BlankNode(node) => {
            GraphScope::Custom(skolemize(namespace, node.as_str()))
        },
    }
}

pub fn from_jsonld(bytes: &[u8]) -> Result<GraphContribution, IngestError> {
    from_jsonld_envelope(bytes).map(ImportEnvelope::into_contribution)
}

pub fn from_jsonld_envelope(bytes: &[u8]) -> Result<ImportEnvelope, IngestError> {
    collect_contribution(JsonLdParser::new().for_slice(bytes), &doc_namespace(bytes))
}

pub fn from_quads(
    quads: impl IntoIterator<Item = Quad>,
    namespace: &str,
) -> Result<GraphContribution, IngestError> {
    from_quads_envelope(quads, namespace).map(ImportEnvelope::into_contribution)
}

pub fn from_quads_envelope(
    quads: impl IntoIterator<Item = Quad>,
    namespace: &str,
) -> Result<ImportEnvelope, IngestError> {
    collect_contribution(
        quads.into_iter().map(Ok::<Quad, std::convert::Infallible>),
        namespace,
    )
}

pub fn from_jsonld_with_contexts(
    bytes: &[u8],
    contexts: ContextCache,
) -> Result<GraphContribution, IngestError> {
    from_jsonld_with_contexts_and_base_iri(bytes, contexts, None)
}

pub fn from_jsonld_with_contexts_and_base_iri(
    bytes: &[u8],
    contexts: ContextCache,
    base_iri: Option<&str>,
) -> Result<GraphContribution, IngestError> {
    from_jsonld_envelope_with_contexts_and_base_iri(bytes, contexts, base_iri)
        .map(ImportEnvelope::into_contribution)
}

pub fn from_jsonld_envelope_with_contexts(
    bytes: &[u8],
    contexts: ContextCache,
) -> Result<ImportEnvelope, IngestError> {
    from_jsonld_envelope_with_contexts_and_base_iri(bytes, contexts, None)
}

pub fn from_jsonld_envelope_with_contexts_and_base_iri(
    bytes: &[u8],
    contexts: ContextCache,
    base_iri: Option<&str>,
) -> Result<ImportEnvelope, IngestError> {
    let namespace = doc_namespace(bytes);
    let mut parser = contexts.parser();
    if let Some(base_iri) = base_iri {
        parser = parser
            .with_base_iri(base_iri)
            .map_err(|error| IngestError::Parse(format!("invalid JSON-LD base IRI: {error}")))?;
    }
    let quads = parser
        .for_slice(bytes)
        .with_load_document_callback(offline_loader(contexts));
    collect_contribution(quads, &namespace)
}

#[allow(clippy::type_complexity)]
pub(crate) fn offline_loader(
    contexts: ContextCache,
) -> impl Fn(
    &str,
    &oxjsonld::JsonLdLoadDocumentOptions,
) -> Result<JsonLdRemoteDocument, Box<dyn std::error::Error + Send + Sync>>
+ Send
+ Sync
+ std::panic::UnwindSafe
+ std::panic::RefUnwindSafe
+ 'static {
    move |url, _options| {
        contexts
            .get(url)
            .map(|document| JsonLdRemoteDocument::new(document.to_vec(), url))
            .ok_or_else(|| -> Box<dyn std::error::Error + Send + Sync> {
                format!("refused remote @context (not in the bundled cache): {url}").into()
            })
    }
}

pub fn referenced_context_urls(body: &[u8]) -> Vec<String> {
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(body) else {
        return Vec::new();
    };
    let mut urls = Vec::new();
    collect_context_urls(&value, &mut urls);
    urls.sort();
    urls.dedup();
    urls
}

fn collect_context_urls(value: &serde_json::Value, out: &mut Vec<String>) {
    match value {
        serde_json::Value::Object(map) => {
            if let Some(ctx) = map.get("@context") {
                collect_context_strings(ctx, out);
            }
            for (key, child) in map {
                if key != "@context" {
                    collect_context_urls(child, out);
                }
            }
        },
        serde_json::Value::Array(items) => items.iter().for_each(|i| collect_context_urls(i, out)),
        _ => {},
    }
}

fn collect_context_strings(ctx: &serde_json::Value, out: &mut Vec<String>) {
    match ctx {
        serde_json::Value::String(s) if s.starts_with("http://") || s.starts_with("https://") => {
            out.push(s.clone());
        },
        serde_json::Value::Array(items) => {
            items.iter().for_each(|i| collect_context_strings(i, out))
        },
        _ => {},
    }
}
const RDF_REIFIES: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#reifies";
const RDFS_LABEL: &str = "http://www.w3.org/2000/01/rdf-schema#label";
const PROV_WAS_ATTRIBUTED_TO: &str = "http://www.w3.org/ns/prov#wasAttributedTo";
const PROV_GENERATED_AT_TIME: &str = "http://www.w3.org/ns/prov#generatedAtTime";

struct ReifiedStatement {
    statement_id: Option<String>,
    subject: String,
    predicate: String,
    object: ReifiedObject,
    graph_scope: GraphScope,
    label: Option<String>,
    provenance_iri: Option<String>,
    first_asserted_ms: Option<u64>,
    last_asserted_ms: Option<u64>,
    lifecycle_version: bool,
    method_iri: Option<String>,
    method_version: Option<String>,
    evidence: Vec<String>,
    withdrawal_activity: Option<String>,
    withdrawal_actor: Option<String>,
    withdrawal_at_ms: Option<u64>,
    asserted_graph_kind: Option<String>,
    asserted_graph_name: Option<String>,
}

#[derive(PartialEq, Eq)]
enum ReifiedObject {
    Resource(String),
    Literal {
        value: String,
        datatype: String,
        lang: Option<String>,
    },
}

pub(crate) fn parse_xsd_datetime_ms(lexical: &str) -> Option<u64> {
    let parsed =
        time::OffsetDateTime::parse(lexical, &time::format_description::well_known::Rfc3339)
            .ok()?;
    u64::try_from(parsed.unix_timestamp_nanos() / 1_000_000).ok()
}

fn parse_metadata_time(lexical: &str) -> Result<u64, IngestError> {
    parse_xsd_datetime_ms(lexical).ok_or_else(|| {
        IngestError::Parse(format!(
            "invalid nonnegative xsd:dateTime value {lexical:?}"
        ))
    })
}

fn set_once_or_equal<T: PartialEq>(
    slot: &mut Option<T>,
    value: T,
    field: &str,
) -> Result<(), IngestError> {
    if let Some(existing) = slot.as_ref() {
        if existing != &value {
            return Err(IngestError::Parse(format!("conflicting {field} metadata")));
        }
    } else {
        *slot = Some(value);
    }
    Ok(())
}

fn restore_graph_scope(kind: Option<&str>, name: Option<&str>) -> Result<GraphScope, IngestError> {
    match (kind, name) {
        (Some("default"), None) => Ok(GraphScope::Default),
        (Some("source"), None) => Ok(GraphScope::Source),
        (Some("user"), None) => Ok(GraphScope::User),
        (Some("agent"), None) => Ok(GraphScope::Agent),
        (Some("moot"), None) => Ok(GraphScope::Moot),
        (Some("custom"), Some(name)) => Ok(GraphScope::Custom(name.to_string())),
        _ => Err(IngestError::Parse(
            "incomplete or invalid original assertion graph scope marker".into(),
        )),
    }
}

fn is_withdrawal_activity_metadata(quad: &Quad, namespace: &str) -> bool {
    subject_iri(&quad.subject, namespace).starts_with(WITHDRAWAL_ACTIVITY_PREFIX)
        && matches!(quad.predicate.as_str(), RDF_TYPE | PROV_WAS_ASSOCIATED_WITH)
}

fn parse_withdrawal_activity_id(activity: &str) -> Option<String> {
    let encoded = activity.strip_prefix(WITHDRAWAL_ACTIVITY_PREFIX)?;
    if encoded.len() % 2 != 0 {
        return None;
    }
    let mut bytes = Vec::with_capacity(encoded.len() / 2);
    for pair in encoded.as_bytes().chunks_exact(2) {
        let high = char::from(pair[0]).to_digit(16)?;
        let low = char::from(pair[1]).to_digit(16)?;
        bytes.push(((high << 4) | low) as u8);
    }
    String::from_utf8(bytes).ok()
}

#[derive(Clone, Default)]
pub struct ContextCache {
    documents: Arc<HashMap<String, Arc<contexts::Held>>>,
    /// What the parser has made of them
    processed: JsonLdContextCache,
    budget: Option<Arc<AtomicUsize>>,
}

const MERE_CONTEXT_URL: &str = "https://mere.computer/ns/context";

const MERE_MINIMAL_CONTEXT: &[u8] = br#"{"@context":{"name":"https://schema.org/name","keywords":"https://schema.org/keywords","mere":"https://mere.computer/ns/rel#"}}"#;

#[cfg(feature = "bundled-contexts")]
const SCHEMA_ORG_CONTEXT: &[u8] = include_bytes!("../../assets/schema.org.context.jsonld");

#[cfg(feature = "bundled-contexts")]
const SCHEMA_ORG_URLS: &[&str] = &[
    "https://schema.org/",
    "https://schema.org",
    "http://schema.org/",
    "http://schema.org",
];

#[cfg(feature = "bundled-contexts")]
const ACTIVITYSTREAMS_CONTEXT: &[u8] =
    include_bytes!("../../assets/activitystreams.context.jsonld");

#[cfg(feature = "bundled-contexts")]
const ACTIVITYSTREAMS_URLS: &[&str] = &[
    "https://www.w3.org/ns/activitystreams",
    "http://www.w3.org/ns/activitystreams",
];

#[cfg(feature = "bundled-contexts")]
const DUBLIN_CORE_CONTEXT: &[u8] = include_bytes!("../../assets/dublin-core.context.jsonld");

#[cfg(feature = "bundled-contexts")]
const DUBLIN_CORE_URLS: &[&str] = &[
    "http://purl.org/dc/terms/",
    "http://purl.org/dc/elements/1.1/",
];

#[path = "ingest/contribution.rs"]
mod contribution;

use contribution::collect_contribution;

#[path = "ingest/contexts.rs"]
mod contexts;

pub use contexts::is_bundled_context;
