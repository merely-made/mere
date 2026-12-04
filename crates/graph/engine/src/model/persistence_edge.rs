// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! An edge as a snapshot and a journal store it: the pair and its assertion
//! records, each naming its predicate by UUIDv5, and by IRI when the core
//! pack lacks it (declared-lens D17, D28). The sidecars older engines wrote,
//! by family and sub-kind name, keep their slots in the positional shape but
//! are never written, and an edge holding one is refused by name, as is a
//! record with no asserter or with its predicate's IRI text alone
//! (graphshell long-runs D82, D85). A surface's own edge record wraps this one
//! with what only the surface holds (D22).

use rkyv::{Archive, Deserialize, Serialize};

use crate::model::types::{AssertionBasis, AssertionWithdrawal, GraphScope};

#[derive(Archive, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[rkyv(derive(Debug, PartialEq))]
pub struct PersistedSemanticStatement {
    pub statement_id: String,
    /// The predicate IRI. Stored as its UUIDv5, and as text too only when the
    /// core pack lacks the term (D28).
    pub predicate: String,
    pub label: Option<String>,
    pub graph_scope: GraphScope,
    pub provenance_iri: Option<String>,
    pub asserted_at_ms: Option<u64>,
    /// Appended after the legacy persisted fields. `asserted_at_ms` remains
    /// the last-confirmation time for stored compatibility.
    pub first_asserted_ms: Option<u64>,
    pub withdrawn: Option<AssertionWithdrawal>,
    /// Appended to preserve the existing positional field sequence.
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
    /// A record names its predicate by UUID, with the IRI when the core pack
    /// lacks the term (D28), and its asserter. One written before L7 names the
    /// IRI alone, and an older one no asserter: both are refused by name
    /// (graphshell long-runs D82, D85).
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

/// The semantic sidecar engines wrote before assertion records: sub-kind
/// names, a label, an open predicate and an older statement bucket. Its slot
/// stays in the positional shape; one holding data is refused.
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

/// A family's sidecar engines wrote before assertion records: sub-kind names.
/// Its slot stays in the positional shape; one holding names is refused.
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

/// Persisted edge. Its JSON names the pair and the records only; a
/// positional format keeps every field in place (`serialization.rs`).
#[derive(Archive, Serialize, Deserialize, Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(try_from = "EdgeFields")]
pub struct PersistedEdge {
    pub from_node_id: String,
    pub to_node_id: String,
    /// Legacy sidecars, by family: never written, refused when they hold data.
    pub semantic: Option<PersistedSemanticEdgeData>,
    pub containment: Option<PersistedSubKinds>,
    pub imported: Option<PersistedSubKinds>,
    pub provenance: Option<PersistedSubKinds>,
    /// Canonical all-family records. Some(empty) is an explicitly empty list,
    /// never a request to infer facts.
    pub assertions: Option<Vec<PersistedSemanticStatement>>,
}

/// [`PersistedEdge`]'s stored fields, in the positional order, before the
/// old-form check.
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
    /// An edge holding `assertions`, in the form every new write takes.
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
    /// Whether a sidecar holds data: the old form a decode refuses.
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
