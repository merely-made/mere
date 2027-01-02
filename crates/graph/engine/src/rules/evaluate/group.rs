use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use oxrdf::{GraphName, Literal, NamedNode, Quad, Term, Variable};
use spareval::{QueryEvaluator, QueryResults};
use spargebra::algebra::{AggregateExpression, QueryExpression};
use spargebra::term::TriplePattern;

use super::algebra::{Rows, select};
use super::{Bindings, RuleEvalError, Solution};
use crate::dataset::{IndexedDataset, View};

pub(super) fn group(
    rows: Rows,
    keys: &[Variable],
    aggregates: &[(Variable, AggregateExpression)],
) -> Result<Rows, RuleEvalError> {
    let mut places = HashMap::<Vec<Option<Term>>, usize>::new();
    let mut partitions = Vec::<(Vec<Option<Term>>, Rows)>::new();
    if keys.is_empty() {
        places.insert(Vec::new(), 0);
        partitions.push((Vec::new(), Vec::new()));
    }
    for row in rows {
        let key: Vec<_> = keys
            .iter()
            .map(|variable| row.bindings.variables.get(variable).cloned())
            .collect();
        let place = *places.entry(key.clone()).or_insert_with(|| {
            partitions.push((key, Vec::new()));
            partitions.len() - 1
        });
        partitions[place].1.push(row);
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
        let premises = rows.iter().flat_map(|row| &row.premises).copied();
        out.push(Solution::new(bindings, premises.collect()));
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
    let mut pattern = QueryExpression::Bgp {
        patterns: vec![TriplePattern {
            subject: row_variable.clone().into(),
            predicate: tag.into(),
            object: Literal::from(true).into(),
        }],
    };
    for variable in &variables {
        pattern = QueryExpression::LeftJoin {
            left: Box::new(pattern),
            expression: None,
            right: Box::new(QueryExpression::Bgp {
                patterns: vec![TriplePattern {
                    subject: row_variable.clone().into(),
                    predicate: row_predicate(variable).into(),
                    object: variable.clone().into(),
                }],
            }),
        };
    }
    let grouped = QueryExpression::Group {
        inner: Box::new(QueryExpression::Project {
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
