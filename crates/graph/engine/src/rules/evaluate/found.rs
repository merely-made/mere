use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use hashbrown::HashTable;

use super::index::NONE;
use super::plan::{self, Plan};
use super::solve::{Outcome, Sink};
use super::store::{Finds, Premise, Store};
use super::terms::{Id, Terms};
use crate::cores;

/// How many more statements there may be. Cores take places before they need them, so that they rarely meet here.
#[derive(Debug)]
pub(super) struct Places {
    free: AtomicUsize,
    /// Whether one was missing.
    missing: AtomicBool,
}

impl Places {
    pub fn new(free: usize) -> Self {
        Self {
            free: AtomicUsize::new(free),
            missing: AtomicBool::new(false),
        }
    }

    /// Fewer at a time as they run out.
    fn get(&self) -> usize {
        let share = |free: usize| (free / 64).clamp(1, 1024).min(free);
        let taken = self
            .free
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |free| {
                Some(free - share(free))
            });
        share(taken.unwrap_or(0))
    }

    fn give_back(&self, places: usize) {
        self.free.fetch_add(places, Ordering::Relaxed);
    }

    pub fn was_missing(&self) -> bool {
        self.missing.load(Ordering::Relaxed)
    }
}

/// The statements that one rule finds and that nothing proves yet, with the rows that each was first found from.
pub(super) struct Found<'a> {
    from: Source<'a>,
    /// What was found before, each part without repetitions.
    parts: Vec<Finds>,
    now: Finds,
    /// The places of the statements in `now`.
    known: HashTable<u32>,
    /// The last statement that each head made. Rows with the same subject follow each other.
    last: Vec<[Id; 3]>,
    places: usize,
}

#[derive(Clone, Copy)]
pub(super) struct Source<'a> {
    pub plan: &'a Plan,
    pub store: &'a Store,
    pub terms: &'a Terms,
    pub places: &'a Places,
    /// Whether other cores may help.
    pub shared: bool,
}

impl<'a> Found<'a> {
    pub fn new(from: Source<'a>) -> Self {
        Self {
            from,
            parts: Vec::new(),
            now: Finds::default(),
            known: HashTable::new(),
            last: vec![[Id::MAX; 3]; from.plan.head.len()],
            places: 0,
        }
    }

    pub fn finish(mut self) -> Vec<Finds> {
        self.close();
        self.parts
    }

    fn close(&mut self) {
        self.from.places.give_back(std::mem::take(&mut self.places));
        self.known.clear();
        if !self.now.triples.is_empty() {
            self.parts.push(std::mem::take(&mut self.now));
        }
    }

    /// Whether there is a place for one more.
    fn place(&mut self) -> bool {
        if self.places == 0 {
            self.places = self.from.places.get();
        }
        match self.places.checked_sub(1) {
            Some(left) => self.places = left,
            None => self.from.places.missing.store(true, Ordering::Relaxed),
        }
        !self.from.places.was_missing()
    }
}

impl Sink for Found<'_> {
    fn take(&mut self, slots: &[Id], premises: &[Premise]) -> bool {
        let Source {
            plan, store, terms, ..
        } = self.from;
        let mut go_on = true;
        for (head, last) in plan.head.iter().zip(0..) {
            let Some(triple) = plan::head(head, terms, slots) else {
                continue;
            };
            if std::mem::replace(&mut self.last[last], triple) == triple {
                continue;
            }
            let hash = store.index().hash(triple);
            // Rules such as `?c rdfs:subClassOf ?c` make a statement of itself.
            let own = premises.last().map(|premise| premise.row());
            let own = own.filter(|&row| store.triple(row) == triple);
            let row = own.or_else(|| store.index().find(hash, triple));
            if row.is_some_and(|row| store.is_proven(row)) {
                continue;
            }
            let triples = &self.now.triples;
            let same = |&at: &u32| triples[at as usize] == triple;
            if self.known.find(hash, same).is_some() {
                continue;
            }
            let hash_of = |&at: &u32| store.index().hash(triples[at as usize]);
            self.known
                .insert_unique(hash, triples.len() as u32, hash_of);
            self.now.triples.push(triple);
            self.now.rows.push(row.unwrap_or(NONE));
            self.now.premises.extend_from_slice(premises);
            if row.is_none() {
                go_on &= self.place();
            }
        }
        go_on
    }

    fn shares(&self) -> bool {
        self.from.shared
    }

    fn share<P: Send>(
        &mut self,
        pieces: Vec<P>,
        solve: impl Fn(P, &mut Self) -> Outcome + Sync,
    ) -> Outcome {
        self.close();
        let from = self.from;
        let found = cores::each(pieces, |piece| {
            let mut found = Self::new(from);
            // One that begins after the places ran out has nothing to add.
            let outcome = if from.places.was_missing() {
                Ok(false)
            } else {
                solve(piece, &mut found)
            };
            (found.finish(), outcome)
        });
        let mut go_on = true;
        for (parts, outcome) in found {
            self.parts.extend(parts);
            go_on &= outcome?;
        }
        Ok(go_on)
    }
}

/// How many different statements there are that `store` does not have.
pub(super) fn count_new(parts: &[Finds], store: &Store) -> usize {
    let all = parts.iter().map(|part| part.rows.as_slice());
    let new = all.flatten().filter(|&&row| row == NONE).count();
    let repeated = store.index().repeated(parts);
    let repeated = repeated.iter().flatten();
    new - repeated.filter(|find| find.load(Ordering::Relaxed)).count()
}
