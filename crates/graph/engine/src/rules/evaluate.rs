// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Stratified rule evaluation with held-quad provenance.

mod algebra;
mod path;
mod replay;
mod scope;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

use oxrdf::{BlankNode, GraphName, NamedNode, NamedOrBlankNode, Term, Triple, Variable};
use spargebra::term::{NamedNodePattern, TermPattern, TriplePattern};

use super::ValidatedRuleSet;
use crate::dataset::{DerivedError, DerivedFact, DerivedKey, DerivedSupport, IndexedDataset, View};
pub use replay::RuleReplayContext;
pub use scope::RuleGraphScope;

#[derive(Debug)]
pub enum RuleEvalError {
    DigestMismatch,
    Dataset(DerivedError),
    UnsupportedPattern,
    Query(spareval::QueryEvaluationError),
    FixedPointLimit { stratum: usize, passes: usize },
    MissingReplayContext,
    InvalidReplayTime,
}

impl fmt::Display for RuleEvalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DigestMismatch => {
                f.write_str("the selected rule digest does not match the checked rules")
            },
            Self::Dataset(error) => error.fmt(f),
            Self::UnsupportedPattern => {
                f.write_str("the checked rule contains unsupported evaluation algebra")
            },
            Self::Query(error) => error.fmt(f),
            Self::MissingReplayContext => {
                f.write_str("volatile rules require a retained replay context at a pinned revision")
            },
            Self::InvalidReplayTime => f.write_str("the rule replay timestamp is invalid"),
            Self::FixedPointLimit { stratum, passes } => write!(
                f,
                "rule stratum {stratum} did not converge within {passes} passes"
            ),
        }
    }
}

impl std::error::Error for RuleEvalError {}

/// Evaluation bounds applied before the revision's derived layer is replaced.
#[derive(Clone, Copy, Debug)]
pub struct EvalOptions {
    /// Includes the pass that verifies the stratum is stable.
    pub max_passes_per_stratum: usize,
}

impl Default for EvalOptions {
    fn default() -> Self {
        Self {
            max_passes_per_stratum: 1024,
        }
    }
}

/// Evaluate the checked rules over the default graph of the held projection.
/// Publish the complete derived layer only after successful evaluation.
///
/// # Errors
/// Refuses missing replay inputs for volatile rules, mismatched digests, stale
/// cursors, and evaluation failures.
pub fn materialize(
    dataset: &mut IndexedDataset,
    key: DerivedKey,
    rules: &ValidatedRuleSet,
) -> Result<(), RuleEvalError> {
    materialize_with_options(dataset, key, rules, &EvalOptions::default())
}

/// Materialize rules over the target and explicitly admitted schema graphs.
/// Use a dedicated revision-bound index for each concurrent graph scope.
///
/// # Errors
/// Refuses volatile rules, mismatched digests, stale cursors, and evaluation failures.
pub fn materialize_scoped(
    dataset: &mut IndexedDataset,
    key: DerivedKey,
    rules: &ValidatedRuleSet,
    scope: &RuleGraphScope,
    options: &EvalOptions,
) -> Result<(), RuleEvalError> {
    if rules.requires_replay_context() {
        return Err(RuleEvalError::MissingReplayContext);
    }
    materialize_inner(dataset, key, rules, scope, options, None)
}

/// Install a complete derivation with caller-selected evaluation options.
///
/// # Errors
/// Refuses missing replay inputs for volatile rules, mismatched digests, stale
/// cursors, and evaluation failures.
pub fn materialize_with_options(
    dataset: &mut IndexedDataset,
    key: DerivedKey,
    rules: &ValidatedRuleSet,
    options: &EvalOptions,
) -> Result<(), RuleEvalError> {
    materialize_scoped(dataset, key, rules, &RuleGraphScope::default(), options)
}

/// Materialize a pinned revision with its retained clock and generator seed.
///
/// # Errors
/// Refuses invalid contexts, mismatched digests, stale cursors, and evaluation failures.
pub fn materialize_replay(
    dataset: &mut IndexedDataset,
    key: DerivedKey,
    rules: &ValidatedRuleSet,
    context: &RuleReplayContext,
) -> Result<(), RuleEvalError> {
    materialize_replay_with_options(dataset, key, rules, context, &EvalOptions::default())
}

/// Materialize a pinned revision with retained inputs and caller-selected limits.
/// # Errors
/// Refuses invalid contexts, mismatched digests, stale cursors, and evaluation failures.
pub fn materialize_replay_with_options(
    dataset: &mut IndexedDataset,
    key: DerivedKey,
    rules: &ValidatedRuleSet,
    context: &RuleReplayContext,
    options: &EvalOptions,
) -> Result<(), RuleEvalError> {
    materialize_inner(
        dataset,
        key,
        rules,
        &RuleGraphScope::default(),
        options,
        Some(context),
    )
}

