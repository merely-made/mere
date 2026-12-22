use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use oxiri::Iri;
use oxrdf::{GraphName, Literal, NamedNode, Quad, Term, Triple, Variable};
use spareval::{QueryEvaluator, QueryResults};
use spargebra::Query;
use spargebra::algebra::{AggregateExpression, Expression, Function, GraphPattern};
use spargebra::term::{NamedNodePattern, TermPattern, TriplePattern};

use super::path::path_edges;
use super::replay::Site;
use super::{Bindings, Relation, RuleEvalError, Solution, Supports};
use crate::dataset::{IndexedDataset, View};

#[derive(Clone)]
pub(super) struct Context<'a> {
    pub current: &'a Relation,
    pub base: &'a Relation,
    pub replay: Option<Site<'a>>,
    pub base_iri: Option<Iri<String>>,
}

type Rows = Vec<Solution>;

impl<'a> Context<'a> {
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
            rows.sort_by_cached_key(|row| {
                let mut supports = row.supports.0.clone();
                supports.sort_unstable();
                (row.bindings.replay_key(), supports)
            });
        }
        let mut occurrences = HashMap::<String, u64>::new();
        let context = self.clone();
        rows.into_iter().map(move |mut row| {
            let replay = context.replay.as_ref().map(|site| {
                let key = row.bindings.replay_key();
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
        Ok(match pattern {
            GraphPattern::Bgp { patterns } => self.bgp(patterns, ground, seed),
            GraphPattern::Path {
                subject,
                path,
                object,
            } => {
                let relation = if ground { self.base } else { self.current };
                path_edges(path, relation)?
                    .into_iter()
                    .filter_map(|(from, to, supports)| {
                        let mut bindings = seed.clone();
                        (match_term(subject, &from, &mut bindings)
                            && match_term(object, &to, &mut bindings))
                        .then_some(Solution::new(bindings, supports))
                    })
                    .collect()
            },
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
            } if name.as_str() == super::super::BASE_GRAPH => {
                self.step(0).run(inner, true, seed)?
            },
            GraphPattern::Filter { expr, inner } => {
                let mut rows = Vec::new();
                for (row, context) in self
                    .step(1)
                    .row_contexts(self.step(0).run(inner, ground, seed)?)
                {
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
            GraphPattern::Group {
                inner,
                variables,
                aggregates,
            } => {
                let mut rows = self.step(0).run(inner, ground, seed)?;
                if self.replay.is_some() {
                    rows.sort_by_cached_key(|row| row.bindings.replay_key());
                }
                group(rows, variables, aggregates)?
            },
            _ => return Err(RuleEvalError::UnsupportedPattern),
        })
    }

    fn bgp(&self, patterns: &[TriplePattern], ground: bool, seed: &Bindings) -> Rows {
        let relation = if ground { self.base } else { self.current };
        let mut solutions = vec![Solution::new(seed.clone(), Supports::unit())];
        for pattern in patterns {
            let mut joined = Vec::new();
            for solution in solutions {
                let subject = bound(&pattern.subject, &solution.bindings);
                let object = bound(&pattern.object, &solution.bindings);
                let predicate = match &pattern.predicate {
                    NamedNodePattern::NamedNode(name) => Some(name),
                    NamedNodePattern::Variable(variable) => {
                        match solution.bindings.variables.get(variable) {
                            Some(Term::NamedNode(name)) => Some(name),
                            Some(_) => continue,
                            None => None,
                        }
                    },
                };
                for (triple, support) in
                    relation.matching(subject.as_ref(), predicate, object.as_ref())
                {
                    let mut bindings = solution.bindings.clone();
                    if match_triple(pattern, triple, &mut bindings) {
                        joined.push(Solution::new(bindings, solution.supports.join(support)));
                    }
                }
            }
            solutions = joined;
        }
        solutions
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
            Expression::Not(inner) => {
                if let Some(holds) = direct(inner, bindings) {
                    return Ok(!holds);
                }
            },
            _ => {
                if let Some(holds) = direct(expression, bindings) {
                    return Ok(holds);
                }
            },
        }
        let (expr, evaluator) = self.expression(expression);
        Ok(scalar(
            GraphPattern::Filter {
                expr,
                inner: Box::new(literal_row(bindings)),
            },
            bindings,
            Vec::new(),
            self.base_iri.as_ref(),
            evaluator,
        )?
        .is_some())
    }

    fn expression(&self, expression: &Expression) -> (Expression, QueryEvaluator) {
        let (expression, evaluator) = self.replay.as_ref().map_or_else(
            || (expression.clone(), QueryEvaluator::new()),
            |site| site.expression(expression),
        );
        (expression, super::working::with_names(evaluator))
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
        Expression::SameTerm(left, right) => Some(value(left)? == value(right)?),
        Expression::FunctionCall(Function::Custom(name), arguments) => {
            let arguments: Vec<_> = arguments.iter().map(value).collect::<Option<_>>()?;
            super::working::test(name, &arguments)
        },
        _ => None,
    }
}

pub(super) fn has_negation(expression: &Expression) -> bool {
    match expression {
        Expression::And(left, right) => has_negation(left) || has_negation(right),
        Expression::Not(inner) => matches!(inner.as_ref(), Expression::Exists(_)),
        _ => false,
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

fn match_triple(pattern: &TriplePattern, triple: &Triple, bindings: &mut Bindings) -> bool {
    let predicate_matches = match &pattern.predicate {
        NamedNodePattern::NamedNode(expected) => expected == &triple.predicate,
        NamedNodePattern::Variable(variable) => bind(
            &mut bindings.variables,
            variable.clone(),
            triple.predicate.clone().into(),
        ),
    };
    predicate_matches
        && match_term(&pattern.subject, &triple.subject.clone().into(), bindings)
        && match_term(&pattern.object, &triple.object, bindings)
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
        (TermPattern::Triple(pattern), Term::Triple(triple)) => {
            match_triple(pattern, triple, bindings)
        },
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
    Some(Solution::new(bindings, left.supports.join(&right.supports)))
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

fn select(pattern: GraphPattern, variables: Vec<Variable>, base_iri: Option<Iri<String>>) -> Query {
    Query::Select {
        dataset: None,
        base_iri,
        pattern: GraphPattern::Project {
            inner: Box::new(pattern),
            variables,
        },
    }
}

fn group(
    rows: Rows,
    keys: &[Variable],
    aggregates: &[(Variable, AggregateExpression)],
) -> Result<Rows, RuleEvalError> {
    let mut partitions = HashMap::<Vec<Option<Term>>, Rows>::new();
    if keys.is_empty() {
        partitions.insert(Vec::new(), Vec::new());
    }
    for row in rows {
        let key = keys
            .iter()
            .map(|variable| row.bindings.variables.get(variable).cloned())
            .collect();
        partitions.entry(key).or_default().push(row);
    }
    let mut out = Vec::new();
    for (key, rows) in partitions {
        let mut bindings = Bindings::default();
        bindings.variables.extend(
            keys.iter()
                .cloned()
                .zip(key)
                .filter_map(|(variable, term)| Some((variable, term?))),
        );
        let values = aggregate(&rows, aggregates)?;
        if !aggregates
            .iter()
            .all(|(variable, _)| values.contains_key(variable))
        {
            continue;
        }
        bindings.variables.extend(values);
        let supports = rows
            .iter()
            .fold(Supports::unit(), |all, row| all.join(&row.supports));
        out.push(Solution::new(bindings, supports));
    }
    Ok(out)
}

fn aggregate(
    rows: &[Solution],
    aggregates: &[(Variable, AggregateExpression)],
) -> Result<BTreeMap<Variable, Term>, RuleEvalError> {
    let mut values = BTreeMap::new();
    let mut remaining = Vec::new();
    for (variable, aggregate) in aggregates {
        if let AggregateExpression::CountSolutions { distinct } = aggregate {
            let count = if *distinct {
                rows.iter()
                    .map(|row| &row.bindings)
                    .collect::<HashSet<_>>()
                    .len()
            } else {
                rows.len()
            };
            values.insert(
                variable.clone(),
                Literal::from(u64::try_from(count).expect("group count fits u64")).into(),
            );
        } else {
            remaining.push((variable.clone(), aggregate.clone()));
        }
    }
    if remaining.is_empty() {
        return Ok(values);
    }
    let variables: BTreeSet<_> = rows
        .iter()
        .flat_map(|row| row.bindings.variables.keys().cloned())
        .collect();
    let row_variable = (0_u64..)
        .map(|i| Variable::new_unchecked(format!("_mere_row_{i}")))
        .find(|v| !variables.contains(v))
        .expect("a fresh row variable");
    let tag = NamedNode::new_unchecked("urn:mere:sparql-rl:row");
    let row_predicate = |variable: &Variable| {
        NamedNode::new_unchecked(format!(
            "urn:mere:sparql-rl:binding:{}",
            super::hex(variable.as_str().as_bytes())
        ))
    };
    let mut quads = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let id = NamedNode::new_unchecked(format!("urn:mere:sparql-rl:row:{index}"));
        quads.push((
            Quad::new(
                id.clone(),
                tag.clone(),
                Literal::from(true),
                GraphName::DefaultGraph,
            ),
            true,
        ));
        for (variable, term) in &row.bindings.variables {
            quads.push((
                Quad::new(
                    id.clone(),
                    row_predicate(variable),
                    term.clone(),
                    GraphName::DefaultGraph,
                ),
                true,
            ));
        }
    }
    let table = IndexedDataset::from_quads(quads);
    let mut pattern = GraphPattern::Bgp {
        patterns: vec![TriplePattern {
            subject: row_variable.clone().into(),
            predicate: tag.into(),
            object: Literal::from(true).into(),
        }],
    };
    for variable in &variables {
        pattern = GraphPattern::LeftJoin {
            left: Box::new(pattern),
            expression: None,
            right: Box::new(GraphPattern::Bgp {
                patterns: vec![TriplePattern {
                    subject: row_variable.clone().into(),
                    predicate: row_predicate(variable).into(),
                    object: variable.clone().into(),
                }],
            }),
        };
    }
    let grouped = GraphPattern::Group {
        inner: Box::new(GraphPattern::Project {
            inner: Box::new(pattern),
            variables: variables.into_iter().collect(),
        }),
        variables: Vec::new(),
        aggregates: remaining.clone(),
    };
    let query = select(
        grouped,
        remaining
            .iter()
            .map(|(variable, _)| variable.clone())
            .collect(),
        None,
    );
    let QueryResults::Solutions(mut solutions) = QueryEvaluator::new()
        .prepare(&query)
        .execute(table.read(View::Live))
        .map_err(RuleEvalError::Query)?
    else {
        unreachable!()
    };
    if let Some(row) = solutions.next().transpose().map_err(RuleEvalError::Query)? {
        values.extend(
            row.iter()
                .map(|(variable, term)| (variable.clone(), term.clone())),
        );
    }
    Ok(values)
}
