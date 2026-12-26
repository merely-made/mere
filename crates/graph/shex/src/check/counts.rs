//! How many values each triple constraint can have, together with the others.

use std::collections::HashMap;
use std::ops::Range;

use rbe::{Component, Max, Rbe};

/// Without a limit.
pub(super) const MANY: usize = usize::MAX;

/// A triple expression, with a number for each triple constraint.
#[derive(Debug)]
pub(super) enum Counts {
    Constraint {
        at: usize,
        least: usize,
        most: usize,
    },
    EachOf(Vec<Counts>),
    OneOf(Vec<Counts>),
    Group {
        of: Box<Counts>,
        least: usize,
        most: usize,
    },
}

impl Counts {
    /// `places` has the number of each component.
    pub(super) fn new(expression: &Rbe<Component>, places: &HashMap<Component, usize>) -> Self {
        let all = |values: &[Rbe<Component>]| -> Vec<_> {
            let parts = values.iter();
            parts.map(|it| Self::new(it, places)).collect()
        };
        let group = |of: &Rbe<Component>, least, most| Self::Group {
            of: Box::new(Self::new(of, places)),
            least,
            most,
        };
        let most = |max: &Max| match max {
            Max::Unbounded => MANY,
            Max::IntMax(most) => *most,
        };
        match expression {
            Rbe::Empty => Self::EachOf(Vec::new()),
            Rbe::Fail { .. } => Self::OneOf(Vec::new()),
            Rbe::Symbol { value, card } => Self::Constraint {
                at: places[value],
                least: card.min.value,
                most: most(&card.max),
            },
            Rbe::And { values } => Self::EachOf(all(values)),
            Rbe::Or { values } => Self::OneOf(all(values)),
            Rbe::Star { value } => group(value, 0, MANY),
            Rbe::Plus { value } => group(value, 1, MANY),
            Rbe::Repeat { value, card } => group(value, card.min.value, most(&card.max)),
        }
    }

    /// Whether a node matches with these numbers of values for the constraints.
    pub(super) fn fit(&self, numbers: &[usize]) -> bool {
        let times = self.times(numbers);
        times.is_some_and(|(least, most)| least <= 1 && most >= 1)
    }

    /// How often the expression has to match to use up these values: any number from the first to the second one will
    /// do. As each constraint is there only once, this is exact.
    fn times(&self, numbers: &[usize]) -> Option<(usize, usize)> {
        match self {
            Self::Constraint { at, least, most } => {
                parts(numbers[*at], numbers[*at], *least, *most)
            },
            Self::EachOf(all) => all.iter().try_fold((0, MANY), |(least, most), one| {
                let times = one.times(numbers)?;
                let both = (least.max(times.0), most.min(times.1));
                (both.0 <= both.1).then_some(both)
            }),
            Self::OneOf(all) => all.iter().try_fold((0, 0), |(least, most), one| {
                let times = one.times(numbers)?;
                Some((least + times.0, times.1.saturating_add(most)))
            }),
            Self::Group { of, least, most } => {
                let (low, high) = of.times(numbers)?;
                parts(low, high, *least, *most)
            },
        }
    }

    /// The least and the most values that some of the constraints can have in all.
    pub(super) fn range(&self, some: &Range<usize>) -> (usize, usize) {
        match self {
            Self::Constraint { at, least, most } => match some.contains(at) {
                true => (*least, *most),
                false => (0, 0),
            },
            Self::EachOf(all) => all.iter().fold((0, 0), |(least, most), one| {
                let range = one.range(some);
                (least.saturating_add(range.0), most.saturating_add(range.1))
            }),
            Self::OneOf(all) => {
                let ranges = all.iter().map(|one| one.range(some));
                let widest = |a: (usize, usize), b: (usize, usize)| (a.0.min(b.0), a.1.max(b.1));
                ranges.reduce(widest).unwrap_or_default()
            },
            Self::Group { of, least, most } => {
                let (low, high) = of.range(some);
                (low.saturating_mul(*least), high.saturating_mul(*most))
            },
        }
    }
}

/// How many parts of `least` to `most` things can make up a number of things from `low` to `high`.
fn parts(low: usize, high: usize, least: usize, most: usize) -> Option<(usize, usize)> {
    let first = match (low, most) {
        (0, _) => 0,
        (_, 0) => return None,
        _ => low.div_ceil(most),
    };
    let last = high.checked_div(least).unwrap_or(MANY);
    (first <= last).then_some((first, last))
}