fn materialize_inner(
    dataset: &mut IndexedDataset,
    key: DerivedKey,
    rules: &ValidatedRuleSet,
    scope: &RuleGraphScope,
    options: &EvalOptions,
    context: Option<&RuleReplayContext>,
) -> Result<(), RuleEvalError> {
    if key != scope.key(rules, key.cursor) {
        return Err(RuleEvalError::DigestMismatch);
    }
    let derivation = dataset
        .begin_derivation(key)
        .map_err(RuleEvalError::Dataset)?;
    let facts = evaluate_inner(dataset, rules, scope, options, context)?;
    dataset
        .replace_derived(derivation, facts)
        .map_err(RuleEvalError::Dataset)
}

/// Evaluate a checked set against the held default graph, returning conclusions
/// and supports without installing a derived layer.
/// Conclusions can overlap held assertions when the rules independently produce them.
///
/// # Errors
/// Returns an error on evaluation failure.
pub fn evaluate(
    dataset: &IndexedDataset,
    set: &ValidatedRuleSet,
) -> Result<Vec<DerivedFact>, RuleEvalError> {
    evaluate_with_options(dataset, set, &EvalOptions::default())
}

/// Evaluate a checked set with caller-selected evaluation options.
///
/// # Errors
/// Returns an error on evaluation failure.
pub fn evaluate_with_options(
    dataset: &IndexedDataset,
    set: &ValidatedRuleSet,
    options: &EvalOptions,
) -> Result<Vec<DerivedFact>, RuleEvalError> {
    let context = set
        .requires_replay_context()
        .then(RuleReplayContext::capture);
    evaluate_inner(
        dataset,
        set,
        &RuleGraphScope::default(),
        options,
        context.as_ref(),
    )
}

/// Evaluate a checked set with a previously captured clock and generator seed.
///
/// # Errors
/// Returns an error for an invalid context or an evaluation failure.
pub fn evaluate_replay(
    dataset: &IndexedDataset,
    set: &ValidatedRuleSet,
    context: &RuleReplayContext,
) -> Result<Vec<DerivedFact>, RuleEvalError> {
    evaluate_inner(
        dataset,
        set,
        &RuleGraphScope::default(),
        &EvalOptions::default(),
        Some(context),
    )
}

