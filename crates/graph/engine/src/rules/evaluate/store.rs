use std::sync::atomic::{AtomicBool, Ordering};

use super::index::{ALIVE, HELD, Index, NONE, RULE, Row, WORKING};
pub(super) use super::index::{Known, Reach, RowId, Rows};
use super::terms::{Id, IdMap};
use crate::cores;

/// A row a rule matched, and whether the rule read it from the held graph alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) struct Premise(u32);

const GROUND: u32 = 1 << 31;

impl Premise {
    pub fn new(row: RowId, ground: bool) -> Self {
        Self(row | if ground { GROUND } else { 0 })
    }

    pub fn row(self) -> RowId {
        self.0 & !GROUND
    }

    /// The premise is the held statement itself, not another way to derive it.
    pub fn ground(self) -> bool {
        self.0 & GROUND != 0
    }
}

/// The held and derived statements, numbered in the order they were found. A derived statement that
/// is not held was found after every premise of its kept proof, so proofs never run in a circle.
#[derive(Clone, Debug, Default)]
pub(super) struct Store {
    index: Index,
    /// Where the premises of each row's kept proof are.
    proofs: Vec<Proof>,
    premises: Vec<RowId>,
    /// Built at the first edit; a store that is never edited does without.
    readers: Option<Readers>,
    withdrawn: usize,
    last_held: Option<RowId>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Proof {
    start: u32,
    len: u32,
}

/// Which kept proofs use a row: for each row a chain through the positions in `Store::premises`.
#[derive(Clone, Debug, Default)]
struct Readers {
    first: Vec<u32>,
    next: Vec<u32>,
    owner: Vec<RowId>,
}

impl Readers {
    fn add(&mut self, owner: RowId, premises: &[RowId]) {
        for &premise in premises {
            let at = u32::try_from(self.next.len()).expect("fewer than 2^32 premises");
            let first = &mut self.first[premise as usize];
            self.next.push(*first);
            self.owner.push(owner);
            *first = at;
        }
    }
}

/// Statements that one rule found, each once, in order.
#[derive(Debug, Default)]
pub(super) struct Finds {
    pub triples: Vec<[Id; 3]>,
    /// The rows that they have, or `NONE` for new statements.
    pub rows: Vec<RowId>,
    /// The rows that each was found from, as many for each.
    pub premises: Vec<Premise>,
}

impl Store {
    pub fn end(&self) -> RowId {
        self.index.end()
    }

    pub fn row(&self, triple: &[Id; 3]) -> Option<RowId> {
        self.index.find(self.index.hash(*triple), *triple)
    }

    pub fn index(&self) -> &Index {
        &self.index
    }

    pub fn triple(&self, row: RowId) -> [Id; 3] {
        self.index.rows[row as usize].triple
    }

    fn is(&self, row: RowId, state: u32) -> bool {
        self.index.rows[row as usize].state & state != 0
    }

    pub fn is_held(&self, row: RowId) -> bool {
        self.is(row, HELD)
    }

    pub fn is_working(&self, row: RowId) -> bool {
        self.is(row, WORKING)
    }

    pub fn is_alive(&self, row: RowId) -> bool {
        self.is(row, ALIVE)
    }

    /// Whether a proof is kept for this row.
    pub fn is_proven(&self, row: RowId) -> bool {
        self.index.rows[row as usize].state >= RULE
    }

    /// The rule and immediate premises of the one proof this row keeps.
    pub fn proof(&self, row: RowId) -> Option<(usize, &[RowId])> {
        let rule = (self.index.rows[row as usize].state / RULE).checked_sub(1)?;
        let Proof { start, len } = self.proofs[row as usize];
        Some((
            rule as usize,
            &self.premises[start as usize..][..len as usize],
        ))
    }

    /// Holds the first statements, each once.
    pub fn fill(&mut self, triples: impl Iterator<Item = [Id; 3]>) {
        let state = ALIVE | HELD;
        let rows: Vec<_> = triples.map(|triple| Row { triple, state }).collect();
        assert!(rows.len() < GROUND as usize, "fewer than 2^31 statements");
        self.proofs = vec![Proof::default(); rows.len()];
        self.index.rows = rows;
        self.index.enter(0);
        self.last_held = self.end().checked_sub(1);
    }

