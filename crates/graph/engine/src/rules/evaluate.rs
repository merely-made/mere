mod algebra;
#[cfg(test)]
mod carried_layer_tests;
mod carry;
mod closure;
mod found;
mod group;
mod held;
mod index;
mod memo;
mod ordering;
mod path;
#[cfg(test)]
mod pieces_tests;
mod plan;
mod replay;
mod routes;
pub(super) mod scheduled;
mod scope;
mod solve;
mod store;
mod terms;
mod working;

use std::any::Any;
use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::sync::Arc;

use oxrdf::{BlankNode, NamedNode, NamedOrBlankNode, Quad, Term, Triple, Variable};
use spareval::CancellationToken;
use spargebra::term::{NamedNodePattern, TermTemplate, TripleTemplate};

use super::{ValidatedRule, ValidatedRuleSet};
use crate::dataset::{
    self, DerivedError, DerivedFact, DerivedKey, DerivedSupport, Earlier, Evidence, IndexedDataset,
    Routes,
};
pub use carry::Changes;
pub use closure::Closure;
pub use replay::RuleReplayContext;
pub use scope::RuleGraphScope;

#[derive(Debug)]
pub enum RuleEvalError {
    DigestMismatch,
    Dataset(DerivedError),
    UnsupportedPattern,
    Query(spareval::QueryEvaluationError),
    FixedPointLimit { stratum: usize, passes: usize },
    StatementLimit { max: usize },
    Cancelled,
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
            Self::StatementLimit { max } => {
                write!(f, "the rules lead to more than {max} statements")
            },
            Self::Cancelled => f.write_str("the rule run was cancelled"),
        }
    }
}

impl std::error::Error for RuleEvalError {}

#[derive(Clone)]
pub struct EvalOptions {
    pub max_passes_per_stratum: usize,
    /// How many statements there may be, held and derived. Each takes up to 150 bytes. In a closure that has seen
    /// edits, statements that are gone may still count.
    pub max_statements: Option<usize>,
    /// A rule with `NOT`, a group or a new blank node is not stopped halfway.
    pub cancellation: Option<CancellationToken>,
}

impl Default for EvalOptions {
    fn default() -> Self {
        Self {
            max_passes_per_stratum: 1024,
            max_statements: None,
            cancellation: None,
        }
    }
}

pub fn materialize(
    dataset: &mut IndexedDataset,
    key: DerivedKey,
    rules: &ValidatedRuleSet,
) -> Result<(), RuleEvalError> {
    materialize_with_options(dataset, key, rules, &EvalOptions::default())
}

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

pub fn materialize_with_options(
    dataset: &mut IndexedDataset,
    key: DerivedKey,
    rules: &ValidatedRuleSet,
    options: &EvalOptions,
) -> Result<(), RuleEvalError> {
    materialize_scoped(dataset, key, rules, &RuleGraphScope::default(), options)
}

pub fn materialize_replay(
    dataset: &mut IndexedDataset,
    key: DerivedKey,
    rules: &ValidatedRuleSet,
    context: &RuleReplayContext,
) -> Result<(), RuleEvalError> {
    materialize_replay_with_options(dataset, key, rules, context, &EvalOptions::default())
}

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
    let earlier = dataset.take_earlier(&key);
    if let Some(Earlier {
        evidence,
        removed,
        added,
    }) = earlier
        && let Some(kept) = Kept::of(evidence)
        && let Ok((closure, changes)) = kept.0.apply(&removed, &added, options, context)
    {
        let evidence = Arc::new(Kept(closure));
        return dataset
            .carry_derived(
                derivation,
                evidence,
                &removed,
                &changes.removed,
                &changes.added,
            )
            .map_err(RuleEvalError::Dataset);
    }
    let closure = Closure::run(dataset, rules, scope, options, context)?;
    dataset
        .replace_derived_with(derivation, Arc::new(Kept(closure)))
        .map_err(RuleEvalError::Dataset)
}

#[derive(Clone, Debug)]
struct Kept(Closure);

impl Kept {
    /// Copies it if another copy of the dataset still reads it.
    fn of(evidence: Arc<dyn Evidence>) -> Option<Self> {
        let evidence: Arc<dyn Any + Send + Sync> = evidence;
        evidence.downcast().ok().map(Arc::unwrap_or_clone)
    }
}