fn evaluate_inner(
    dataset: &IndexedDataset,
    set: &ValidatedRuleSet,
    scope: &RuleGraphScope,
    options: &EvalOptions,
    context: Option<&RuleReplayContext>,
) -> Result<Vec<DerivedFact>, RuleEvalError> {
    let clock = context.map(RuleReplayContext::clock).transpose()?;
    let graphs: HashSet<_> = std::iter::once(&scope.target)
        .chain(&scope.schema)
        .collect();
    let mut held: Vec<_> = graphs
        .into_iter()
        .flat_map(|graph| dataset.quads_matching(View::Live, None, None, None, Some(graph)))
        .collect();
    held.sort_by_cached_key(ToString::to_string);
    let rule_digest = hex(&set.digest().0.to_multihash_bytes());
    let mut base = Relation::default();
    for (id, quad) in held.iter().enumerate() {
        base.insert(
            Triple::new(
                quad.subject.clone(),
                quad.predicate.clone(),
                quad.object.clone(),
            ),
            vec![id],
        );
    }

    // New blank nodes must be disjoint from every retained graph label.
    let mut reserved = HashSet::new();
    for quad in dataset.quads(View::History) {
        collect_blanks(&quad.subject.into(), &mut reserved);
        collect_blanks(&quad.object, &mut reserved);
        if let GraphName::BlankNode(name) = quad.graph_name {
            reserved.insert(name);
        }
    }
    let mut data_labels = HashMap::<BlankNode, BlankNode>::new();
    let mut working = base.clone();
    let mut derived = HashMap::<(usize, Triple), Supports>::new();
    for triple in set.data() {
        let triple = scope_data(triple, &mut |label| {
            data_labels
                .entry(label.clone())
                .or_insert_with(|| {
                    fresh_blank(&format!("{rule_digest}:data:{label}"), &mut reserved)
                })
                .clone()
        });
        working.insert(triple.clone(), Vec::new());
        derived.entry((0, triple)).or_default().insert(Vec::new());
    }

    let mut strata = BTreeMap::<_, Vec<_>>::new();
    for (index, rule) in set.rules().iter().enumerate() {
        strata
            .entry(rule.stratum())
            .or_default()
            .push((index + 1, rule));
    }

    let volatile_blanks = clock.as_ref().map(|_| Arc::new(reserved.clone()));
    for (level, stratum) in &mut strata {
        // The stratifier closes run-once dependencies at an earlier stratum.
        // Their conclusions are available to all general rules in this one.
        stratum.sort_by_key(|(_, rule)| !rule.run_once());
        let mut converged = false;
        for pass in 0..options.max_passes_per_stratum {
            let mut changed = false;
            for (index, rule) in stratum.iter() {
                if pass > 0 && rule.run_once() {
                    continue;
                }
                let context = algebra::Context {
                    current: &working,
                    base: &base,
                    replay: clock.as_ref().zip(volatile_blanks.as_ref()).map(
                        |((seed, now), blanks)| {
                            replay::Site::new(*seed, now, blanks, &rule_digest, *index)
                        },
                    ),
                    base_iri: rule
                        .base_iri()
                        .map(|base| oxiri::Iri::parse(base.to_owned()).expect("admitted base IRI")),
                };
                let mut solutions = context.run(rule.body(), false, &Bindings::default())?;
                if rule.run_once() {
                    solutions.sort_by_cached_key(|solution| {
                        let mut supports = solution.supports.0.clone();
                        supports.sort_unstable();
                        (solution.bindings.order_key(), supports)
                    });
                }
                for (row_index, solution) in solutions.into_iter().enumerate() {
                    let mut allocated = HashMap::new();
                    let mut blank = |label: &BlankNode| {
                        // Parser-assigned labels for [] are process local.
                        // Number template blank nodes by first appearance.
                        let label_index = allocated.len();
                        allocated
                            .entry(label.clone())
                            .or_insert_with(|| {
                                let name =
                                    format!("{rule_digest}:{index}:{row_index}:{label_index}");
                                fresh_blank(&name, &mut reserved)
                            })
                            .clone()
                    };
                    for head in rule.head() {
                        if let Some(triple) = instantiate(head, &solution.bindings, &mut blank) {
                            let supports = derived.entry((*index, triple.clone())).or_default();
                            for premise in &solution.supports.0 {
                                supports.insert(premise.clone());
                                changed |= working.insert(triple.clone(), premise.clone());
                            }
                        }
                    }
                }
            }
            if !changed {
                converged = true;
                break;
            }
        }
        if !converged {
            return Err(RuleEvalError::FixedPointLimit {
                stratum: *level,
                passes: options.max_passes_per_stratum,
            });
        }
    }

    let methods: Vec<_> = std::iter::once(None)
        .chain(set.rules().iter().map(super::ValidatedRule::name))
        .enumerate()
        .map(|(index, name)| {
            name.cloned().unwrap_or_else(|| {
                NamedNode::new_unchecked(format!("urn:mere:sparql-rl:{rule_digest}:{index}"))
            })
        })
        .collect();
    Ok(derived
        .into_iter()
        .flat_map(|((index, triple), supports)| {
            let method = methods[index].clone();
            let quad = triple.in_graph(scope.target.clone());
            supports.0.into_iter().map({
                let held = &held;
                move |premise| DerivedFact {
                    quad: quad.clone(),
                    support: DerivedSupport {
                        method: method.clone(),
                        premises: premise.into_iter().map(|id| held[id].clone()).collect(),
                    },
                }
            })
        })
        .collect())
}

impl ValidatedRuleSet {
    /// Whether these rules use a clock or value generator that a pin must retain.
    pub fn requires_replay_context(&self) -> bool {
        self.rules()
            .iter()
            .any(|rule| replay::requires_replay(rule.body()))
    }
}

fn fresh_blank(name: &str, reserved: &mut HashSet<BlankNode>) -> BlankNode {
    (0_u64..)
        .find_map(|salt| {
            let uuid = uuid::Uuid::new_v5(
                &uuid::Uuid::NAMESPACE_OID,
                format!("{name}:{salt}").as_bytes(),
            );
            let blank = BlankNode::new_unchecked(format!("rule{}", uuid.simple()));
            reserved.insert(blank.clone()).then_some(blank)
        })
        .expect("a fresh blank node")
}

