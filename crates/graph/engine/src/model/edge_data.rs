use rkyv::{Archive, Deserialize, Serialize};

use crate::model::types::{
    AssertionBasis, AssertionWithdrawal, GraphScope, mint_local_statement_id,
};

use super::relation::Vocabulary;

#[derive(Debug, Clone, PartialEq, Eq, Archive, Serialize, Deserialize, serde::Serialize)]
pub struct SemanticStatement {
    pub statement_id: String,
    pub predicate: String,
    pub label: Option<String>,
    pub basis: AssertionBasis,
    pub graph_scope: GraphScope,
    pub provenance_iri: Option<String>,
    pub first_asserted_ms: Option<u64>,
    pub asserted_at_ms: Option<u64>,
    pub withdrawn: Option<AssertionWithdrawal>,
}

pub type RelationAssertion = SemanticStatement;
pub type RelationAssertionSpec = SemanticStatementSpec;
pub type AssertionData = SemanticData;

impl SemanticStatement {
    pub fn is_semantic_in(&self, vocabulary: Vocabulary) -> bool {
        vocabulary.is_semantic(&self.predicate)
    }

    pub fn is_semantic(&self) -> bool {
        self.is_semantic_in(Vocabulary::core())
    }

    pub fn is_held(&self) -> bool {
        self.withdrawn.is_none()
    }

    pub fn same_claim_as(&self, other: &Self) -> bool {
        self.predicate == other.predicate
            && self.graph_scope == other.graph_scope
            && self.provenance_iri == other.provenance_iri
            && self.basis.same_reason_as(&other.basis)
    }

    pub fn normalize_basis_compat(&mut self) {
        if self.basis.note.is_none() {
            self.basis.note = self.label.clone();
        }
        self.label = self.basis.note.clone();
    }

    pub fn new(
        predicate: String,
        label: Option<String>,
        graph_scope: GraphScope,
        provenance_iri: Option<String>,
        asserted_at_ms: Option<u64>,
    ) -> Self {
        Self {
            statement_id: mint_local_statement_id(),
            predicate,
            label: label.clone(),
            basis: AssertionBasis {
                note: label.clone(),
                ..Default::default()
            },
            graph_scope,
            provenance_iri,
            first_asserted_ms: asserted_at_ms,
            asserted_at_ms,
            withdrawn: None,
        }
    }
}

struct PresentOptionU64(Option<Option<u64>>);
struct PresentBasis(Option<Option<AssertionBasis>>);

impl Default for PresentOptionU64 {
    fn default() -> Self {
        Self(None)
    }
}

impl Default for PresentBasis {
    fn default() -> Self {
        Self(None)
    }
}

impl<'de> serde::Deserialize<'de> for PresentBasis {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        Ok(Self(Some(Option::<AssertionBasis>::deserialize(
            deserializer,
        )?)))
    }
}

impl<'de> serde::Deserialize<'de> for PresentOptionU64 {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = <Option<u64> as serde::Deserialize>::deserialize(deserializer)?;
        Ok(Self(Some(value)))
    }
}

impl<'de> serde::Deserialize<'de> for SemanticStatement {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(serde::Deserialize)]
        struct Fields {
            statement_id: String,
            predicate: String,
            #[serde(default)]
            label: Option<String>,
            #[serde(default)]
            basis: PresentBasis,
            #[serde(default)]
            graph_scope: GraphScope,
            #[serde(default)]
            provenance_iri: Option<String>,
            #[serde(default)]
            asserted_at_ms: Option<u64>,
            #[serde(default)]
            first_asserted_ms: PresentOptionU64,
            #[serde(default)]
            withdrawn: Option<AssertionWithdrawal>,
        }

        let fields = <Fields as serde::Deserialize>::deserialize(deserializer)?;
        let basis = fields.basis.0.flatten().unwrap_or_else(|| AssertionBasis {
            note: fields.label.clone(),
            ..Default::default()
        });
        let label = basis.note.clone();
        Ok(Self {
            statement_id: fields.statement_id,
            predicate: fields.predicate,
            label,
            basis,
            graph_scope: fields.graph_scope,
            provenance_iri: fields.provenance_iri,
            first_asserted_ms: fields.first_asserted_ms.0.unwrap_or(fields.asserted_at_ms),
            asserted_at_ms: fields.asserted_at_ms,
            withdrawn: fields.withdrawn,
        })
    }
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
    Default,
)]
pub struct SemanticData {
    pub label: Option<String>,
    pub predicate: Option<String>,
    pub statements: Vec<SemanticStatement>,
    #[serde(skip)]
    #[rkyv(with = rkyv::with::Skip)]
    pub vocabulary: Vocabulary,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct SemanticStatementSpec {
    pub predicate: String,
    pub label: Option<String>,
    pub basis: AssertionBasis,
    pub graph_scope: GraphScope,
    pub provenance_iri: Option<String>,
    pub asserted_at_ms: Option<u64>,
}

impl SemanticStatementSpec {
    pub fn normalized(mut self) -> Self {
        if self.basis.note.is_none() {
            self.basis.note = self.label.clone();
        }
        self.label = self.basis.note.clone();
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatementAssert {
    pub statement_id: String,
    pub changed: bool,
}

#[cfg(test)]
#[path = "edge_data/canonical_family_controls.rs"]
mod canonical_family_controls;

#[path = "edge_data/semantic.rs"]
mod semantic;
