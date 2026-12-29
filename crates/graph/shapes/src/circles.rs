//! Shapes that lead back to themselves. A pair of a shape and a node that comes back to itself is taken for the first
//! verdict until more is known, and what has read that is checked again when it gets a later one.
//!
//! The pairs wait in lists and not in calls, so that a long way through the data needs no deep stack.

use std::collections::HashMap;
use std::marker::PhantomData;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

use mere::dataset::TermId;

use crate::watch::{Ticks, Watch};

/// What a check says about a shape and a node.
pub trait Verdict: Copy + Ord + 'static {
    /// All of them in order. A pair is taken for the first one at first, and can only get a later one.
    const ALL: &'static [Self];

    fn is_last(self) -> bool {
        Self::ALL.last() == Some(&self)
    }
}

/// What one thread does with a node and a shape.
pub trait Check<'a>: Sized {
    type Verdict: Verdict;

    fn circles(&mut self) -> &mut Circles<'a, Self::Verdict>;

    /// Checks a pair, with what [`Circles::known`] says about others.
    fn evaluate(&mut self, shape: usize, node: TermId) -> Self::Verdict;

    /// The answer of a check that can want to know more.
    fn settled<T>(&mut self, mut check: impl FnMut(&mut Self) -> T) -> T {
        loop {
            let answer = check(self);
            if self.circles().wanted.is_empty() {
                return answer;
            }
            settle(self);
            if self.circles().settled.watch.over() {
                return answer;
            }
        }
    }
}

/// A shape and a node.
type Pair = (u32, TermId);

/// The verdicts of this many terms for a shape are kept together. They take no memory before there is one.
const PAGE: usize = 1 << 12;

type Page = OnceLock<Box<[AtomicU8; PAGE]>>;

/// The verdicts that are known for good. All threads share them.
pub struct Settled<'a, V> {
    watch: &'a Watch,
    /// For each shape a place for each term.
    shapes: Vec<OnceLock<Vec<Page>>>,
    pages: usize,
    /// For the thread that goes on alone when the way is long.
    alone: Mutex<()>,
    descending: bool,
    verdicts: PhantomData<fn() -> V>,
}

impl<'a, V: Verdict> Settled<'a, V> {
    pub fn new(watch: &'a Watch, shapes: usize, terms: usize) -> Self {
        Self {
            watch,
            shapes: (0..shapes).map(|_| OnceLock::new()).collect(),
            pages: terms / PAGE + 1,
            alone: Mutex::new(()),
            descending: false,
            verdicts: PhantomData,
        }
    }

    /// Start at the greatest verdict and propagate only decreases.
    pub fn descending(mut self) -> Self {
        self.descending = true;
        self
    }

    fn initial(&self) -> V {
        if self.descending {
            V::ALL[V::ALL.len() - 1]
        } else {
            V::ALL[0]
        }
    }

    fn final_verdict(&self, value: V) -> bool {
        if self.descending {
            value == V::ALL[0]
        } else {
            value.is_last()
        }
    }

    fn get(&self, (shape, node): Pair) -> Option<V> {
        let node = node.as_u32() as usize;
        let page = self.shapes[shape as usize].get()?[node / PAGE].get()?;
        // Whoever sees a verdict also sees whether the check was over before it.
        let number = page[node % PAGE].load(Ordering::Acquire);
        V::ALL.get(usize::from(number).checked_sub(1)?).copied()
    }

    fn set(&self, (shape, node): Pair, verdict: V) {
        let node = node.as_u32() as usize;
        let pages = self.shapes[shape as usize].get_or_init(|| {
            self.watch.hold(self.pages * size_of::<Page>());
            (0..self.pages).map(|_| Page::new()).collect()
        });
        let page = pages[node / PAGE].get_or_init(|| {
            self.watch.hold(PAGE);
            Box::new([const { AtomicU8::new(0) }; PAGE])
        });
        let number = V::ALL.iter().position(|it| *it == verdict);
        let number = number.expect("all verdicts are there") as u8 + 1;
        page[node % PAGE].store(number, Ordering::Release);
    }
}

/// With more open pairs than this, only one thread goes on at a time, as the others would go the same way.
const DEEP: usize = 1 << 12;

/// The pairs that a thread is about to settle.
pub struct Circles<'a, V> {
    settled: &'a Settled<'a, V>,
    ticks: Ticks<'a>,
    open: HashMap<Pair, Open<V>>,
    readers: Lists,
    /// The pairs since the first open one, in the order in which they were begun.
    order: Vec<Pair>,
    /// The open pairs that the current check has read.
    read: Vec<Pair>,
    /// Those that it has to know before it has an answer.
    wanted: Vec<Pair>,
    /// For how many pairs memory is taken.
    held: usize,
}