fn scope_data(triple: &Triple, blank: &mut impl FnMut(&BlankNode) -> BlankNode) -> Triple {
    let subject = match &triple.subject {
        NamedOrBlankNode::NamedNode(name) => NamedOrBlankNode::from(name.clone()),
        NamedOrBlankNode::BlankNode(name) => blank(name).into(),
    };
    let object = match &triple.object {
        Term::BlankNode(name) => blank(name).into(),
        Term::Triple(triple) => scope_data(triple, blank).into(),
        term => term.clone(),
    };
    Triple::new(subject, triple.predicate.clone(), object)
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut result = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(result, "{byte:02x}").expect("writing to String");
    }
    result
}

fn collect_blanks(term: &Term, nodes: &mut HashSet<BlankNode>) {
    match term {
        Term::BlankNode(node) => {
            nodes.insert(node.clone());
        },
        Term::Triple(triple) => {
            collect_blanks(&triple.subject.clone().into(), nodes);
            collect_blanks(&triple.object, nodes);
        },
        _ => {},
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
struct Bindings {
    variables: BTreeMap<Variable, Term>,
    anonymous: BTreeMap<String, Term>,
}

impl Bindings {
    fn replay_key(&self) -> String {
        let variables: Vec<_> = self
            .variables
            .iter()
            .map(|(name, term)| (name.as_str(), term.to_string()))
            .collect();
        let anonymous: Vec<_> = self
            .anonymous
            .iter()
            .map(|(name, term)| (name, term.to_string()))
            .collect();
        serde_json::to_string(&(variables, anonymous)).expect("serializing RDF term text")
    }

    fn order_key(&self) -> (Vec<(String, String)>, Vec<String>) {
        let variables = self
            .variables
            .iter()
            .map(|(key, value)| (key.as_str().to_owned(), value.to_string()))
            .collect();
        let mut anonymous: Vec<_> = self.anonymous.values().map(ToString::to_string).collect();
        anonymous.sort_unstable();
        (variables, anonymous)
    }
}

#[derive(Clone, Default)]
struct Supports(Vec<Vec<usize>>);

impl Supports {
    fn unit() -> Self {
        Self(vec![Vec::new()])
    }

    fn insert(&mut self, evidence: Vec<usize>) -> bool {
        if self.0.iter().any(|prior| subset(prior, &evidence)) {
            return false;
        }
        self.0.retain(|prior| !subset(&evidence, prior));
        self.0.push(evidence);
        true
    }

    fn join(&self, right: &Self) -> Self {
        let mut result = Self::default();
        for left in &self.0 {
            for right in &right.0 {
                let mut joined = left.clone();
                joined.extend(right);
                joined.sort_unstable();
                joined.dedup();
                result.insert(joined);
            }
        }
        result
    }
}

fn subset(left: &[usize], right: &[usize]) -> bool {
    left.iter().all(|item| right.binary_search(item).is_ok())
}

#[derive(Clone, Default)]
struct Relation(HashMap<NamedNode, HashMap<Triple, Supports>>);

impl Relation {
    fn insert(&mut self, triple: Triple, support: Vec<usize>) -> bool {
        self.0
            .entry(triple.predicate.clone())
            .or_default()
            .entry(triple)
            .or_default()
            .insert(support)
    }
}

struct Solution {
    bindings: Bindings,
    supports: Supports,
    blank_mapping: Option<uuid::Uuid>,
}

impl Solution {
    fn new(bindings: Bindings, supports: Supports) -> Self {
        Self {
            bindings,
            supports,
            blank_mapping: None,
        }
    }
}

fn instantiate(
    triple: &TriplePattern,
    bindings: &Bindings,
    blank: &mut impl FnMut(&BlankNode) -> BlankNode,
) -> Option<Triple> {
    let subject = NamedOrBlankNode::try_from(bound_term(&triple.subject, bindings, blank)?).ok()?;
    let predicate = match &triple.predicate {
        NamedNodePattern::NamedNode(node) => node.clone(),
        NamedNodePattern::Variable(variable) => {
            NamedNode::try_from(bindings.variables.get(variable)?.clone()).ok()?
        },
    };
    let object = bound_term(&triple.object, bindings, blank)?;
    Some(Triple::new(subject, predicate, object))
}

fn bound_term(
    pattern: &TermPattern,
    bindings: &Bindings,
    blank: &mut impl FnMut(&BlankNode) -> BlankNode,
) -> Option<Term> {
    Some(match pattern {
        TermPattern::Variable(variable) => bindings.variables.get(variable)?.clone(),
        TermPattern::BlankNode(node) => blank(node).into(),
        TermPattern::NamedNode(node) => node.clone().into(),
        TermPattern::Literal(literal) => literal.clone().into(),
        TermPattern::Triple(triple) => instantiate(triple, bindings, blank)?.into(),
    })
}
