//! Shapes that lead back to themselves. SHACL leaves open what they mean, and rudof reads them so: a node conforms if
//! that can be shown without taking it for granted. So a pair of a shape and a node that comes back to itself is taken
//! for a failing one at first, and what has read that is checked again when it turns out better.
//!
//! The pairs wait in lists and not in calls, so that a long way through the data needs no deep stack.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{OnceLock, PoisonError};

use mere::dataset::TermId;

use super::worker::Worker;
use super::{Quick, Verdict};
use crate::watch::Watch;

/// A shape and a node.
pub(super) type Pair = (u32, TermId);

/// The verdicts of one shape that are known for good, with a place for each term. All threads share them.
#[derive(Debug, Default)]
pub(super) struct Settled(OnceLock<Vec<AtomicU8>>);

impl Settled {
    fn get(&self, node: TermId) -> Option<Verdict> {
        // Whoever sees a verdict also sees whether the check was over before it.
        match self.0.get()?[node.as_u32() as usize].load(Ordering::Acquire) {
            0 => None,
            1 => Some(Verdict::Fails),
            2 => Some(Verdict::Noted),
            _ => Some(Verdict::Clean),
        }
    }

    fn set(&self, node: TermId, verdict: Verdict, quick: &Quick<'_>) {
        let verdicts = self.0.get_or_init(|| {
            let terms = quick.data.read.term_count() + 1;
            quick.watch.hold(terms);
            (0..terms).map(|_| AtomicU8::new(0)).collect()
        });
        verdicts[node.as_u32() as usize].store(verdict as u8 + 1, Ordering::Release);
    }
}

/// With more open pairs than this, only one thread goes on at a time, as the others would go the same way.
const DEEP: usize = 1 << 12;

/// The pairs that a thread is about to settle.
#[derive(Default)]
pub(super) struct Circles {
    open: HashMap<Pair, Open>,
    /// The pairs since the first open one, in the order in which they were begun.
    order: Vec<Pair>,
    /// The open pairs that the current check has read.
    pub(super) read: Vec<Pair>,
    /// Those that it has to know before it has an answer.
    pub(super) wanted: Vec<Pair>,
    /// For how many pairs memory is taken.
    held: usize,
}

struct Open {
    /// In `order`.
    place: usize,
    verdict: Verdict,
    /// Whether it waits to be checked.
    due: bool,
    /// Those that have read the verdict.
    readers: Vec<Pair>,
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
const BYTES: usize = 2 * size_of::<(Pair, Open)>() + size_of::<Task>() + 8 * size_of::<Pair>();

impl Worker<'_> {
    /// The answer of a check that can want to know more.
    pub(super) fn settled<T>(&mut self, mut check: impl FnMut(&mut Self) -> T) -> T {
        loop {
            let answer = check(self);
            if self.circles.wanted.is_empty() {
                return answer;
            }
            self.settle();
            if self.quick.watch.over() {
                return answer;
            }
        }
    }

    /// What is known by now. A pair that nobody has looked at is wanted.
    pub(super) fn known(&mut self, shape: usize, node: TermId) -> Verdict {
        if let Some(verdict) = self.quick.shapes[shape].settled.get(node) {
            return verdict;
        }
        let pair = (shape as u32, node);
        if let Some(open) = self.circles.open.get(&pair) {
            self.circles.read.push(pair);
            return open.verdict;
        }
        self.circles.wanted.push(pair);
        Verdict::Fails
    }

    fn settle(&mut self) {
        let quick = self.quick;
        let mut alone = None;
        let mut wanted = std::mem::take(&mut self.circles.wanted);
        let mut due: Vec<Pair> = Vec::new();
        let mut tasks = vec![Task::default()];
        while let Some(task) = tasks.last_mut() {
            if !self.ticks.tick() {
                return;
            }
            let circles = &mut self.circles;
            if wanted.len() > task.wanted {
                let pair = wanted.pop().expect("it is not empty");
                let settled = quick.shapes[pair.0 as usize].settled.get(pair.1);
                if settled.is_some() || circles.open.contains_key(&pair) {
                    continue;
                }
                let place = circles.begin(pair, quick.watch);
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
                    let lock = quick.alone.lock();
                    alone = Some(lock.unwrap_or_else(PoisonError::into_inner));
                }
            } else if let Some(&pair) = due.get(task.next) {
                let verdict = self.evaluate(pair.0 as usize, pair.1);
                let circles = &mut self.circles;
                if circles.wanted.is_empty() {
                    task.next += 1;
                    task.read = task
                        .read
                        .min(circles.take_over(pair, verdict, &mut due, quick));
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
                    _ => circles.settle_from(place, quick),
                }
            }
        }
    }
}

impl Circles {
    fn begin(&mut self, pair: Pair, watch: &Watch) -> usize {
        let place = self.order.len();
        if place == self.held {
            let more = place.max(1 << 10);
            watch.hold(more * BYTES);
            self.held += more;
        }
        self.order.push(pair);
        let open = Open {
            place,
            verdict: Verdict::Fails,
            due: true,
            readers: Vec::new(),
        };
        self.open.insert(pair, open);
        place
    }

    /// Takes over what a check of an open pair has said. If that is better than the last time, those that have read it
    /// are due. Returns the first place that the check has read.
    fn take_over(
        &mut self,
        pair: Pair,
        verdict: Verdict,
        due: &mut Vec<Pair>,
        quick: &Quick<'_>,
    ) -> usize {
        if verdict == Verdict::Clean {
            // Whatever else turns out better, this one stays.
            self.read.clear();
        }
        let mut first = usize::MAX;
        for read in self.read.drain(..) {
            let open = self.open.get_mut(&read).expect("only open pairs are read");
            first = first.min(open.place);
            if open.readers.last() != Some(&pair) {
                open.readers.push(pair);
            }
        }
        let open = self.open.get_mut(&pair).expect("the pair is open");
        open.due = false;
        if verdict > open.verdict {
            open.verdict = verdict;
            let readers = std::mem::take(&mut open.readers);
            if verdict == Verdict::Clean {
                // Before its readers are due, as it can be one of them.
                self.open.remove(&pair);
                let shape = &quick.shapes[pair.0 as usize];
                shape.settled.set(pair.1, verdict, quick);
            }
            for reader in readers {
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
    fn settle_from(&mut self, place: usize, quick: &Quick<'_>) {
        for pair in self.order.drain(place..) {
            if let Some(open) = self.open.remove(&pair) {
                let shape = &quick.shapes[pair.0 as usize];
                shape.settled.set(pair.1, open.verdict, quick);
            }
        }
    }

    /// The memory that is taken.
    pub(super) fn bytes(&self) -> usize {
        self.held * BYTES
    }
}