    pub fn hold(&mut self, triple: [Id; 3]) -> RowId {
        let row = self
            .row(&triple)
            .unwrap_or_else(|| self.insert(triple, false));
        self.index.rows[row as usize].state |= HELD;
        self.last_held = self.last_held.max(Some(row));
        row
    }

    /// Whether any row from `from` on was held when it was added.
    pub fn held_since(&self, from: RowId) -> bool {
        self.last_held.is_some_and(|last| last >= from)
    }

    /// Rows still in use, in the order they were found.
    pub fn alive(&self) -> impl Iterator<Item = RowId> + '_ {
        (0..self.end()).filter(|&row| self.is_alive(row))
    }

    /// Follows kept proofs from premise to conclusion from now on. Edits also look for the statements with a term,
    /// if rules read statements with `any` predicate.
    pub fn track_readers(&mut self, any: bool) {
        if self.readers.is_some() {
            return;
        }
        let chain = || {
            if any {
                self.index.chain_all();
            }
        };
        let (readers, ()) = cores::both(|| self.find_readers(), chain);
        self.readers = Some(readers);
    }

    fn find_readers(&self) -> Readers {
        let mut readers = Readers {
            first: vec![NONE; self.proofs.len()],
            ..Readers::default()
        };
        let mut owners = vec![NONE; self.premises.len()];
        for row in (0..self.end()).filter(|&row| self.is_proven(row)) {
            let Proof { start, len } = self.proofs[row as usize];
            owners[start as usize..][..len as usize].fill(row);
        }
        for (&owner, premise) in owners.iter().zip(&self.premises) {
            readers.add(owner, std::slice::from_ref(premise));
        }
        readers
    }

    /// Fills `found` with the rows whose kept proof uses `row`.
    pub fn readers(&self, row: RowId, found: &mut Vec<RowId>) {
        found.clear();
        let readers = self.readers.as_ref().expect("readers are tracked");
        let mut at = readers.first[row as usize];
        while at != NONE {
            let owner = readers.owner[at as usize];
            if owner != NONE && self.is_proven(owner) {
                let Proof { start, len } = self.proofs[owner as usize];
                if (start..start + len).contains(&at) {
                    found.push(owner);
                }
            }
            at = readers.next[at as usize];
        }
    }

    pub fn withdraw(&mut self, row: RowId) {
        self.index.remove(row);
        self.index.rows[row as usize].state &= WORKING;
        self.withdrawn += 1;
    }

    pub fn forget_proof(&mut self, row: RowId) {
        self.index.rows[row as usize].state %= RULE;
    }

    /// Holds a statement that was only derived. It takes a new number, so rules see it as new, and
    /// the proofs that use it follow. A held premise ends a proof, so none of them can run in a circle.
    pub fn hold_derived(&mut self, row: RowId) -> RowId {
        let old = self.index.rows[row as usize];
        let proof = self.proofs[row as usize];
        self.withdraw(row);
        let id = self.insert(old.triple, old.state & WORKING != 0);
        self.index.rows[id as usize].state = old.state | HELD;
        self.proofs[id as usize] = proof;
        self.last_held = Some(id);
        if let Some(readers) = &mut self.readers {
            if old.state >= RULE {
                readers.owner[proof.start as usize..][..proof.len as usize].fill(id);
            }
            let mut at = std::mem::replace(&mut readers.first[row as usize], NONE);
            readers.first[id as usize] = at;
            while at != NONE {
                self.premises[at as usize] = id;
                at = readers.next[at as usize];
            }
        }
        id
    }

