use std::sync::atomic::{AtomicU64, Ordering};

use rkyv::{Archive, Deserialize, Serialize};
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Default,
    Archive,
    Serialize,
    Deserialize,
    serde::Serialize,
    serde::Deserialize,
)]
#[rkyv(derive(Debug, PartialEq, Eq))]
pub enum GraphScope {
    #[default]
    Default,
    Source,
    User,
    Agent,
    Moot,
    Custom(String),
}

#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    Archive,
    Serialize,
    Deserialize,
    serde::Serialize,
    serde::Deserialize,
)]
#[rkyv(derive(Debug, PartialEq, Eq))]
pub struct AssertionWithdrawal {
    pub at_ms: Option<u64>,
    pub by: Option<String>,
}

#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    Default,
    Archive,
    Serialize,
    Deserialize,
    serde::Serialize,
    serde::Deserialize,
)]
#[rkyv(derive(Debug, PartialEq, Eq))]
pub struct AssertionBasis {
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub method: Option<AssertionMethod>,
    #[serde(default)]
    pub evidence: Vec<String>,
}

#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    Archive,
    Serialize,
    Deserialize,
    serde::Serialize,
    serde::Deserialize,
)]
#[rkyv(derive(Debug, PartialEq, Eq))]
pub struct AssertionMethod {
    pub iri: String,
    #[serde(default)]
    pub version: Option<String>,
}

static NEXT_LOCAL_STATEMENT_NONCE: AtomicU64 = AtomicU64::new(1);
static STATEMENT_MINTER_SALT: std::sync::OnceLock<u64> = std::sync::OnceLock::new();

#[cfg(test)]
#[path = "types/minting_tests.rs"]
mod minting_tests;

#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Default,
    Archive,
    Serialize,
    Deserialize,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum ClassificationScheme {
    #[default]
    Udc,
    ContentKind,
    Custom(String),
}

#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Default,
    Archive,
    Serialize,
    Deserialize,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum ClassificationProvenance {
    #[default]
    UserAuthored,
    Imported,
    InheritedFromSource,
    RegistryDerived,
    AgentSuggested,
    CommunitySynced,
}

#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Default,
    Archive,
    Serialize,
    Deserialize,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum ClassificationStatus {
    Accepted,
    #[default]
    Suggested,
    Rejected,
    Verified,
    Imported,
}

#[derive(
    Debug, Clone, PartialEq, Archive, Serialize, Deserialize, serde::Serialize, serde::Deserialize,
)]
pub struct NodeClassification {
    pub scheme: ClassificationScheme,
    pub value: String,
    pub label: Option<String>,
    pub confidence: f32,
    pub provenance: ClassificationProvenance,
    pub status: ClassificationStatus,
    pub primary: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Archive, Serialize, Deserialize, serde::Deserialize)]
pub struct NodeProperty {
    #[serde(default = "mint_local_statement_id")]
    pub statement_id: String,
    pub predicate: String,
    pub value: String,
    #[serde(default)]
    pub datatype: Option<String>,
    #[serde(default)]
    pub lang: Option<String>,
    #[serde(default)]
    pub graph_scope: GraphScope,
    #[serde(default)]
    pub provenance_iri: Option<String>,
    #[serde(default)]
    pub asserted_at_ms: Option<u64>,
}

#[cfg(test)]
#[path = "types/property_serialization_tests.rs"]
mod property_serialization_tests;

#[path = "types/property.rs"]
mod property;

#[path = "types/operations.rs"]
mod operations;

#[path = "types/statement_identity.rs"]
mod statement_identity;

pub use statement_identity::seed_statement_minter;

pub use statement_identity::mint_local_statement_id;
