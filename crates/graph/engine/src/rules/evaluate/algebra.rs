use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use oxiri::Iri;
use oxrdf::{Term, Variable};
use spareval::{QueryEvaluator, QueryResults};
use spargebra::Query;
use spargebra::algebra::{Expression, Function, GraphPattern};
use spargebra::term::{NamedNodePattern, TermPattern, TriplePattern};

use super::group::group;
use super::path::path_edges;
use super::replay::Site;
use super::store::{Premise, Reach, Store};
use super::terms::Terms;
use super::{Bindings, RuleEvalError, Solution};
use crate::dataset::{IndexedDataset, View};

/// Runs a whole body over full terms. Rules that assign, group or generate values run here, because
/// their answers depend on every solution at once.
#[derive(Clone)]
pub(super) struct Context<'a> {
    pub store: &'a Store,
    pub scheduled: Option<&'a super::EvalOptions>,
    pub terms: &'a Terms,
    pub replay: Option<Site<'a>>,
    pub base_iri: Option<Iri<String>>,
}

pub(super) type Rows = Vec<Solution>;

impl<'a> Context<'a> {
    pub(super) fn check(&self) -> Result<(), RuleEvalError> {
        if self
            .scheduled
            .and_then(|o| o.cancellation.as_ref())
            .is_some_and(spareval::CancellationToken::is_cancelled)
        {
            Err(RuleEvalError::Cancelled)
        } else {
            Ok(())
        }
    }
    // SPARQL parsing invents fresh anonymous path intermediates. Their
    // labels are not part of a SHACL solution. Keep the existing RL key.
    fn row_key(&self, row: &Solution) -> String {
        if self.scheduled.is_some() {
            serde_json::to_string(&row.bindings.order_key()).expect("RDF term text")
        } else {
            row.bindings.replay_key()
        }
    }
    fn step(&self, branch: u8) -> Self {
        Self {
            replay: self.replay.as_ref().map(|site| site.step(branch)),
            ..self.clone()
        }
    }

    fn nested(&self) -> Self {
        Self {
            replay: self.replay.as_ref().map(Site::nested),
            ..self.clone()
        }
    }

