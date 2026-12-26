//! How the shapes lead to each other, and what a shape takes over from those that it leads to.

use mere_shapes::links::{cuts, spread};

use super::path::Path;
use super::shapes::{Rule, Shape};

pub(super) fn link(shapes: &mut [Shape]) {
    let rules = |shape: &Shape| -> Vec<usize> {
        let rules = shape.constraints.iter().flat_map(|it| it.rule.shapes());
        rules.chain(shape.conditions.iter().copied()).collect()
    };
    let rules: Vec<_> = shapes.iter().map(rules).collect();
    let properties: Vec<_> = shapes.iter().map(|it| it.properties.clone()).collect();
    let all: Vec<_> = rules
        .iter()
        .zip(&properties)
        .map(|(a, b)| [a.as_slice(), b].concat())
        .collect();

    // What several nodes can lead to comes first, as the verdicts of a shape that is cut are kept.
    let with_path = |at: &usize| shapes[*at].path.is_some();
    let mut first: Vec<_> = (0..shapes.len()).filter(with_path).collect();
    first = first.into_iter().flat_map(|at| rules[at].clone()).collect();
    let cut = cuts(&all, &first);
    let leading_to = |marks: Vec<bool>, links: &[Vec<usize>]| spread(marks, links);
    let circular = leading_to(cut.clone(), &all);
    let entangled = leading_to(cuts(&properties, &[]), &properties);
    let unknown = shapes.iter().map(|it| it.own_unknown).collect();
    let unknown = leading_to(unknown, &all);
    let gathers = shapes.iter().map(|it| it.gathers).collect();
    let gathers = leading_to(gathers, &all);

    let forward = |it: &Shape| it.path.as_ref().is_some_and(Path::is_forward_step);
    let forward: Vec<_> = shapes.iter().map(forward).collect();
    for (at, shape) in shapes.iter_mut().enumerate() {
        shape.cut = cut[at];
        shape.circular = circular[at];
        shape.entangled = entangled[at];
        shape.unknown = unknown[at];
        shape.gathers = gathers[at];
        let below = if shape.separate().is_empty() {
            &all[at]
        } else {
            &rules[at]
        };
        shape.own_unknown |= below.iter().any(|&other| unknown[other]);
        shape.wide = shape.properties.iter().filter(|&&it| forward[it]).count() > 1;
        // The order does not matter for a verdict, so what takes the least comes first.
        for constraint in &mut shape.constraints {
            if let Rule::All(shapes) | Rule::Any(shapes) = &mut constraint.rule {
                shapes.sort_by_key(|&other| circular[other]);
            }
        }
        let is_nested = |rule: &Rule| !rule.shapes().is_empty();
        shape.constraints.sort_by_key(|it| is_nested(&it.rule));
    }
}
