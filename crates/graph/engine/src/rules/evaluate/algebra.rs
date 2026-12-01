// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use oxiri::Iri;
use oxrdf::{GraphName, Literal, NamedNode, Quad, Term, Triple, Variable};
use spareval::{QueryEvaluator, QueryResults};
use spargebra::Query;
use spargebra::algebra::{
    AggregateExpression, Expression, Function, GraphPattern, PropertyPathExpression,
};
use spargebra::term::{NamedNodePattern, TermPattern, TriplePattern};

use super::{Bindings, Relation, RuleEvalError, Solution, Supports};
use crate::dataset::{IndexedDataset, View};

pub(super) struct Context<'a> {
    pub current: &'a Relation,
    pub base: &'a Relation,
    pub now: &'a OnceCell<Literal>,
    pub base_iri: Option<Iri<String>>,
}

type Rows = Vec<Solution>;

impl Context<'_> {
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
                        .then_some(Solution { bindings, supports })
                    })
                    .collect()
            },
            GraphPattern::Join { left, right } => {
                let left = self.run(left, ground, seed)?;
                if let GraphPattern::Group { variables, .. } = right.as_ref() {
                    let mut joined = Vec::new();
                    for row in left {
                        let mut keys = Bindings::default();
                        keys.variables.extend(
                            row.bindings
                                .variables
                                .iter()
                                .filter(|(key, _)| variables.contains(key))
                                .map(|(key, term)| (key.clone(), term.clone())),
                        );
                        joined.extend(
                            self.run(right, ground, &keys)?
                                .iter()
                                .filter_map(|group| merge(&row, group)),
                        );
                    }
                    joined
                } else {
                    let right = self.run(right, ground, seed)?;
                    left.iter()
                        .flat_map(|left| right.iter().filter_map(|right| merge(left, right)))
                        .collect()
                }
            },
            GraphPattern::Graph {
                name: NamedNodePattern::NamedNode(name),
                inner,
            } if name.as_str() == super::super::BASE_GRAPH => self.run(inner, true, seed)?,
            GraphPattern::Filter { expr, inner } => {
                let mut rows = Vec::new();
                for row in self.run(inner, ground, seed)? {
                    if self.filter(expr, ground, &row.bindings)? {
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
                for mut row in self.run(inner, ground, seed)? {
                    let evaluate = GraphPattern::Extend {
                        inner: Box::new(unit()),
                        variable: variable.clone(),
                        expression: self.expression(expression),
                    };
                    if let Some(term) = scalar(
                        evaluate,
                        &row.bindings,
                        vec![variable.clone()],
                        self.base_iri.as_ref(),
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
            } => group(self.run(inner, ground, seed)?, variables, aggregates)?,
            _ => return Err(RuleEvalError::UnsupportedPattern),
        })
    }

    fn bgp(&self, patterns: &[TriplePattern], ground: bool, seed: &Bindings) -> Rows {
        let relation = if ground { self.base } else { self.current };
        let mut solutions = vec![Solution {
            bindings: seed.clone(),
            supports: Supports::unit(),
        }];
        for pattern in patterns {
            let mut joined = Vec::new();
            for solution in solutions {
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
                let buckets = match predicate {
                    Some(predicate) => EitherBuckets::One(relation.0.get(predicate)),
                    None => EitherBuckets::All(relation.0.values()),
                };
                for bucket in buckets {
                    for (triple, support) in bucket {
                        let mut bindings = solution.bindings.clone();
                        if match_triple(pattern, triple, &mut bindings) {
                            joined.push(Solution {
                                bindings,
                                supports: solution.supports.join(support),
                            });
                        }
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
        // The checked rule language lowers NOT to a correlated NOT EXISTS.
        // Keep the correlation and ground selection in the annotated reader.
        match expression {
            Expression::Not(inner) if matches!(inner.as_ref(), Expression::Exists(_)) => {
                let Expression::Exists(pattern) = inner.as_ref() else {
                    unreachable!()
                };
                return Ok(self.run(pattern, ground, bindings)?.is_empty());
            },
            Expression::And(left, right) => {
                return Ok(
                    self.filter(left, ground, bindings)? && self.filter(right, ground, bindings)?
                );
            },
            _ => {},
        }
        Ok(scalar(
            GraphPattern::Filter {
                expr: self.expression(expression),
                inner: Box::new(unit()),
            },
            bindings,
            Vec::new(),
            self.base_iri.as_ref(),
        )?
        .is_some())
    }

    fn expression(&self, expression: &Expression) -> Expression {
        let mut expression = expression.clone();
        freeze_now(&mut expression, self.now);
        expression
    }
}

fn freeze_now(expression: &mut Expression, now: &OnceCell<Literal>) {
    use Expression::*;
    match expression {
        FunctionCall(Function::Now, _) => {
            let literal = now.get_or_init(|| {
                let elapsed = web_time::SystemTime::now()
                    .duration_since(web_time::UNIX_EPOCH)
                    .expect("a current clock");
                let nanos = i128::try_from(elapsed.as_nanos()).expect("timestamp fits i128");
                let timestamp = time::OffsetDateTime::from_unix_timestamp_nanos(nanos)
                    .expect("current time is representable");
                let lexical = timestamp
                    .format(&time::format_description::well_known::Rfc3339)
                    .expect("current UTC time formats as RFC 3339");
                oxrdf::Literal::new_typed_literal(lexical, oxrdf::vocab::xsd::DATE_TIME)
            });
            *expression = Literal(literal.clone());
        },
        Or(a, b)
        | And(a, b)
        | Equal(a, b)
        | SameTerm(a, b)
        | Greater(a, b)
        | GreaterOrEqual(a, b)
        | Less(a, b)
        | LessOrEqual(a, b)
        | Add(a, b)
        | Subtract(a, b)
        | Multiply(a, b)
        | Divide(a, b) => {
            freeze_now(a, now);
            freeze_now(b, now);
        },
        UnaryPlus(a) | UnaryMinus(a) | Not(a) => freeze_now(a, now),
        In(term, list) => {
            freeze_now(term, now);
            for expression in list {
                freeze_now(expression, now);
            }
        },
        FunctionCall(_, list) | Coalesce(list) => {
            for expression in list {
                freeze_now(expression, now);
            }
        },
        If(condition, yes, no) => {
            freeze_now(condition, now);
            freeze_now(yes, now);
            freeze_now(no, now);
        },
        NamedNode(_) | Literal(_) | Variable(_) | Exists(_) | Bound(_) => {},
    }
}

type PathEdges = Vec<(Term, Term, Supports)>;

fn path_edges(
    path: &PropertyPathExpression,
    relation: &Relation,
) -> Result<PathEdges, RuleEvalError> {
    Ok(match path {
        PropertyPathExpression::NamedNode(predicate) => relation
            .0
            .get(predicate)
            .into_iter()
            .flatten()
            .map(|(triple, supports)| {
                (
                    triple.subject.clone().into(),
                    triple.object.clone(),
                    supports.clone(),
                )
            })
            .collect(),
        PropertyPathExpression::Reverse(inner) => path_edges(inner, relation)?
            .into_iter()
            .map(|(from, to, supports)| (to, from, supports))
            .collect(),
        PropertyPathExpression::Sequence(left, right) => {
            let mut by_subject = HashMap::<_, Vec<_>>::new();
            for (from, to, supports) in path_edges(right, relation)? {
                by_subject.entry(from).or_default().push((to, supports));
            }
            path_edges(left, relation)?
                .into_iter()
                .flat_map(|(from, mid, left)| {
                    by_subject
                        .get(&mid)
                        .into_iter()
                        .flatten()
                        .map(move |(to, right)| (from.clone(), to.clone(), left.join(right)))
                })
                .collect()
        },
        _ => return Err(RuleEvalError::UnsupportedPattern),
    })
}

enum EitherBuckets<'a> {
    One(Option<&'a HashMap<Triple, Supports>>),
    All(std::collections::hash_map::Values<'a, NamedNode, HashMap<Triple, Supports>>),
}

impl<'a> Iterator for EitherBuckets<'a> {
    type Item = &'a HashMap<Triple, Supports>;

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Self::One(one) => one.take(),
            Self::All(all) => all.next(),
        }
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
    Some(Solution {
        bindings,
        supports: left.supports.join(&right.supports),
    })
}

fn unit() -> GraphPattern {
    GraphPattern::Bgp {
        patterns: Vec::new(),
    }
}

fn scalar(
    pattern: GraphPattern,
    input: &Bindings,
    outputs: Vec<Variable>,
    base_iri: Option<&Iri<String>>,
) -> Result<Option<BTreeMap<Variable, Term>>, RuleEvalError> {
    let empty = IndexedDataset::from_quads([]);
    let variables = outputs
        .into_iter()
        .chain(input.variables.keys().cloned())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let query = select(pattern, variables, base_iri.cloned());
    let evaluator = QueryEvaluator::new();
    let mut prepared = evaluator.prepare(&query);
    for (variable, term) in &input.variables {
        prepared = prepared.substitute_variable(variable.clone(), term.clone());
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
    // Aggregate the SPARQL multiset once per key. Alternate supports for the
    // same input mapping do not change multiplicity. A group needs evidence
    // for every matched row, including rows whose term causes an error.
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
        out.push(Solution { bindings, supports });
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
    // A row ID preserves input multiplicity. RDF storage also preserves blank
    // nodes, which SPARQL VALUES cannot hold.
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
