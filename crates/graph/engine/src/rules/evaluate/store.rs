use std::collections::HashMap;
use std::ops::Range;

use super::terms::Id;

pub(super) type RowId = u32;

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

const NO_ROW: RowId = RowId::MAX;
const NO_RULE: u32 = u32::MAX;

#[derive(Clone, Debug)]
struct Row {
    triple: [Id; 3],
    held: bool,
    working: bool,
    /// A withdrawn row keeps its number until the store is packed.
    alive: bool,
    /// The rule of the kept proof, and where its premises are in `Store::premises`.
    rule: u32,
    start: u32,
    len: u32,
}

impl Row {
    /// Whether the kept proof has its premise at this position.
    fn uses(&self, at: u32) -> bool {
        self.rule != NO_RULE && (self.start..self.start + self.len).contains(&at)
    }
}

/// The held and derived statements, numbered in the order they were found. A derived statement that
/// is not held was found after every premise of its kept proof, so proofs never run in a circle.
#[derive(Clone, Debug, Default)]
pub(super) struct Store {
    rows: Vec<Row>,
    ids: HashMap<[Id; 3], RowId>,
    premises: Vec<RowId>,
    predicates: HashMap<Id, Predicate>,
    predicate_subject: Chains<[Id; 2]>,
    predicate_object: Chains<[Id; 2]>,
    subject: Chains<Id>,
    object: Chains<Id>,
    /// Built at the first edit; a store that is never edited does without.
    readers: Option<Readers>,
    withdrawn: usize,
    last_held: Option<RowId>,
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

#[derive(Clone, Debug, Default)]
struct Predicate {
    rows: Vec<RowId>,
    subjects: usize,
    objects: usize,
}

/// Rows that share a key, linked in ascending order without an allocation per key.
#[derive(Clone, Debug)]
struct Chains<K> {
    ends: HashMap<K, Ends>,
    next: Vec<RowId>,
}

#[derive(Clone, Copy, Debug)]
struct Ends {
    first: RowId,
    last: RowId,
    len: u32,
}

impl<K> Default for Chains<K> {
    fn default() -> Self {
        Self {
            ends: HashMap::new(),
            next: Vec::new(),
        }
    }
}

impl<K: Eq + std::hash::Hash> Chains<K> {
    /// Whether `key` is new.
    fn push(&mut self, key: K, row: RowId) -> bool {
        self.next.push(NO_ROW);
        match self.ends.entry(key) {
            std::collections::hash_map::Entry::Occupied(mut ends) => {
                let ends = ends.get_mut();
                self.next[ends.last as usize] = row;
                ends.last = row;
                ends.len += 1;
                false
            },
            std::collections::hash_map::Entry::Vacant(slot) => {
                slot.insert(Ends {
                    first: row,
                    last: row,
                    len: 1,
                });
                true
            },
        }
    }

    fn len(&self, key: &K) -> usize {
        self.ends.get(key).map_or(0, |ends| ends.len as usize)
    }

    fn rows(&self, key: &K) -> Rows<'_> {
        Rows::Chain {
            row: self.ends.get(key).map_or(NO_ROW, |ends| ends.first),
            next: &self.next,
        }
    }
}

enum Rows<'a> {
    One(Option<RowId>),
    Range(Range<RowId>),
    List(std::slice::Iter<'a, RowId>),
    Chain { row: RowId, next: &'a [RowId] },
}

impl Iterator for Rows<'_> {
    type Item = RowId;

    fn next(&mut self) -> Option<RowId> {
        match self {
            Self::One(row) => row.take(),
            Self::Range(rows) => rows.next(),
            Self::List(rows) => rows.next().copied(),
            Self::Chain { row, next } => {
                let found = *row;
                if found == NO_ROW {
                    return None;
                }
                *row = next[found as usize];
                Some(found)
            },
        }
    }
}

/// Which statements a pattern may match.
#[derive(Clone, Debug)]
pub(super) struct Reach {
    pub rows: Range<RowId>,
    pub ground: bool,
    pub working: bool,
}

impl Store {
    pub fn end(&self) -> RowId {
        let end = RowId::try_from(self.rows.len()).unwrap_or(RowId::MAX);
        assert!(end < GROUND, "fewer than 2^31 statements");
        end
    }

    pub fn row(&self, triple: &[Id; 3]) -> Option<RowId> {
        self.ids.get(triple).copied()
    }

    pub fn triple(&self, row: RowId) -> [Id; 3] {
        self.rows[row as usize].triple
    }

    pub fn is_held(&self, row: RowId) -> bool {
        self.rows[row as usize].held
    }

    pub fn is_working(&self, row: RowId) -> bool {
        self.rows[row as usize].working
    }

