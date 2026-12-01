// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use std::collections::HashMap;

use oxrdf::Term;
use spargebra::algebra::PropertyPathExpression;

use super::{Relation, RuleEvalError, Supports};

type PathEdges = Vec<(Term, Term, Supports)>;

pub(super) fn path_edges(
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