impl Evidence for Kept {
    fn quads<'a>(
        &'a self,
        terms: &'a mut dataset::Terms,
    ) -> Box<dyn Iterator<Item = dataset::Quad> + 'a> {
        Box::new(self.0.layer(terms))
    }

    fn derives(&self, quad: &Quad) -> bool {
        self.0.derived_row(quad).is_some()
    }

    fn kept(&self, quad: &Quad) -> Option<DerivedSupport> {
        self.0.kept(quad)
    }

    fn routes(&self, quad: &Quad, limit: usize) -> Result<Routes, String> {
        let routes = self.0.routes(quad, limit);
        routes.map_err(|error| error.to_string())
    }
}

/// Every derived fact with one proof: a rule and the held statements it rests on.
///
/// Spelling out the premises of every fact can take far longer than deriving them. A caller that
/// wants few of them should keep a [`Closure`] and ask it.
pub fn evaluate(
    dataset: &IndexedDataset,
    set: &ValidatedRuleSet,
) -> Result<Vec<DerivedFact>, RuleEvalError> {
    evaluate_with_options(dataset, set, &EvalOptions::default())
}

pub fn evaluate_with_options(
    dataset: &IndexedDataset,
    set: &ValidatedRuleSet,
    options: &EvalOptions,
) -> Result<Vec<DerivedFact>, RuleEvalError> {
    let context = set
        .requires_replay_context()
        .then(RuleReplayContext::capture);
    let scope = RuleGraphScope::default();
    let closure = Closure::run(dataset, set, &scope, options, context.as_ref())?;
    Ok(closure.facts().collect())
}

pub fn evaluate_replay(
    dataset: &IndexedDataset,
    set: &ValidatedRuleSet,
    context: &RuleReplayContext,
) -> Result<Vec<DerivedFact>, RuleEvalError> {
    let scope = RuleGraphScope::default();
    let closure = Closure::run(dataset, set, &scope, &EvalOptions::default(), Some(context))?;
    Ok(closure.facts().collect())
}

impl ValidatedRuleSet {
    pub fn requires_replay_context(&self) -> bool {
        self.rules()
            .iter()
            .any(|rule| replay::requires_replay(rule.body()))
    }

    /// Whether the rules or their data can bring new blank nodes.
    fn makes_blanks(&self) -> bool {
        let mut stated = HashSet::new();
        for triple in self.data() {
            collect_blanks(&triple.clone().into(), &mut stated);
        }
        let mut heads = self.rules().iter().flat_map(ValidatedRule::head);
        !stated.is_empty()
            || heads.any(super::validate::allocates_blank)
            || self.requires_replay_context()
    }
}

fn fresh_blank(name: &str, reserved: &HashSet<BlankNode>) -> BlankNode {
    (0_u64..)
        .find_map(|salt| {
            let uuid = uuid::Uuid::new_v5(
                &uuid::Uuid::NAMESPACE_OID,
                format!("{name}:{salt}").as_bytes(),
            );
            let blank = BlankNode::new_unchecked(format!("rule{}", uuid.simple()));
            (!reserved.contains(&blank)).then_some(blank)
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

struct Solution {
    bindings: Bindings,
    premises: Vec<store::Premise>,
    blank_mapping: Option<uuid::Uuid>,
}

impl Solution {
    fn new(bindings: Bindings, mut premises: Vec<store::Premise>) -> Self {
        premises.sort_unstable();
        premises.dedup();
        Self {
            bindings,
            premises,
            blank_mapping: None,
        }
    }
}

fn instantiate(
    triple: &TripleTemplate,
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
    pattern: &TermTemplate,
    bindings: &Bindings,
    blank: &mut impl FnMut(&BlankNode) -> BlankNode,
) -> Option<Term> {
    Some(match pattern {
        TermTemplate::Variable(variable) => bindings.variables.get(variable)?.clone(),
        TermTemplate::BlankNode(node) => blank(node).into(),
        TermTemplate::NamedNode(node) => node.clone().into(),
        TermTemplate::Literal(literal) => literal.clone().into(),
        TermTemplate::Triple(triple) => instantiate(triple, bindings, blank)?.into(),
    })
}
