use std::collections::HashMap;

use spargebra::algebra::PropertyPathExpression;

use super::RuleEvalError;
use super::algebra::Context;
use super::store::{Premise, Reach};
use super::terms::Id;

type PathEdges = Vec<(Id, Id, Vec<Premise>)>;

pub(super) fn path_edges(
    path: &PropertyPathExpression,
    context: &Context<'_>,
    ground: bool,
) -> Result<PathEdges, RuleEvalError> {
    Ok(match path {
        PropertyPathExpression::Link(predicate) => {
            let Some(predicate) = context.terms.get(predicate.clone()) else {
                return Ok(Vec::new());
            };
            let reach = Reach {
                rows: 0..context.store.end(),
                ground,
                working: true,
            };
            context
                .store
                .matching([None, Some(predicate), None], &reach)
                .map(|row| {
                    let [subject, _, object] = context.store.triple(row);
                    (subject, object, vec![Premise::new(row, ground)])
                })
                .collect()
        },
        PropertyPathExpression::Inv(inner) => path_edges(inner, context, ground)?
            .into_iter()
            .map(|(from, to, premises)| (to, from, premises))
            .collect(),
        PropertyPathExpression::Seq(left, right) => {
            let mut by_subject = HashMap::<_, Vec<_>>::new();
            for (from, to, premises) in path_edges(right, context, ground)? {
                by_subject.entry(from).or_default().push((to, premises));
            }
            path_edges(left, context, ground)?
                .into_iter()
                .flat_map(|(from, mid, left)| {
                    by_subject
                        .get(&mid)
                        .into_iter()
                        .flatten()
                        .map(move |(to, right)| {
                            (from, *to, left.iter().chain(right).copied().collect())
                        })
                })
                .collect()
        },
        PropertyPathExpression::OneOrMorePath(inner)
        | PropertyPathExpression::ZeroOrMorePath(inner)
        | PropertyPathExpression::ZeroOrOnePath(inner) => {
            let zero = !matches!(path, PropertyPathExpression::OneOrMorePath(_));
            let repeat = !matches!(path, PropertyPathExpression::ZeroOrOnePath(_));
            let mut next = std::collections::BTreeMap::<_, Vec<_>>::new();
            for (from, to, proof) in path_edges(inner, context, ground)? {
                next.entry(from).or_default().push((to, proof));
            }
            if zero {
                let reach = Reach {
                    rows: 0..context.store.end(),
                    ground,
                    working: true,
                };
                for row in context.store.matching([None, None, None], &reach) {
                    let [s, _, o] = context.store.triple(row);
                    next.entry(s).or_default();
                    next.entry(o).or_default();
                }
            }
            let mut rows = vec![];
            for &start in next.keys() {
                context.check()?;
                let mut seen = std::collections::HashSet::new();
                if zero {
                    seen.insert(start);
                    rows.push((start, start, vec![]))
                }
                let mut queue = std::collections::VecDeque::from([(start, Vec::new())]);
                while let Some((at, prefix)) = queue.pop_front() {
                    context.check()?;
                    for (to, proof) in next.get(&at).into_iter().flatten() {
                        if seen.insert(*to) {
                            let proof: Vec<_> = prefix.iter().chain(proof).copied().collect();
                            if repeat {
                                queue.push_back((*to, proof.clone()))
                            }
                            rows.push((start, *to, proof));
                        }
                    }
                }
            }
            rows
        },
        _ => return Err(RuleEvalError::UnsupportedPattern),
    })
}
