//! How shapes lead to each other.

/// The most levels of shapes in shapes. A check calls itself for each level.
pub const LEVELS: usize = 64;

/// The most ways through a shape that several others lead to. A check goes each of them if it cannot remember what it
/// has found.
const WAYS: usize = 1 << 10;

/// Marks every shape that leads to a marked one.
pub fn spread(mut marked: Vec<bool>, links: &[Vec<usize>]) -> Vec<bool> {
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

/// A number for each shape, which it shares with those that it leads to and that lead back to it.
pub fn groups(links: &[Vec<usize>]) -> Vec<usize> {
    let mut users = vec![Vec::new(); links.len()];
    for (at, others) in links.iter().enumerate() {
        others.iter().for_each(|&other| users[other].push(at));
    }
    // Each comes after all that it leads to, apart from those in its own group.
    let mut done = Vec::new();
    let mut seen = vec![false; links.len()];
    for start in 0..links.len() {
        let mut open = vec![(start, 0)];
        while let Some((at, next)) = open.last_mut() {
            if *next == 0 && std::mem::replace(&mut seen[*at], true) {
                open.pop();
            } else if let Some(&other) = links[*at].get(*next) {
                *next += 1;
                open.push((other, 0));
            } else {
                done.push(*at);
                open.pop();
            }
        }
    }
    let mut groups = vec![usize::MAX; links.len()];
    for (group, start) in done.into_iter().rev().enumerate() {
        let mut next = vec![start];
        while let Some(at) = next.pop() {
            if groups[at] == usize::MAX {
                groups[at] = group;
                next.extend(&users[at]);
            }
        }
    }
    groups
}

/// Some shapes so that every circle goes through one of them, and that the ways without them are neither longer than
/// `LEVELS` levels nor very many. Those of `first` are taken before others.
pub fn cuts(links: &[Vec<usize>], first: &[usize]) -> Vec<bool> {
    let mut search = Search {
        links,
        marks: vec![Mark::New; links.len()],
        levels: vec![0; links.len()],
        ways: vec![1; links.len()],
        users: vec![0; links.len()],
        cut: vec![false; links.len()],
    };
    links.iter().flatten().for_each(|&at| search.users[at] += 1);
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
    ways: Vec<usize>,
    /// How many links lead to each.
    users: Vec<usize>,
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
                self.ways[at] = self.ways[at].saturating_add(self.ways[other]);
            }
        }
        let many = self.ways[at] > WAYS && self.users[at] > 1;
        self.cut[at] |= self.levels[at] > LEVELS || many;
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

    proptest! {
        #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]
        #[test]
        fn a_group_is_what_leads_back_to_itself(links in vec(vec(0..12usize, 0..3), 12)) {
            let to: Vec<Vec<bool>> = (0..links.len())
                .map(|at| {
                    // Everything from which there is a way to it, also one of no steps.
                    let mut marked = vec![false; links.len()];
                    marked[at] = true;
                    spread(marked, &links)
                })
                .collect();
            let groups = groups(&links);
            for a in 0..links.len() {
                for b in 0..links.len() {
                    prop_assert_eq!(groups[a] == groups[b], to[a][b] && to[b][a]);
                }
            }
        }
    }

    #[test]
    fn a_very_long_way_needs_no_deep_stack() {
        let mut links: Vec<Vec<usize>> = (1..=100_000).map(|next| vec![next]).collect();
        links.push(Vec::new());
        let numbers: std::collections::HashSet<_> = groups(&links).into_iter().collect();
        assert_eq!(numbers.len(), links.len());
        let mut level = 0;
        for cut in cuts(&links, &[]) {
            level = if cut { 0 } else { level + 1 };
            assert!(level <= LEVELS + 1);
        }
        let last = [vec![false; 100_000], vec![true]].concat();
        assert!(spread(last, &links).into_iter().all(|it| it));
    }

    #[test]
    fn there_are_never_very_many_ways() {
        // Each leads to the next one twice, so there are 2^40 ways to the last one.
        let mut links: Vec<Vec<usize>> = (1..=40).map(|next| vec![next, next]).collect();
        links.push(Vec::new());
        let cut = cuts(&links, &[]);
        let mut ways = vec![1; links.len()];
        for at in (0..40).rev() {
            let next = if cut[at + 1] { 0 } else { ways[at + 1] };
            ways[at] += 2 * next;
        }
        assert!(ways.iter().all(|&ways| ways <= 2 * WAYS + 1), "{ways:?}");
        // One with many parts that nobody else leads to stays whole.
        let mut links = vec![(1..=5_000).collect()];
        links.resize(5_001, Vec::new());
        assert!(!cuts(&links, &[]).contains(&true));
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