/// How much a check has asked for by now that is not settled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Asked {
    read: usize,
    wanted: usize,
}

struct Open<V> {
    /// In `order`.
    place: usize,
    verdict: V,
    /// Whether it waits to be checked.
    due: bool,
    /// Those that have read the verdict.
    readers: List,
}

/// The place of its last pair, counted from 1. An empty one has 0.
type List = usize;

/// Lists of pairs in one piece of memory. After a stop it would take long to free one for each open pair.
#[derive(Default)]
struct Lists {
    /// Each with the list of those before it.
    pairs: Vec<(Pair, List)>,
    /// The places that no list has any more, as a list.
    free: List,
}

impl Lists {
    fn last(&self, list: List) -> Option<Pair> {
        Some(self.pairs[list.checked_sub(1)?].0)
    }

    fn push(&mut self, list: &mut List, pair: Pair) {
        let entry = (pair, *list);
        *list = self.free;
        match self.free.checked_sub(1) {
            Some(free) => self.free = std::mem::replace(&mut self.pairs[free], entry).1,
            None => {
                self.pairs.push(entry);
                *list = self.pairs.len();
            },
        }
    }

    fn pop(&mut self, list: &mut List) -> Option<Pair> {
        let (pair, before) = &mut self.pairs[list.checked_sub(1)?];
        self.free = std::mem::replace(list, std::mem::replace(before, self.free));
        Some(*pair)
    }

    /// Forgets all lists.
    fn clear(&mut self) {
        self.pairs.clear();
        self.free = 0;
    }
}

/// What there is to do until a pair is settled. The pairs that it leads to come first, each with its own.
#[derive(Default)]
struct Task {
    /// Where the pair is in `order`.
    place: usize,
    /// The first place that a pair from there on has read.
    read: usize,
    /// Where its part of the wanted pairs begins.
    wanted: usize,
    /// Where its part of the due pairs begins.
    due: usize,
    /// The next one of them.
    next: usize,
}

/// About what an open pair takes.
const fn bytes<V>() -> usize {
    2 * size_of::<(Pair, Open<V>)>() + size_of::<Task>() + 8 * size_of::<Pair>()
}

fn settle<'a, C: Check<'a>>(check: &mut C) {
    let circles = check.circles();
    let settled = circles.settled;
    let mut alone = None;
    let mut wanted = std::mem::take(&mut circles.wanted);
    let mut due: Vec<Pair> = Vec::new();
    let mut tasks = vec![Task::default()];
    while let Some(task) = tasks.last_mut() {
        let circles = check.circles();
        if !circles.ticks.tick() {
            return;
        }
        if wanted.len() > task.wanted {
            let pair = wanted.pop().expect("it is not empty");
            if settled.get(pair).is_some() || circles.open.contains_key(&pair) {
                continue;
            }
            let place = circles.begin(pair);
            let first = due.len();
            due.push(pair);
            tasks.push(Task {
                place,
                read: place,
                wanted: wanted.len(),
                due: first,
                next: first,
            });
            if place > DEEP && alone.is_none() {
                let lock = settled.alone.lock();
                alone = Some(lock.unwrap_or_else(PoisonError::into_inner));
            }
        } else if let Some(&pair) = due.get(task.next) {
            let verdict = check.evaluate(pair.0 as usize, pair.1);
            let circles = check.circles();
            if circles.wanted.is_empty() {
                task.next += 1;
                let read = circles.take_over(pair, verdict, &mut due);
                task.read = task.read.min(read);
            } else {
                circles.read.clear();
                wanted.append(&mut circles.wanted);
            }
        } else {
            let Task { place, read, .. } = *task;
            due.truncate(task.due);
            tasks.pop();
            match tasks.last_mut() {
                Some(before) if read < place => before.read = before.read.min(read),
                _ => circles.settle_from(place),
            }
        }
    }
}

impl<'a, V: Verdict> Circles<'a, V> {
    pub fn new(settled: &'a Settled<'a, V>) -> Self {
        Self {
            settled,
            ticks: Ticks::new(settled.watch),
            open: HashMap::new(),
            readers: Lists::default(),
            order: Vec::new(),
            read: Vec::new(),
            wanted: Vec::new(),
            held: 0,
        }
    }

