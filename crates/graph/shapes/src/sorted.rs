//! Puts very many things in order, and ends soon after it is told to.

use std::cmp::Ordering;
use std::mem::replace;

use mere::dataset::TermId;
use rayon::join;

use crate::{Ticks, Watch};

/// So many are put in order between two looks at the watch.
const AT_ONCE: usize = 1 << 9;
/// The same for numbers.
const NUMBERS_AT_ONCE: usize = 1 << 16;

/// Puts numbers of a dataset with so many terms in order, each of them once. Some are missing when the watch says that
/// it is over.
pub fn once(nodes: &mut Vec<TermId>, terms: usize, watch: &Watch) {
    if nodes.len() <= NUMBERS_AT_ONCE {
        nodes.sort_unstable();
        nodes.dedup();
        return;
    }
    let mut ticks = Ticks::new(watch);
    let mut bits = vec![0_u64; terms / 64 + 1];
    for node in nodes.drain(..).take_while(|_| ticks.tick()) {
        let at = node.as_u32() as usize;
        bits[at / 64] |= 1 << (at % 64);
    }
    for (at, mut word) in (0_u32..).zip(bits) {
        if !ticks.tick() {
            return;
        }
        while word != 0 {
            nodes.extend(TermId::from_u32(64 * at + word.trailing_zeros()));
            word &= word - 1;
        }
    }
}

/// Sorts `items` on all cores. Equal ones stay in their order. When the watch says that it is over, all of them are
/// still there, in some order.
pub fn sort<T: Sync>(
    items: &mut [T],
    order: impl Fn(&T, &T) -> Ordering + Send + Sync,
    watch: &Watch,
) {
    let mut places: Vec<_> = (0..items.len()).collect();
    let sort = Sort {
        order: |a: &usize, b: &usize| order(&items[*a], &items[*b]),
        watch,
    };
    sort.sorted(&mut places, &mut vec![0; items.len()]);

    // Each place has the number of the item that belongs there now.
    let mut ticks = Ticks::new(watch);
    for start in 0..items.len() {
        let mut at = start;
        loop {
            if !ticks.tick() {
                return;
            }
            let from = replace(&mut places[at], at);
            if from == start {
                break;
            }
            items.swap(at, from);
            at = from;
        }
    }
}

struct Sort<'a, F> {
    order: F,
    watch: &'a Watch,
}

impl<F: Fn(&usize, &usize) -> Ordering + Sync> Sort<'_, F> {
    /// `space` is as long as `places`.
    fn sorted(&self, places: &mut [usize], space: &mut [usize]) {
        if self.watch.look() {
            return;
        }
        if places.len() <= AT_ONCE {
            places.sort_by(&self.order);
            return;
        }
        let half = places.len() / 2;
        let (first, second) = places.split_at_mut(half);
        let (space_of_first, space_of_second) = space.split_at_mut(half);
        join(
            || self.sorted(first, space_of_first),
            || self.sorted(second, space_of_second),
        );
        self.merged(first, second, space);
        places.copy_from_slice(space);
    }

    fn merged(&self, a: &[usize], b: &[usize], to: &mut [usize]) {
        if self.watch.look() {
            return;
        }
        if to.len() > AT_ONCE {
            // Equal ones of `a` come before those of `b`.
            let (of_a, of_b) = if a.len() > b.len() {
                let half = a.len() / 2;
                let is_before = |it: &usize| (self.order)(it, &a[half]).is_lt();
                (half, b.partition_point(is_before))
            } else {
                let half = b.len() / 2;
                let is_before = |it: &usize| (self.order)(it, &b[half]).is_le();
                (a.partition_point(is_before), half)
            };
            let (first, second) = to.split_at_mut(of_a + of_b);
            join(
                || self.merged(&a[..of_a], &b[..of_b], first),
                || self.merged(&a[of_a..], &b[of_b..], second),
            );
            return;
        }
        let (mut a, mut b) = (a, b);
        for place in to {
            let of_a = match (a.first(), b.first()) {
                (Some(first), Some(second)) => (self.order)(first, second).is_le(),
                (first, _) => first.is_some(),
            };
            let from = if of_a { &mut a } else { &mut b };
            let (first, rest) = from.split_first().expect("as many as places");
            *place = *first;
            *from = rest;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    use mere::query::{Bounds, CancellationToken};
    use proptest::collection::vec;
    use proptest::prelude::*;

    use super::*;

    /// Says that it is over when it is asked for the time after these.
    fn watch(looks: usize) -> Watch {
        let left = AtomicUsize::new(looks);
        let is_over = move || {
            left.try_update(Relaxed, Relaxed, |it| it.checked_sub(1))
                .is_err()
        };
        Watch::new(Bounds {
            cancellation: Some(CancellationToken::with_check(is_over)),
            ..Bounds::default()
        })
    }

    fn config(cases: u32) -> ProptestConfig {
        ProptestConfig {
            cases,
            failure_persistence: None,
            ..ProptestConfig::default()
        }
    }

    #[test]
    fn each_number_comes_once() {
        let size = prop_oneof![0..20_usize, NUMBERS_AT_ONCE..2 * NUMBERS_AT_ONCE];
        let terms = prop_oneof![1..200_u32, 1..1_000_000_u32];
        let nodes =
            (size, terms).prop_flat_map(|(size, terms)| (vec(1..=terms, size), Just(terms)));
        proptest!(config(50), |((nodes, terms) in nodes, looks in 1..2_000_usize)| {
            let terms = terms as usize;
            let nodes: Vec<_> = nodes.into_iter().filter_map(TermId::from_u32).collect();
            let expected = Vec::from_iter(BTreeSet::from_iter(nodes.iter().copied()));
            let mut all = nodes.clone();
            once(&mut all, terms, &watch(usize::MAX));
            prop_assert_eq!(&all, &expected);

            let watch = watch(looks);
            let mut some = nodes;
            once(&mut some, terms, &watch);
            prop_assert!(some.is_sorted_by(|a, b| a < b));
            prop_assert!(watch.over() || some == expected);
        });
    }

    #[test]
    fn it_is_the_order_of_the_standard_library() {
        let size = prop_oneof![0..20_usize, 0..20_000_usize];
        let items = (size, 1..5_000_u32).prop_flat_map(|(size, below)| vec(0..below, size));
        proptest!(config(200), |(items in items, looks in 0..2_000_usize)| {
            let items: Vec<_> = items.into_iter().zip(0..).collect();
            let order = |a: &(u32, usize), b: &(u32, usize)| a.0.cmp(&b.0);
            let mut expected = items.clone();
            expected.sort_by(order);
            let mut sorted = items.clone();
            sort(&mut sorted, order, &watch(usize::MAX));
            prop_assert_eq!(&sorted, &expected);

            // All are there after a stop too.
            let watch = watch(looks);
            let mut some = items;
            sort(&mut some, order, &watch);
            if !watch.over() {
                prop_assert_eq!(&some, &expected);
            }
            some.sort_unstable();
            expected.sort_unstable();
            prop_assert_eq!(some, expected);
        });
    }
}