    /// Drops withdrawn rows once they outnumber the others. Returns each row's new number.
    pub fn pack(&mut self) -> Option<IdMap<RowId, RowId>> {
        if self.withdrawn < 1024 || self.withdrawn * 2 < self.index.rows.len() {
            return None;
        }
        let numbers: IdMap<_, _> = self.alive().zip(0..).collect();
        let mut packed = Self::default();
        for row in self.alive() {
            let id = packed.insert(self.triple(row), self.is_working(row));
            if self.is_held(row) {
                packed.index.rows[id as usize].state |= HELD;
                packed.last_held = Some(id);
            }
        }
        for row in self.alive() {
            if let Some((rule, premises)) = self.proof(row) {
                let premises = premises.iter().map(|premise| numbers[premise]);
                packed.prove(numbers[&row], rule, premises);
            }
        }
        packed.track_readers(false);
        *self = packed;
        Some(numbers)
    }

    /// Keeps the first proof of a statement. Whether the statement itself is new.
    pub fn derive(
        &mut self,
        triple: [Id; 3],
        working: bool,
        rule: usize,
        premises: &[Premise],
    ) -> bool {
        let known = self.row(&triple);
        let row = known.unwrap_or_else(|| self.insert(triple, working));
        if !self.is_proven(row) {
            self.prove(row, rule, premises.iter().map(|premise| premise.row()));
        }
        known.is_none()
    }

    /// Keeps the first proof of each statement that `rule` found. Whether any statement itself is new.
    pub fn derive_all(
        &mut self,
        rule: usize,
        finds: &[Finds],
        working: impl Fn([Id; 3]) -> bool,
    ) -> bool {
        let from = self.end();
        let by_part = self.index.repeated(finds);
        for (part, finds) in finds.iter().enumerate() {
            let each = finds.premises.len() / finds.triples.len().max(1);
            self.premises.reserve(finds.premises.len());
            for (at, (&triple, &row)) in finds.triples.iter().zip(&finds.rows).enumerate() {
                let known = row != NONE;
                let done = known && self.is_proven(row);
                let repeated = |part: &Vec<AtomicBool>| part[at].load(Ordering::Relaxed);
                if done || !known && by_part.get(part).is_some_and(repeated) {
                    continue;
                }
                let row = if known {
                    row
                } else {
                    self.push(triple, working(triple))
                };
                let premises = &finds.premises[at * each..][..each];
                self.prove(row, rule, premises.iter().map(|premise| premise.row()));
            }
        }
        self.index.enter(from);
        self.end() > from
    }

    fn prove(&mut self, row: RowId, rule: usize, premises: impl Iterator<Item = RowId>) {
        let start = self.premises.len();
        self.premises.extend(premises);
        let count = |count: usize| u32::try_from(count).expect("fewer than 2^32 premises");
        self.proofs[row as usize] = Proof {
            start: count(start),
            len: count(self.premises.len() - start),
        };
        let rule = u32::try_from(rule + 1).expect("the rule count is limited");
        self.index.rows[row as usize].state += rule * RULE;
        if let Some(readers) = &mut self.readers {
            readers.add(row, &self.premises[start..]);
        }
    }

    fn insert(&mut self, triple: [Id; 3], working: bool) -> RowId {
        let row = self.push(triple, working);
        self.index.enter(row);
        row
    }

    /// Adds a statement that nothing finds before it is entered.
    fn push(&mut self, triple: [Id; 3], working: bool) -> RowId {
        let row = self.end();
        assert!(row < GROUND - 1, "fewer than 2^31 statements");
        let state = ALIVE | if working { WORKING } else { 0 };
        self.proofs.push(Proof::default());
        if let Some(readers) = &mut self.readers {
            readers.first.push(NONE);
        }
        self.index.rows.push(Row { triple, state });
        row
    }

    /// The rows in reach that have these terms, in ascending order.
    pub fn matching<'a>(
        &'a self,
        terms: [Option<Id>; 3],
        reach: &'a Reach,
    ) -> impl Iterator<Item = RowId> + 'a {
        let has = move |row: RowId| {
            let own = self.triple(row).into_iter().zip(terms);
            own.into_iter()
                .all(|(own, term)| term.is_none_or(|term| own == term))
        };
        let rows = self.index.having(terms, &reach.rows);
        rows.take_while(|row| *row < reach.rows.end)
            .filter(move |&row| self.index.is_in(reach, row) && has(row))
    }
}