    fn row_contexts(&self, mut rows: Rows) -> impl Iterator<Item = (Solution, Self)> + use<'a> {
        if self.replay.is_some() {
            rows.sort_by_cached_key(|row| (self.row_key(row), row.premises.clone()));
        }
        let mut occurrences = HashMap::<String, u64>::new();
        let context = self.clone();
        rows.into_iter().map(move |mut row| {
            let replay = context.replay.as_ref().map(|site| {
                let key = context.row_key(&row);
                let occurrence = occurrences.entry(key.clone()).or_default();
                let site = site.mapping(&key, *occurrence, &mut row.blank_mapping);
                *occurrence += 1;
                site
            });
            (
                row,
                Self {
                    replay,
                    ..context.clone()
                },
            )
        })
    }

    pub(super) fn run(
        &self,
        pattern: &GraphPattern,
        ground: bool,
        seed: &Bindings,
    ) -> Result<Rows, RuleEvalError> {
        self.check()?;
        Ok(match pattern {
            GraphPattern::Bgp { patterns } => self.bgp(
                patterns,
                ground,
                seed,
                vec![Solution::new(seed.clone(), Vec::new())],
            ),
            GraphPattern::Path {
                subject,
                path,
                object,
            } => path_edges(path, self, ground)?
                .into_iter()
                .filter_map(|(from, to, premises)| {
                    let mut bindings = seed.clone();
                    (match_term(subject, &self.terms.term(from), &mut bindings)
                        && match_term(object, &self.terms.term(to), &mut bindings))
                    .then_some(Solution::new(bindings, premises))
                })
                .collect(),
            GraphPattern::Join { left, right } => {
                let left = self.step(0).run(left, ground, seed)?;
                if let GraphPattern::Group { variables, .. } = right.as_ref() {
                    let mut joined = Vec::new();
                    for (row, context) in self.step(1).row_contexts(left) {
                        let mut keys = Bindings::default();
                        keys.variables.extend(
                            row.bindings
                                .variables
                                .iter()
                                .filter(|(key, _)| variables.contains(key))
                                .map(|(key, term)| (key.clone(), term.clone())),
                        );
                        joined.extend(
                            context
                                .nested()
                                .run(right, ground, &keys)?
                                .iter()
                                .filter_map(|group| merge(&row, group)),
                        );
                    }
                    joined
                } else if let GraphPattern::Bgp { patterns } = right.as_ref() {
                    self.bgp(patterns, ground, seed, left)
                } else {
                    let right = self.step(1).run(right, ground, seed)?;
                    left.iter()
                        .flat_map(|left| right.iter().filter_map(|right| merge(left, right)))
                        .collect()
                }
            },
            GraphPattern::Graph {
                name: NamedNodePattern::NamedNode(name),
                inner,
            } if matches!(
                name.as_str(),
                super::super::BASE_GRAPH | super::super::shacl::SHACL_BASE_GRAPH
            ) =>
            {
                self.step(0).run(inner, true, seed)?
            },
            GraphPattern::Filter { expr, inner } => {
                let mut rows = Vec::new();
                for (row, context) in self
                    .step(1)
                    .row_contexts(self.step(0).run(inner, ground, seed)?)
                {
                    self.check()?;
                    if context.filter(expr, ground, &row.bindings)? {
                        rows.push(row);
                    }
                }
                rows
            },
            GraphPattern::Extend {
                inner,
                variable,
                expression,
            } => {
                let mut rows = Vec::new();
                for (mut row, context) in self
                    .step(1)
                    .row_contexts(self.step(0).run(inner, ground, seed)?)
                {
                    self.check()?;
                    let (expression, evaluator) = context.expression(expression);
                    let evaluate = GraphPattern::Extend {
                        inner: Box::new(literal_row(&row.bindings)),
                        variable: variable.clone(),
                        expression,
                    };
                    if let Some(term) = scalar(
                        evaluate,
                        &row.bindings,
                        vec![variable.clone()],
                        self.base_iri.as_ref(),
                        evaluator,
                    )?
                    .and_then(|mut row| row.remove(variable))
                        && bind(&mut row.bindings.variables, variable.clone(), term)
                    {
                        rows.push(row);
                    }
                }
                rows
            },
            GraphPattern::Slice {
                inner,
                start,
                length,
            } => self
                .step(0)
                .run(inner, ground, seed)?
                .into_iter()
                .skip(*start)
                .take(length.unwrap_or(usize::MAX))
                .collect(),
            GraphPattern::OrderBy { inner, expression } => {
                super::ordering::order(self.step(0).run(inner, ground, seed)?, expression)?
            },
            GraphPattern::Project { inner, variables } => {
                let mut rows = self.step(0).run(inner, ground, seed)?;
                for row in &mut rows {
                    row.bindings.variables.retain(|key, _| {
                        variables.contains(key) || seed.variables.contains_key(key)
                    });
                    row.bindings.anonymous.clear();
                }
                rows
            },
            GraphPattern::Union { left, right } => {
                let mut rows = self.step(0).run(left, ground, seed)?;
                rows.extend(self.step(1).run(right, ground, seed)?);
                rows
            },
            GraphPattern::Distinct { inner } => {
                let mut rows = self.step(0).run(inner, ground, seed)?;
                let mut seen = HashSet::new();
                rows.retain(|row| seen.insert(row.bindings.clone()));
                rows
            },
            GraphPattern::Group {
                inner,
                variables,
                aggregates,
            } => {
                let mut rows = self.step(0).run(inner, ground, seed)?;
                if self.replay.is_some() {
                    rows.sort_by_cached_key(|row| self.row_key(row));
                }
                group(rows, variables, aggregates)?
            },
            _ => return Err(RuleEvalError::UnsupportedPattern),
        })
    }

    /// Extends each of `solutions`. `seed` is what the text binds before these patterns: a predicate
    /// variable bound there, or by an earlier pattern here, sees working statements.
    fn bgp(
        &self,
        patterns: &[TriplePattern],
        ground: bool,
        seed: &Bindings,
        mut solutions: Rows,
    ) -> Rows {
        let mut named: HashSet<Variable> = seed.variables.keys().cloned().collect();
        for pattern in patterns {
            let reach = Reach {
                rows: 0..self.store.end(),
                ground,
                working: match &pattern.predicate {
                    NamedNodePattern::NamedNode(_) => true,
                    NamedNodePattern::Variable(variable) => named.contains(variable),
                },
            };
            let mut joined = Vec::new();
            for solution in solutions {
                let predicate = match &pattern.predicate {
                    NamedNodePattern::NamedNode(name) => Some(name.clone().into()),
                    NamedNodePattern::Variable(variable) => {
                        solution.bindings.variables.get(variable).cloned()
                    },
                };
                let Some(ids) = self.known([
                    bound(&pattern.subject, &solution.bindings),
                    predicate,
                    bound(&pattern.object, &solution.bindings),
                ]) else {
                    continue;
                };
                for row in self.store.matching(ids, &reach) {
                    let triple = self.store.triple(row).map(|id| self.terms.term(id));
                    let mut bindings = solution.bindings.clone();
                    if match_triple(pattern, triple.each_ref(), &mut bindings) {
                        let mut premises = solution.premises.clone();
                        premises.push(Premise::new(row, ground));
                        joined.push(Solution {
                            bindings,
                            premises,
                            blank_mapping: solution.blank_mapping,
                        });
                    }
                }
            }
            solutions = joined;
            triple_variables(pattern, &mut named);
        }
        solutions
    }

    /// `None` when a term is one no statement mentions.
    fn known(&self, terms: [Option<Term>; 3]) -> Option<[Option<super::terms::Id>; 3]> {
        let mut ids = [None; 3];
        for (id, term) in ids.iter_mut().zip(terms) {
            if let Some(term) = term {
                *id = Some(self.terms.get(&term)?);
            }
        }
        Some(ids)
    }

    fn filter(
        &self,
        expression: &Expression,
        ground: bool,
        bindings: &Bindings,
    ) -> Result<bool, RuleEvalError> {
        match expression {
            Expression::Not(inner) if matches!(inner.as_ref(), Expression::Exists(_)) => {
                let Expression::Exists(pattern) = inner.as_ref() else {
                    unreachable!()
                };
                return Ok(self
                    .step(0)
                    .nested()
                    .run(pattern, ground, bindings)?
                    .is_empty());
            },
            Expression::And(left, right) => {
                return Ok(self.step(0).filter(left, ground, bindings)?
                    && self.step(1).filter(right, ground, bindings)?);
            },
            _ => {},
        }
        if let Some(holds) = direct(expression, bindings) {
            return Ok(holds);
        }
        let (expression, evaluator) = self.expression(expression);
        passes(expression, bindings, self.base_iri.as_ref(), evaluator)
    }

    fn expression(&self, expression: &Expression) -> (Expression, QueryEvaluator) {
        let (expression, evaluator) = self.replay.as_ref().map_or_else(
            || (expression.clone(), QueryEvaluator::new()),
            |site| site.expression(expression),
        );
        (expression, super::working::with_names(evaluator))
    }
}