    /// The verdict by now. A pair that nobody has looked at is wanted.
    pub fn known(&mut self, shape: usize, node: TermId) -> Option<V> {
        let pair = (shape as u32, node);
        if let Some(verdict) = self.settled.get(pair) {
            return Some(verdict);
        }
        if let Some(open) = self.open.get(&pair) {
            self.read.push(pair);
            return Some(open.verdict);
        }
        self.wanted.push(pair);
        None
    }

    /// Whether the current check has to know more before it has an answer.
    pub fn wants_more(&self) -> bool {
        !self.wanted.is_empty()
    }

    pub fn asked(&self) -> Asked {
        Asked {
            read: self.read.len(),
            wanted: self.wanted.len(),
        }
    }

    /// Takes back what the current check has asked for between two moments, if its answer does not depend on that.
    pub fn forget(&mut self, from: Asked, to: Asked) {
        self.read.drain(from.read..to.read);
        self.wanted.drain(from.wanted..to.wanted);
    }

    /// Takes back what the current check has wanted to know since a moment, as it has an answer without that.
    pub fn want_no_more(&mut self, since: Asked) {
        self.wanted.truncate(since.wanted);
    }

    fn begin(&mut self, pair: Pair) -> usize {
        let place = self.order.len();
        if place == self.held {
            let more = place.max(1 << 10);
            self.settled.watch.hold(more * bytes::<V>());
            self.held += more;
        }
        self.order.push(pair);
        let open = Open {
            place,
            verdict: self.settled.initial(),
            due: true,
            readers: 0,
        };
        self.open.insert(pair, open);
        place
    }

    /// Takes over what a check of an open pair has said. If that is a later verdict than the last time, those that have
    /// read it are due. Returns the first place that the check has read.
    fn take_over(&mut self, pair: Pair, verdict: V, due: &mut Vec<Pair>) -> usize {
        if self.settled.final_verdict(verdict) {
            // Whatever the others turn out to be, this one stays.
            self.read.clear();
        }
        let mut first = usize::MAX;
        for read in self.read.drain(..) {
            let open = self.open.get_mut(&read).expect("only open pairs are read");
            first = first.min(open.place);
            if self.readers.last(open.readers) != Some(pair) {
                self.readers.push(&mut open.readers, pair);
            }
        }
        let open = self.open.get_mut(&pair).expect("the pair is open");
        open.due = false;
        let advances = if self.settled.descending {
            verdict < open.verdict
        } else {
            verdict > open.verdict
        };
        if advances {
            open.verdict = verdict;
            let mut readers = std::mem::take(&mut open.readers);
            if self.settled.final_verdict(verdict) {
                // Before its readers are due, as it can be one of them.
                self.open.remove(&pair);
                self.settled.set(pair, verdict);
            }
            while let Some(reader) = self.readers.pop(&mut readers) {
                if let Some(open) = self.open.get_mut(&reader)
                    && !std::mem::replace(&mut open.due, true)
                {
                    due.push(reader);
                }
            }
        }
        first
    }

    /// Settles the open pairs from a place on, as none of them has read one before it.
    fn settle_from(&mut self, place: usize) {
        for pair in self.order.drain(place..) {
            if !self.ticks.tick() {
                return;
            }
            if let Some(mut open) = self.open.remove(&pair) {
                self.settled.set(pair, open.verdict);
                while place > 0 && self.readers.pop(&mut open.readers).is_some() {}
            }
        }
        if place == 0 {
            self.readers.clear();
        }
    }
}

impl<V> Drop for Circles<'_, V> {
    fn drop(&mut self) {
        self.settled.watch.give_back(self.held * bytes::<V>());
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn a_list_gives_what_it_got() {
        let config = ProptestConfig {
            cases: 200,
            failure_persistence: None,
            ..ProptestConfig::default()
        };
        // A list, and what it gets. Without that it gives something.
        let step = (0..4_usize, proptest::option::of(1..100_u32));
        proptest!(config, |(steps in proptest::collection::vec(step, 0..200))| {
            let mut lists = Lists::default();
            let mut ends = [0; 4];
            let mut expected = vec![Vec::new(); 4];
            let mut most = 0;
            for (list, node) in steps {
                if let Some(node) = node.and_then(TermId::from_u32) {
                    lists.push(&mut ends[list], (0, node));
                    expected[list].push((0, node));
                } else {
                    prop_assert_eq!(lists.pop(&mut ends[list]), expected[list].pop());
                }
                prop_assert_eq!(lists.last(ends[list]), expected[list].last().copied());
                most = most.max(expected.iter().map(Vec::len).sum());
                prop_assert_eq!(lists.pairs.len(), most);
            }
        });
    }
}
