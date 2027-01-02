// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Order solution indices, never re-run the rule or discard the proof attached
//! to a solution. Delegate term comparison (including numeric promotion) to
//! the SPARQL evaluator, using only the columns named by ORDER BY.
use super::{
    RuleEvalError,
    algebra::{Rows, select},
};
use crate::dataset::{IndexedDataset, View};
use oxrdf::{GraphName, Literal, NamedNode, Quad, Term, Variable};
use spareval::{QueryEvaluator, QueryResults};
use spargebra::algebra::{Expression, OrderExpression, QueryExpression};
use spargebra::term::TriplePattern;
use std::collections::BTreeSet;

pub(super) fn order(
    mut rows: Rows,
    expressions: &[OrderExpression],
) -> Result<Rows, RuleEvalError> {
    let mut names = BTreeSet::new();
    for expr in expressions {
        let (OrderExpression::Asc(Expression::Variable(v))
        | OrderExpression::Desc(Expression::Variable(v))) = expr
        else {
            return Err(RuleEvalError::UnsupportedPattern);
        };
        names.insert(v.clone());
    }
    rows.sort_by_cached_key(|r| r.bindings.order_key());
    if rows.len() < 2 {
        return Ok(rows);
    }
    let mut id = Variable::new_unchecked("row");
    while names.contains(&id) {
        id = Variable::new_unchecked(format!("_{}", id.as_str()))
    }
    let mut key = Variable::new_unchecked("key");
    while names.contains(&key) {
        key = Variable::new_unchecked(format!("_{}", key.as_str()))
    }
    let column = |i: usize| NamedNode::new_unchecked(format!("urn:mere:order:{i}"));
    let bgp = |i: usize, v: Variable| QueryExpression::Bgp {
        patterns: vec![TriplePattern {
            subject: key.clone().into(),
            predicate: column(i).into(),
            object: v.into(),
        }],
    };
    let mut pattern = bgp(0, id.clone());
    for (i, v) in names.iter().enumerate() {
        pattern = QueryExpression::LeftJoin {
            left: Box::new(pattern),
            right: Box::new(bgp(i + 1, v.clone())),
            expression: None,
        };
    }
    let mut data = vec![];
    for (i, row) in rows.iter().enumerate() {
        let mut push = |j, t: Term| {
            data.push((
                Quad::new(column(i), column(j), t, GraphName::DefaultGraph),
                true,
            ))
        };
        push(0, Literal::from(i as i64).into());
        for (j, v) in names.iter().enumerate() {
            if let Some(value) = row.bindings.variables.get(v) {
                push(j + 1, value.clone())
            }
        }
    }
    let mut expression = expressions.to_vec();
    expression.push(OrderExpression::Asc(Expression::Variable(id.clone())));
    let query = select(
        QueryExpression::OrderBy {
            inner: Box::new(pattern),
            expression,
        },
        vec![id.clone()],
        None,
    );
    let data = IndexedDataset::from_quads(data);
    let QueryResults::Solutions(indices) = QueryEvaluator::new()
        .prepare(&query)
        .execute(data.read(View::Live))
        .map_err(RuleEvalError::Query)?
    else {
        unreachable!()
    };
    let mut input: Vec<_> = rows.into_iter().map(Some).collect();
    let mut ordered = vec![];
    for result in indices {
        let index = result.map_err(RuleEvalError::Query)?;
        let Some(Term::Literal(i)) = index.get(&id) else {
            unreachable!()
        };
        ordered.push(
            input[i.value().parse::<usize>().expect("row index")]
                .take()
                .expect("one index per row"),
        );
    }
    Ok(ordered)
}