/// Whether a filter without generated values or `NOT { }` passes.
pub(super) fn holds(
    expression: &Expression,
    bindings: &Bindings,
    base: Option<&Iri<String>>,
) -> Result<bool, RuleEvalError> {
    if let Some(holds) = direct(expression, bindings) {
        return Ok(holds);
    }
    let evaluator = super::working::with_names(QueryEvaluator::new());
    passes(expression.clone(), bindings, base, evaluator)
}

fn passes(
    expr: Expression,
    bindings: &Bindings,
    base: Option<&Iri<String>>,
    evaluator: QueryEvaluator,
) -> Result<bool, RuleEvalError> {
    let pattern = GraphPattern::Filter {
        expr,
        inner: Box::new(literal_row(bindings)),
    };
    Ok(scalar(pattern, bindings, Vec::new(), base, evaluator)?.is_some())
}

fn triple_variables(triple: &TriplePattern, names: &mut HashSet<Variable>) {
    for term in [&triple.subject, &triple.object] {
        match term {
            TermPattern::Variable(variable) => {
                names.insert(variable.clone());
            },
            TermPattern::Triple(triple) => triple_variables(triple, names),
            _ => {},
        }
    }
    if let NamedNodePattern::Variable(variable) = &triple.predicate {
        names.insert(variable.clone());
    }
}

fn bound(pattern: &TermPattern, bindings: &Bindings) -> Option<Term> {
    match pattern {
        TermPattern::Variable(variable) => bindings.variables.get(variable).cloned(),
        TermPattern::BlankNode(label) => bindings.anonymous.get(label.as_str()).cloned(),
        TermPattern::NamedNode(node) => Some(node.clone().into()),
        TermPattern::Literal(literal) => Some(literal.clone().into()),
        TermPattern::Triple(_) => None,
    }
}

fn direct(expression: &Expression, bindings: &Bindings) -> Option<bool> {
    let value = |expression: &Expression| match expression {
        Expression::Variable(variable) => bindings.variables.get(variable).cloned(),
        Expression::NamedNode(name) => Some(name.clone().into()),
        _ => None,
    };
    match expression {
        Expression::Not(inner) => direct(inner, bindings).map(|holds| !holds),
        Expression::SameTerm(left, right) => Some(value(left)? == value(right)?),
        Expression::FunctionCall(
            kind @ (Function::IsIri | Function::IsBlank | Function::IsLiteral),
            arguments,
        ) => {
            let [Expression::Variable(variable)] = arguments.as_slice() else {
                return None;
            };
            let term = bindings.variables.get(variable)?;
            Some(match kind {
                Function::IsIri => matches!(term, Term::NamedNode(_)),
                Function::IsBlank => matches!(term, Term::BlankNode(_)),
                _ => matches!(term, Term::Literal(_)),
            })
        },
        Expression::FunctionCall(Function::Custom(name), arguments) => {
            let arguments: Vec<_> = arguments.iter().map(value).collect::<Option<_>>()?;
            super::working::test(name, &arguments)
        },
        _ => None,
    }
}