    /// The rule and immediate premises of the one proof this row keeps.
    pub fn proof(&self, row: RowId) -> Option<(usize, &[RowId])> {
        let row = &self.rows[row as usize];
        (row.rule != NO_RULE).then(|| {
            let start = row.start as usize;
            (
                row.rule as usize,
                &self.premises[start..start + row.len as usize],
            )
        })
    }

    pub fn hold(&mut self, triple: [Id; 3]) -> RowId {
        let row = self
            .row(&triple)
            .unwrap_or_else(|| self.insert(triple, false));
        self.rows[row as usize].held = true;
        self.last_held = self.last_held.max(Some(row));
        row
    }

    /// Whether any row from `from` on was held when it was added.
    pub fn held_since(&self, from: RowId) -> bool {
        self.last_held.is_some_and(|last| last >= from)
    }

    /// Rows still in use, in the order they were found.
    pub fn alive(&self) -> impl Iterator<Item = RowId> + '_ {
        (0..self.end()).filter(|&row| self.rows[row as usize].alive)
    }

    /// Follows kept proofs from premise to conclusion from now on.
    pub fn track_readers(&mut self) {
        if self.readers.is_some() {
            return;
        }
        let mut readers = Readers {
            first: vec![NO_ROW; self.rows.len()],
            ..Readers::default()
        };
        let mut owners = vec![NO_ROW; self.premises.len()];
        for (id, row) in (0..).zip(&self.rows) {
            if row.rule != NO_RULE {
                owners[row.start as usize..][..row.len as usize].fill(id);
            }
        }
        for (&owner, premise) in owners.iter().zip(&self.premises) {
            readers.add(owner, std::slice::from_ref(premise));
        }
        self.readers = Some(readers);
    }

    /// The rows whose kept proof uses `row`.
    pub fn readers(&self, row: RowId) -> Vec<RowId> {
        let readers = self.readers.as_ref().expect("readers are tracked");
        let mut found = Vec::new();
        let mut at = readers.first[row as usize];
        while at != NO_ROW {
            let owner = readers.owner[at as usize];
            if owner != NO_ROW && self.rows[owner as usize].uses(at) {
                found.push(owner);
            }
            at = readers.next[at as usize];
        }
        found
    }

    pub fn withdraw(&mut self, row: RowId) {
        let gone = &mut self.rows[row as usize];
        gone.alive = false;
        gone.held = false;
        gone.rule = NO_RULE;
        self.ids.remove(&gone.triple);
        self.withdrawn += 1;
    }

    pub fn forget_proof(&mut self, row: RowId) {
        self.rows[row as usize].rule = NO_RULE;
    }

    /// Holds a statement that was only derived. It takes a new number, so rules see it as new, and
    /// the proofs that use it follow. A held premise ends a proof, so none of them can run in a circle.
    pub fn hold_derived(&mut self, row: RowId) -> RowId {
        let old = self.rows[row as usize].clone();
        self.withdraw(row);
        let id = self.insert(old.triple, old.working);
        let new = &mut self.rows[id as usize];
        (new.held, new.rule, new.start, new.len) = (true, old.rule, old.start, old.len);
        self.last_held = Some(id);
        if let Some(readers) = &mut self.readers {
            if old.rule != NO_RULE {
                readers.owner[old.start as usize..][..old.len as usize].fill(id);
            }
            let mut at = std::mem::replace(&mut readers.first[row as usize], NO_ROW);
            readers.first[id as usize] = at;
            while at != NO_ROW {
                self.premises[at as usize] = id;
                at = readers.next[at as usize];
            }
        }
        id
    }

    /// Drops withdrawn rows once they outnumber the others. Returns each row's new number.
    pub fn pack(&mut self) -> Option<HashMap<RowId, RowId>> {
        if self.withdrawn < 1024 || self.withdrawn * 2 < self.rows.len() {
            return None;
        }
        let numbers: HashMap<_, _> = self.alive().zip(0..).collect();
        let mut packed = Self::default();
        for row in self.alive() {
            let old = &self.rows[row as usize];
            let id = packed.insert(old.triple, old.working);
            packed.rows[id as usize].held = old.held;
            if old.held {
                packed.last_held = Some(id);
            }
        }
        for row in self.alive() {
            if let Some((rule, premises)) = self.proof(row) {
                let premises: Vec<_> = premises
                    .iter()
                    .map(|premise| Premise::new(numbers[premise], false))
                    .collect();
                packed.derive(self.triple(row), self.is_working(row), rule, &premises);
            }
        }
        packed.track_readers();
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
        let (id, new) = match self.row(&triple) {
            Some(row) => (row, false),
            None => (self.insert(triple, working), true),
        };
        let start = u32::try_from(self.premises.len()).expect("fewer than 2^32 premises");
        let row = &mut self.rows[id as usize];
        if row.rule == NO_RULE {
            row.rule = u32::try_from(rule).expect("the rule count is limited");
            row.start = start;
            row.len = u32::try_from(premises.len()).expect("fewer than 2^32 premises");
            self.premises
                .extend(premises.iter().map(|premise| premise.row()));
            if let Some(readers) = &mut self.readers {
                readers.add(id, &self.premises[start as usize..]);
            }
        }
        new
    }

    fn insert(&mut self, triple: [Id; 3], working: bool) -> RowId {
        let id = self.end();
        let [subject, predicate, object] = triple;
        let entry = self.predicates.entry(predicate).or_default();
        entry.rows.push(id);
        entry.subjects += usize::from(self.predicate_subject.push([predicate, subject], id));
        entry.objects += usize::from(self.predicate_object.push([predicate, object], id));
        self.subject.push(subject, id);
        self.object.push(object, id);
        self.ids.insert(triple, id);
        if let Some(readers) = &mut self.readers {
            readers.first.push(NO_ROW);
        }
        self.rows.push(Row {
            triple,
            held: false,
            working,
            alive: true,
            rule: NO_RULE,
            start: 0,
            len: 0,
        });
        id
    }

    pub fn matching(
        &self,
        [subject, predicate, object]: [Option<Id>; 3],
        reach: &Reach,
    ) -> impl Iterator<Item = RowId> + '_ {
        let rows = match (predicate, subject, object) {
            (Some(p), Some(s), Some(o)) => Rows::One(self.row(&[s, p, o])),
            (Some(p), Some(s), None) => self.predicate_subject.rows(&[p, s]),
            (Some(p), None, Some(o)) => self.predicate_object.rows(&[p, o]),
            (Some(p), None, None) => self.predicates.get(&p).map_or(Rows::One(None), |entry| {
                let first = entry.rows.partition_point(|&row| row < reach.rows.start);
                Rows::List(entry.rows[first..].iter())
            }),
            (None, Some(s), Some(o)) if self.object.len(&o) < self.subject.len(&s) => {
                self.object.rows(&o)
            },
            (None, Some(s), _) => self.subject.rows(&s),
            (None, None, Some(o)) => self.object.rows(&o),
            (None, None, None) => Rows::Range(reach.rows.clone()),
        };
        let Reach {
            rows: range,
            ground,
            working,
        } = reach.clone();
        rows.skip_while(move |&row| row < range.start)
            .take_while(move |&row| row < range.end)
            .filter(move |&row| {
                let row = &self.rows[row as usize];
                row.alive && (!ground || row.held) && (working || !row.working)
            })
    }

    /// How many rows a pattern is likely to match, with `Known::Later` for a position an earlier
    /// pattern will have filled.
    pub fn estimate(&self, [subject, predicate, object]: [Known; 3], from: RowId) -> f64 {
        let total = f64::from(self.end() - from);
        let known = |part: Known| part != Known::Open;
        let share = |rows: usize, keys: usize| rows as f64 / keys.max(1) as f64;
        if let Known::Is(p) = predicate {
            let Some(entry) = self.predicates.get(&p) else {
                return 0.0;
            };
            let rows = entry.rows.len() - entry.rows.partition_point(|&row| row < from);
            let by_subject = match subject {
                Known::Is(s) => self.predicate_subject.len(&[p, s]) as f64,
                Known::Later => share(entry.rows.len(), entry.subjects),
                Known::Open => f64::INFINITY,
            };
            let by_object = match object {
                Known::Is(o) => self.predicate_object.len(&[p, o]) as f64,
                Known::Later => share(entry.rows.len(), entry.objects),
                Known::Open => f64::INFINITY,
            };
            let both = if known(subject) && known(object) {
                1.0
            } else {
                f64::INFINITY
            };
            return by_subject.min(by_object).min(both).min(rows as f64);
        }
        let by = |part: Known, chains: &Chains<Id>| match part {
            Known::Is(id) => chains.len(&id) as f64,
            Known::Later => share(self.rows.len(), chains.ends.len()),
            Known::Open => f64::INFINITY,
        };
        let by_predicate = if known(predicate) {
            share(self.rows.len(), self.predicates.len())
        } else {
            f64::INFINITY
        };
        by(subject, &self.subject)
            .min(by(object, &self.object))
            .min(by_predicate)
            .min(total)
    }

    /// Whether rows from `from` on could match a pattern with this predicate.
    pub fn has_since(&self, predicate: Option<Id>, from: RowId) -> bool {
        match predicate {
            Some(predicate) => self
                .predicates
                .get(&predicate)
                .and_then(|entry| entry.rows.last())
                .is_some_and(|&last| last >= from),
            None => self.end() > from,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Known {
    Is(Id),
    Later,
    Open,
}
