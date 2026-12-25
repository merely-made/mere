//! How the shapes lead to each other, and what a shape takes over from those that it leads to.

use super::path::Path;
use super::shapes::{Rule, Shape};

/// The most levels of shapes in shapes. The check calls itself for each level.
pub(super) const LEVELS: usize = 64;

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

/// Marks every shape that leads to a marked one.
fn spread(mut marked: Vec<bool>, links: &[Vec<usize>]) -> Vec<bool> {
    let mut users = vec![Vec::new(); links.len()];
    for (at, others) in links.iter().enumerate() {
        others.iter().for_each(|&other| users[other].push(at));
    }
    let mut next: Vec<_> = (0..marked.len()).filter(|&at| marked[at]).collect();
    while let Some(at) = next.pop() {
        for &user in &users[at] {
            if !std::mem::replace(&mut marked[user], true) {
                next.push(user);
            }
        }
    }
    marked
}

/// Some shapes so that every circle goes through one of them, and that no way without them has more than `LEVELS`
/// levels.
fn cuts(links: &[Vec<usize>], first: &[usize]) -> Vec<bool> {
    let mut search = Search {
        links,
        marks: vec![Mark::New; links.len()],
        levels: vec![0; links.len()],
        cut: vec![false; links.len()],
    };
    for at in first.iter().copied().chain(0..links.len()) {
        search.visit(at, 0);
    }
    search.cut
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mark {
    New,
    Open,
    Done,
}

struct Search<'a> {
    links: &'a [Vec<usize>],
    marks: Vec<Mark>,
    levels: Vec<usize>,
    cut: Vec<bool>,
}

impl Search<'_> {
    fn visit(&mut self, at: usize, level: usize) {
        if self.marks[at] != Mark::New {
            return;
        }
        self.marks[at] = Mark::Open;
        for &other in &self.links[at] {
            if level < LEVELS {
                self.visit(other, level + 1);
            }
            self.cut[other] |= self.marks[other] != Mark::Done;
            if !self.cut[other] {
                self.levels[at] = self.levels[at].max(self.levels[other] + 1);
            }
        }
        self.cut[at] |= self.levels[at] > LEVELS;
        self.marks[at] = Mark::Done;
    }
}

#[cfg(test)]
mod tests {
    use proptest::collection::vec;
    use proptest::prelude::*;

    use super::*;

    /// How many levels there are below each shape, if a way ends where it comes to one that is cut. `None` if there is a
    /// circle.
    fn levels(links: &[Vec<usize>], cut: &[bool]) -> Option<usize> {
        let below = |at: usize| links[at].iter().filter(|&&other| !cut[other]);
        let mut levels = vec![None; links.len()];
        // Each round finds the next level.
        for _ in 0..=links.len() {
            for at in 0..links.len() {
                let below: Option<Vec<usize>> = below(at).map(|&other| levels[other]).collect();
                levels[at] = below.map(|below| below.into_iter().max().map_or(0, |it| it + 1));
            }
        }
        let levels: Option<Vec<usize>> = levels.into_iter().collect();
        levels?.into_iter().max()
    }

    proptest! {
        #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]
        #[test]
        fn no_way_without_a_cut_is_long(
            more in vec((0..200usize, 0..200usize), 0..60),
            first in vec(0..200usize, 0..5),
            holes in vec(0..200usize, 0..5),
        ) {
            // A long line with some ways across
            let mut links: Vec<Vec<usize>> = (1..=200).map(|next| vec![next]).collect();
            links.push(Vec::new());
            more.into_iter().for_each(|(from, to)| links[from].push(to));
            holes.into_iter().for_each(|at| links[at].retain(|&next| next != at + 1));
            let cut = cuts(&links, &first);
            prop_assert!(levels(&links, &cut).is_some_and(|levels| levels <= LEVELS + 1));
        }
    }

    #[test]
    fn a_very_long_way_needs_no_deep_stack() {
        let mut links: Vec<Vec<usize>> = (1..=100_000).map(|next| vec![next]).collect();
        links.push(Vec::new());
        let mut level = 0;
        for cut in cuts(&links, &[]) {
            level = if cut { 0 } else { level + 1 };
            assert!(level <= LEVELS + 1);
        }
        let last = [vec![false; 100_000], vec![true]].concat();
        assert!(spread(last, &links).into_iter().all(|it| it));
    }

    #[test]
    fn a_short_way_has_no_cut() {
        let links = [vec![1, 2], vec![2, 3], vec![3], vec![]];
        assert_eq!(cuts(&links, &[]), [false; 4]);
        let links = [vec![1], vec![2], vec![1, 3], vec![]];
        assert_eq!(cuts(&links, &[]), [false, true, false, false]);
        assert_eq!(cuts(&links, &[2]), [false, false, true, false]);
        assert_eq!(spread(cuts(&links, &[]), &links), [true, true, true, false]);
    }
}
