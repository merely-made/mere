//! Derived facts promoted to assertions, and the check that a promoted one still has its basis
//! (lessons D25 and D28).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use oxrdf::{NamedNode, NamedOrBlankNode, Quad, Term, Triple};

use super::{DerivedFact, IndexedDataset, View};
use crate::model::{AssertionBasis, AssertionMethod, GraphScope, SemanticStatementSpec};
use crate::{GRAPH_SCOPE_AGENT, GRAPH_SCOPE_MOOT, GRAPH_SCOPE_SOURCE, GRAPH_SCOPE_USER};
use crate::{PROV_WAS_DERIVED_FROM, RDF_REIFIES};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PromotionError {
    /// No live statement with an IRI asserts this premise, so the basis could not name it.
    UnnamedPremise(Box<Quad>),
    BlankGraph,
}

impl fmt::Display for PromotionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnnamedPremise(quad) => write!(f, "no named statement asserts {quad}"),
            Self::BlankGraph => f.write_str("a fact in a blank-node graph cannot be promoted"),
        }
    }
}

impl std::error::Error for PromotionError {}

impl IndexedDataset {
    /// The assertion `asserter` would make by promoting `fact`. Its basis names the rule and every
    /// live statement of each premise. The host writes it to the journal.
    pub fn promotion(
        &self,
        fact: &DerivedFact,
        rule_version: Option<String>,
        asserter: &NamedNode,
        asserted_at_ms: Option<u64>,
    ) -> Result<SemanticStatementSpec, PromotionError> {
        let mut evidence = BTreeSet::new();
        for premise in &fact.support.premises {
            let statements = self.statements_of(premise);
            if statements.is_empty() {
                return Err(PromotionError::UnnamedPremise(Box::new(premise.clone())));
            }
            evidence.extend(statements);
        }
        Ok(SemanticStatementSpec {
            predicate: fact.quad.predicate.as_str().into(),
            label: None,
            basis: AssertionBasis {
                note: None,
                method: Some(AssertionMethod {
                    iri: fact.support.method.as_str().into(),
                    version: rule_version,
                }),
                evidence: evidence.into_iter().collect(),
            },
            graph_scope: scope(&fact.quad)?,
            provenance_iri: Some(asserter.as_str().into()),
            asserted_at_ms,
        })
    }

    /// The statements `statement` was derived from that no longer hold. A premise with several
    /// statements still holds while one of them does. Empty means the basis stands.
    pub fn withdrawn_basis(&self, statement: &NamedNode) -> Vec<NamedNode> {
        let derived_from = NamedNode::new_unchecked(PROV_WAS_DERIVED_FROM);
        let statement = NamedOrBlankNode::from(statement.clone());
        let evidence: BTreeSet<_> = self
            .quads_matching(
                View::Live,
                Some(&statement),
                Some(&derived_from),
                None,
                None,
            )
            .filter_map(|quad| NamedNode::try_from(quad.object).ok())
            .collect();
        let mut premises = BTreeMap::<String, (bool, Vec<NamedNode>)>::new();
        for source in evidence {
            let premise = self.reified(View::History, &source);
            // Evidence that never was a statement, such as a captured page, has no withdrawal.
            let Some(premise) = premise else { continue };
            let live = self.reified(View::Live, &source).is_some();
            let entry = premises.entry(premise.to_string()).or_default();
            entry.0 |= live;
            entry.1.push(source);
        }
        premises
            .into_values()
            .filter(|(live, _)| !live)
            .flat_map(|(_, sources)| sources)
            .collect()
    }

    fn statements_of(&self, premise: &Quad) -> Vec<String> {
        let triple = Triple::new(
            premise.subject.clone(),
            premise.predicate.clone(),
            premise.object.clone(),
        );
        self.quads_matching(
            View::Live,
            None,
            Some(&NamedNode::new_unchecked(RDF_REIFIES)),
            Some(&triple.into()),
            Some(&premise.graph_name),
        )
        .filter_map(|quad| match quad.subject {
            NamedOrBlankNode::NamedNode(name) => Some(name.into_string().to_string()),
            NamedOrBlankNode::BlankNode(_) => None,
        })
        .collect()
    }

    fn reified(&self, view: View, statement: &NamedNode) -> Option<Term> {
        self.quads_matching(
            view,
            Some(&statement.clone().into()),
            Some(&NamedNode::new_unchecked(RDF_REIFIES)),
            None,
            None,
        )
        .next()
        .map(|quad| quad.object)
    }
}

fn scope(quad: &Quad) -> Result<GraphScope, PromotionError> {
    use oxrdf::GraphName;
    Ok(match &quad.graph_name {
        GraphName::DefaultGraph => GraphScope::Default,
        GraphName::BlankNode(_) => return Err(PromotionError::BlankGraph),
        GraphName::NamedNode(name) => match name.as_str() {
            GRAPH_SCOPE_SOURCE => GraphScope::Source,
            GRAPH_SCOPE_USER => GraphScope::User,
            GRAPH_SCOPE_AGENT => GraphScope::Agent,
            GRAPH_SCOPE_MOOT => GraphScope::Moot,
            other => GraphScope::Custom(other.into()),
        },
    })
}

#[cfg(test)]
#[path = "promotion_tests.rs"]
mod tests;
