use rkyv::{Archive, Deserialize, Serialize};

use crate::model::types::{AssertionBasis, AssertionWithdrawal, GraphScope};

#[derive(Archive, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[rkyv(derive(Debug, PartialEq))]
pub struct PersistedSemanticStatement {
    pub statement_id: String,
    pub predicate: String,
    pub label: Option<String>,
    pub graph_scope: GraphScope,
    pub provenance_iri: Option<String>,
    pub asserted_at_ms: Option<u64>,
    pub first_asserted_ms: Option<u64>,
    pub withdrawn: Option<AssertionWithdrawal>,
    pub basis: AssertionBasis,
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
        let value = if deserializer.is_human_readable() {
            Option::<AssertionBasis>::deserialize(deserializer)?
        } else {
            Some(AssertionBasis::deserialize(deserializer)?)
        };
        Ok(Self(Some(value)))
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

impl<'de> serde::Deserialize<'de> for PersistedSemanticStatement {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(serde::Deserialize)]
        struct Fields {
            statement_id: String,
            #[serde(default)]
            predicate_uuid: Option<uuid::Uuid>,
            #[serde(default)]
            predicate: Option<String>,
            #[serde(default)]
            label: Option<String>,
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
            #[serde(default)]
            basis: PresentBasis,
        }

        let fields = <Fields as serde::Deserialize>::deserialize(deserializer)?;
        let predicate =
            crate::model::relation::stored::read_predicate(fields.predicate_uuid, fields.predicate)
                .map_err(serde::de::Error::custom)?;
        if fields.provenance_iri.is_none() {
            return Err(crate::model::old_form::refuse(
                crate::model::old_form::NO_ASSERTER,
            ));
        }
        let basis = fields.basis.0.flatten().unwrap_or_else(|| AssertionBasis {
            note: fields.label.clone(),
            ..Default::default()
        });
        let label = basis.note.clone();
        Ok(Self {
            statement_id: fields.statement_id,
            predicate,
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
    Archive,
    Serialize,
    Deserialize,
    Clone,
    Debug,
    Default,
    PartialEq,
    serde::Serialize,
    serde::Deserialize,
)]
#[rkyv(derive(Debug, PartialEq))]
pub struct PersistedSemanticEdgeData {
    #[serde(default)]
    pub sub_kinds: Vec<String>,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub agent_decay_progress: Option<f32>,
    #[serde(default)]
    pub predicate: Option<String>,
    #[serde(default)]
    pub statements: Vec<PersistedSemanticStatement>,
}

#[derive(
    Archive,
    Serialize,
    Deserialize,
    Clone,
    Debug,
    Default,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
)]
#[rkyv(derive(Debug, PartialEq))]
pub struct PersistedSubKinds {
    #[serde(default)]
    pub sub_kinds: Vec<String>,
}

#[derive(Archive, Serialize, Deserialize, Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(try_from = "EdgeFields")]
pub struct PersistedEdge {
    pub from_node_id: String,
    pub to_node_id: String,
    pub semantic: Option<PersistedSemanticEdgeData>,
    pub containment: Option<PersistedSubKinds>,
    pub imported: Option<PersistedSubKinds>,
    pub provenance: Option<PersistedSubKinds>,
    pub assertions: Option<Vec<PersistedSemanticStatement>>,
}

#[derive(serde::Deserialize)]
struct EdgeFields {
    from_node_id: String,
    to_node_id: String,
    #[serde(default)]
    semantic: Option<PersistedSemanticEdgeData>,
    #[serde(default)]
    containment: Option<PersistedSubKinds>,
    #[serde(default)]
    imported: Option<PersistedSubKinds>,
    #[serde(default)]
    provenance: Option<PersistedSubKinds>,
    #[serde(default)]
    assertions: Option<Vec<PersistedSemanticStatement>>,
}

impl TryFrom<EdgeFields> for PersistedEdge {
    type Error = String;

    fn try_from(fields: EdgeFields) -> Result<Self, String> {
        let edge = Self {
            from_node_id: fields.from_node_id,
            to_node_id: fields.to_node_id,
            semantic: fields.semantic,
            containment: fields.containment,
            imported: fields.imported,
            provenance: fields.provenance,
            assertions: fields.assertions,
        };
        if edge.has_legacy_assertion_data() {
            return Err(crate::model::old_form::message(
                crate::model::old_form::FAMILY_NAMES,
            ));
        }
        Ok(edge)
    }
}

impl PersistedEdge {
    pub fn of(
        from_node_id: String,
        to_node_id: String,
        assertions: Vec<PersistedSemanticStatement>,
    ) -> Self {
        Self {
            from_node_id,
            to_node_id,
            semantic: None,
            containment: None,
            imported: None,
            provenance: None,
            assertions: Some(assertions),
        }
    }
    pub fn retained_assertions(&self) -> &[PersistedSemanticStatement] {
        self.assertions.as_deref().unwrap_or(&[])
    }
    pub fn retained_assertions_mut(&mut self) -> &mut [PersistedSemanticStatement] {
        self.assertions.as_deref_mut().unwrap_or(&mut [])
    }
    pub fn has_legacy_assertion_data(&self) -> bool {
        self.semantic.as_ref().is_some_and(|data| {
            !data.statements.is_empty()
                || !data.sub_kinds.is_empty()
                || data.predicate.is_some()
                || data.label.is_some()
        }) || [&self.containment, &self.imported, &self.provenance]
            .into_iter()
            .any(|data| data.as_ref().is_some_and(|d| !d.sub_kinds.is_empty()))
    }
}

#[cfg(test)]
#[path = "persistence_edge/statement_serialization_tests.rs"]
mod statement_serialization_tests;

#[path = "persistence_edge/serialization.rs"]
mod serialization;