fn bind<K: Ord>(bindings: &mut BTreeMap<K, Term>, key: K, value: Term) -> bool {
    match bindings.entry(key) {
        std::collections::btree_map::Entry::Occupied(prior) => prior.get() == &value,
        std::collections::btree_map::Entry::Vacant(slot) => {
            slot.insert(value);
            true
        },
    }
}

fn match_triple(
    pattern: &TriplePattern,
    [subject, predicate, object]: [&Term; 3],
    bindings: &mut Bindings,
) -> bool {
    let predicate_matches = match (&pattern.predicate, predicate) {
        (NamedNodePattern::NamedNode(expected), Term::NamedNode(actual)) => expected == actual,
        (NamedNodePattern::NamedNode(_), _) => false,
        (NamedNodePattern::Variable(variable), _) => {
            bind(&mut bindings.variables, variable.clone(), predicate.clone())
        },
    };
    predicate_matches
        && match_term(&pattern.subject, subject, bindings)
        && match_term(&pattern.object, object, bindings)
}

fn match_term(pattern: &TermPattern, term: &Term, bindings: &mut Bindings) -> bool {
    match (pattern, term) {
        (TermPattern::Variable(variable), term) => {
            bind(&mut bindings.variables, variable.clone(), term.clone())
        },
        (TermPattern::BlankNode(label), term) => {
            bind(&mut bindings.anonymous, label.as_str().into(), term.clone())
        },
        (TermPattern::NamedNode(expected), Term::NamedNode(actual)) => expected == actual,
        (TermPattern::Literal(expected), Term::Literal(actual)) => expected == actual,
        (TermPattern::Triple(pattern), Term::Triple(triple)) => match_triple(
            pattern,
            [
                &triple.subject.clone().into(),
                &triple.predicate.clone().into(),
                &triple.object,
            ],
            bindings,
        ),
        _ => false,
    }
}

fn merge(left: &Solution, right: &Solution) -> Option<Solution> {
    let mut bindings = left.bindings.clone();
    for (variable, value) in &right.bindings.variables {
        if !bind(&mut bindings.variables, variable.clone(), value.clone()) {
            return None;
        }
    }
    for (name, value) in &right.bindings.anonymous {
        if !bind(&mut bindings.anonymous, name.clone(), value.clone()) {
            return None;
        }
    }
    let premises = left.premises.iter().chain(&right.premises).copied();
    Some(Solution::new(bindings, premises.collect()))
}

fn unit() -> GraphPattern {
    GraphPattern::Bgp {
        patterns: Vec::new(),
    }
}

fn literal_row(bindings: &Bindings) -> GraphPattern {
    bindings
        .variables
        .iter()
        .fold(unit(), |inner, (variable, term)| match term {
            Term::Literal(literal) => GraphPattern::Extend {
                inner: Box::new(inner),
                variable: variable.clone(),
                expression: Expression::Literal(literal.clone()),
            },
            _ => inner,
        })
}

fn scalar(
    pattern: GraphPattern,
    input: &Bindings,
    outputs: Vec<Variable>,
    base_iri: Option<&Iri<String>>,
    evaluator: QueryEvaluator,
) -> Result<Option<BTreeMap<Variable, Term>>, RuleEvalError> {
    let empty = IndexedDataset::from_quads([]);
    let variables = outputs
        .into_iter()
        .chain(input.variables.keys().cloned())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let query = select(pattern, variables, base_iri.cloned());
    let mut prepared = evaluator.prepare(&query);
    for (variable, term) in &input.variables {
        if !matches!(term, Term::Literal(_)) {
            prepared = prepared.substitute_variable(variable.clone(), term.clone());
        }
    }
    let QueryResults::Solutions(mut solutions) = prepared
        .execute(empty.read(View::Live))
        .map_err(RuleEvalError::Query)?
    else {
        unreachable!()
    };
    solutions
        .next()
        .transpose()
        .map_err(RuleEvalError::Query)
        .map(|row| {
            row.map(|row| {
                row.iter()
                    .map(|(variable, term)| (variable.clone(), term.clone()))
                    .collect()
            })
        })
}

pub(super) fn select(
    pattern: GraphPattern,
    variables: Vec<Variable>,
    base_iri: Option<Iri<String>>,
) -> Query {
    Query::Select {
        dataset: None,
        base_iri,
        pattern: GraphPattern::Project {
            inner: Box::new(pattern),
            variables,
        },
    }
}
