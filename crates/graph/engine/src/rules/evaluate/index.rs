//! The statements of a run by number, and which of them have a given term.

use std::hash::BuildHasher;
use std::ops::Range;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use foldhash::fast::RandomState;
use hashbrown::HashTable;
use hashbrown::hash_table::Entry;

use super::store::Finds;
use super::terms::{Id, IdMap};
use crate::cores;

pub(super) type RowId = u32;
pub(super) const NONE: u32 = u32::MAX;

#[derive(Clone, Copy, Debug)]
pub(super) struct Row {
    pub triple: [Id; 3],
    /// The three below, and from `RULE` on the number of the rule whose proof is kept.
    pub state: u32,
}

pub(super) const HELD: u32 = 1;
pub(super) const WORKING: u32 = 2;
/// A withdrawn row keeps its number until the store is packed.
pub(super) const ALIVE: u32 = 4;
pub(super) const RULE: u32 = 8;

#[derive(Clone, Debug, Default)]
pub(super) struct Index {
    pub rows: Vec<Row>,
    ids: Ids,
    predicates: IdMap<Id, Predicate>,
    /// All rows by subject and by object.
    by: [OnceLock<Chains>; 2],
    /// The highest term in a row.
    highest: Id,
}

#[derive(Clone, Debug, Default)]
struct Predicate {
    rows: Vec<RowId>,
    /// These by subject and by object.
    by: [OnceLock<Chains>; 2],
}

/// Which term of a statement `by` is about.
const TERM: [usize; 2] = [0, 2];

/// The rows by their three terms, in parts that several cores can fill.
#[derive(Clone, Debug)]
struct Ids {
    parts: Vec<HashTable<RowId>>,
    hasher: RandomState,
}

/// It takes as long to look at so many rows as to find those that have a term.
const SHORT: usize = 4;

const PARTS: usize = 64;
/// How many rows are entered at a time, and how many of them one core takes.
const BLOCK: usize = if cfg!(test) { 20 } else { 1 << 20 };
const PIECE: usize = if cfg!(test) { 3 } else { 1 << 13 };
/// Fewer new rows than this are not worth another core.
const FEW: usize = PIECE * 2;

impl Default for Ids {
    fn default() -> Self {
        Self {
            parts: vec![HashTable::new(); PARTS],
            hasher: RandomState::default(),
        }
    }
}

/// The table itself looks at the first and the last bits.
fn part(hash: u64) -> usize {
    (hash >> 32) as usize % PARTS
}

impl Ids {
    fn hash(&self, [subject, predicate, object]: [Id; 3]) -> u64 {
        let [subject, predicate, object] = [subject, predicate, object].map(u128::from);
        self.hasher
            .hash_one(subject | predicate << 32 | object << 64)
    }

    fn find(&self, rows: &[Row], hash: u64, triple: [Id; 3]) -> Option<RowId> {
        let is = |&row: &RowId| rows[row as usize].triple == triple;
        self.parts[part(hash)].find(hash, is).copied()
    }

    fn remove(&mut self, rows: &[Row], row: RowId) {
        let hash = self.hash(rows[row as usize].triple);
        if let Ok(place) = self.parts[part(hash)].find_entry(hash, |&other| other == row) {
            place.remove();
        }
    }

    fn insert(&mut self, rows: &[Row], row: RowId) {
        let hash = self.hash(rows[row as usize].triple);
        let mut parts = std::mem::take(&mut self.parts);
        let hash_of = |&row: &RowId| self.hash(rows[row as usize].triple);
        parts[part(hash)].insert_unique(hash, row, hash_of);
        self.parts = parts;
    }

    fn extend(&mut self, rows: &[Row], mut new: Range<RowId>) {
        if new.len() < FEW {
            new.for_each(|row| self.insert(rows, row));
            return;
        }
        let mut parts = std::mem::take(&mut self.parts);
        let hash_of = |&row: &RowId| self.hash(rows[row as usize].triple);
        let share = new.len() / PARTS;
        while !new.is_empty() {
            let end = new.end.min(new.start + BLOCK as RowId);
            let pieces = cut(new.start..end, PIECE);
            let hashed = cores::each(pieces, |piece| {
                let mut hashed = vec![Vec::with_capacity(piece.len() / PARTS * 5 / 4 + 4); PARTS];
                for row in piece {
                    let hash = hash_of(&row);
                    hashed[part(hash)].push((hash, row));
                }
                hashed
            });
            cores::each(parts.iter_mut().enumerate().collect(), |(part, table)| {
                if new.len() > BLOCK {
                    table.reserve(share + share / 16, hash_of);
                }
                for hashed in &hashed {
                    for &(hash, row) in &hashed[part] {
                        table.insert_unique(hash, row, hash_of);
                    }
                }
            });
            new.start = end;
        }
        self.parts = parts;
    }
}

/// The chains that something asked for, and which side each is about.
fn made(by: &mut [OnceLock<Chains>; 2]) -> impl Iterator<Item = (&mut Chains, usize)> {
    let sides = by.iter_mut().zip(0..);
    sides.filter_map(|(chains, side)| Some((chains.get_mut()?, side)))
}

/// `rows` in pieces of `size`.
pub(super) fn cut(rows: Range<RowId>, size: usize) -> Vec<Range<RowId>> {
    let starts = rows.clone().step_by(size);
    let end = |start: RowId| rows.end.min(start.saturating_add(size as RowId));
    starts.map(|start| start..end(start)).collect()
}

/// The places of a list by one term of the statement there. Those with the same term are linked in ascending order.
#[derive(Clone, Debug)]
struct Chains {
    ends: Table,
    next: Vec<u32>,
    /// How many different terms there are.
    terms: usize,
}

#[derive(Clone, Copy, Debug, Default)]
struct Ends {
    first: u32,
    last: u32,
    len: u32,
}

#[derive(Clone, Debug)]
enum Table {
    Few(IdMap<Id, Ends>),
    /// By the number of the term, with a place for each number.
    Many(Vec<Ends>),
}

impl Chains {
    /// For a list of about this length, of terms up to `highest`.
    fn new(len: usize, highest: Id) -> Self {
        let ends = if len < highest as usize / 4 {
            Table::Few(IdMap::default())
        } else {
            Table::Many(vec![Ends::default(); highest as usize + 1])
        };
        Self {
            ends,
            next: Vec::with_capacity(len),
            terms: 0,
        }
    }

    /// Links what `list`, or all rows, have more than it knows.
    fn follow(&mut self, rows: &[Row], side: usize, list: Option<&[RowId]>) {
        let term = |row: &Row| row.triple[TERM[side]];
        let known = self.next.len();
        match list {
            Some(list) => {
                let new = list[known..].iter().map(|&row| &rows[row as usize]);
                new.for_each(|row| self.push(term(row)));
            },
            None => rows[known..].iter().for_each(|row| self.push(term(row))),
        }
    }

    fn push(&mut self, term: Id) {
        let place = self.next.len() as u32;
        self.next.push(NONE);
        let ends = match &mut self.ends {
            Table::Few(ends) => ends.entry(term).or_default(),
            Table::Many(ends) => {
                if ends.len() <= term as usize {
                    ends.resize(term as usize + 1, Ends::default());
                }
                &mut ends[term as usize]
            },
        };
        if ends.len == 0 {
            ends.first = place;
            self.terms += 1;
        } else {
            self.next[ends.last as usize] = place;
        }
        ends.last = place;
        ends.len += 1;
    }

    fn ends(&self, term: Id) -> Ends {
        let ends = match &self.ends {
            Table::Few(ends) => ends.get(&term),
            Table::Many(ends) => ends.get(term as usize),
        };
        ends.copied().unwrap_or_default()
    }
}

/// Rows in ascending order.
#[derive(Clone)]
pub(super) enum Rows<'a> {
    One(Option<RowId>),
    Range(Range<RowId>),
    List(&'a [RowId]),
    Chain {
        /// The rows at the places of the chain, or all rows.
        list: Option<&'a [RowId]>,
        next: &'a [u32],
        place: u32,
        left: u32,
    },
}

impl Iterator for Rows<'_> {
    type Item = RowId;

    fn next(&mut self) -> Option<RowId> {
        match self {
            Self::One(row) => row.take(),
            Self::Range(rows) => rows.next(),
            Self::List(rows) => rows.split_off_first().copied(),
            Self::Chain {
                list,
                next,
                place,
                left,
            } => {
                *left = left.checked_sub(1)?;
                let at = std::mem::replace(place, next[*place as usize]);
                Some(list.map_or(at, |list| list[at as usize]))
            },
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let left = match self {
            Self::One(row) => usize::from(row.is_some()),
            Self::Range(rows) => rows.len(),
            Self::List(rows) => rows.len(),
            Self::Chain { left, .. } => *left as usize,
        };
        (left, Some(left))
    }
}

impl ExactSizeIterator for Rows<'_> {}

impl<'a> Rows<'a> {
    /// These rows in pieces of `size`. `list` keeps them if they were linked.
    pub fn cut<'b>(self, size: usize, list: &'b mut Vec<RowId>) -> Vec<Rows<'b>>
    where
        'a: 'b,
    {
        let rows = match self {
            Self::Range(rows) => return cut(rows, size).into_iter().map(Rows::Range).collect(),
            Self::List(rows) => rows,
            rows => {
                list.extend(rows);
                list
            },
        };
        rows.chunks(size).map(Rows::List).collect()
    }
}

/// Which statements a pattern may match.
#[derive(Clone, Debug)]
pub(super) struct Reach {
    pub rows: Range<RowId>,
    pub ground: bool,
    pub working: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Known {
    Is(Id),
    Later,
    Open,
}

impl Index {
    pub fn end(&self) -> RowId {
        self.rows.len() as RowId
    }

    pub fn hash(&self, triple: [Id; 3]) -> u64 {
        self.ids.hash(triple)
    }

    pub fn find(&self, hash: u64, triple: [Id; 3]) -> Option<RowId> {
        self.ids.find(&self.rows, hash, triple)
    }

    /// Lets a row be found no more by its three terms, but only by fewer.
    pub fn remove(&mut self, row: RowId) {
        self.ids.remove(&self.rows, row);
    }

    /// Lets the rows from `from` on be found by their terms. No two rows have the same three.
    pub fn enter(&mut self, from: RowId) {
        let (rows, new) = (&self.rows, from..self.rows.len() as RowId);
        self.ids.extend(rows, new.clone());
        let few = new.len() < FEW;
        for row in new {
            let triple = rows[row as usize].triple;
            self.highest = triple.into_iter().fold(self.highest, Id::max);
            let named = self.predicates.entry(triple[1]).or_default();
            named.rows.push(row);
            if few {
                for (chains, side) in made(&mut named.by).chain(made(&mut self.by)) {
                    chains.push(triple[TERM[side]]);
                }
            }
        }
        if few {
            return;
        }
        let all = made(&mut self.by).map(|(chains, side)| (chains, side, None));
        let named = self.predicates.values_mut().flat_map(|named| {
            let list = named.rows.as_slice();
            made(&mut named.by).map(move |(chains, side)| (chains, side, Some(list)))
        });
        cores::each(all.chain(named).collect(), |(chains, side, list)| {
            chains.follow(rows, side, list);
        });
    }

    /// Which of the new statements in each part of `finds` an earlier part has too.
    pub fn repeated(&self, finds: &[Finds]) -> Vec<Vec<AtomicBool>> {
        if finds.len() < 2 {
            return Vec::new();
        }
        let hashed = cores::each(finds.iter().collect(), |finds| {
            let mut hashed = vec![Vec::new(); PARTS];
            for (at, (&triple, &row)) in (0_u32..).zip(finds.triples.iter().zip(&finds.rows)) {
                if row == NONE {
                    let hash = self.hash(triple);
                    hashed[part(hash)].push((hash, at));
                }
            }
            hashed
        });
        let none = |finds: &Finds| finds.rows.iter().map(|_| AtomicBool::new(false)).collect();
        let repeated: Vec<Vec<_>> = finds.iter().map(none).collect();
        cores::each((0..PARTS).collect(), |part| {
            let triple = |&(finds_at, at): &(usize, u32)| finds[finds_at].triples[at as usize];
            let count = hashed.iter().map(|hashed| hashed[part].len()).sum();
            let mut known = HashTable::<(usize, u32)>::with_capacity(count);
            for (finds_at, hashed) in hashed.iter().enumerate() {
                for &(hash, at) in &hashed[part] {
                    let own = triple(&(finds_at, at));
                    let hash_of = |place: &_| self.hash(triple(place));
                    match known.entry(hash, |place| triple(place) == own, hash_of) {
                        Entry::Occupied(_) => {
                            repeated[finds_at][at as usize].store(true, Ordering::Relaxed);
                        },
                        Entry::Vacant(place) => {
                            place.insert((finds_at, at));
                        },
                    }
                }
            }
        });
        repeated
    }

    /// The rows of a predicate, or all, by subject or by object. This is made when something asks for it: most rule
    /// sets need it for few predicates.
    fn chains<'a>(&'a self, predicate: Option<&'a Predicate>, side: usize) -> &'a Chains {
        let (by, list) = match predicate {
            Some(predicate) => (&predicate.by, Some(predicate.rows.as_slice())),
            None => (&self.by, None),
        };
        by[side].get_or_init(|| {
            let len = list.map_or(self.rows.len(), <[_]>::len);
            let mut chains = Chains::new(len, self.highest);
            chains.follow(&self.rows, side, list);
            chains
        })
    }

    /// Makes what finds rows by subject or object alone.
    pub fn chain_all(&self) {
        cores::each(vec![0, 1], |side| {
            self.chains(None, side);
        });
    }

    /// Rows in ascending order, among which are all in `reach` that have these terms.
    pub fn having(
        &self,
        [subject, predicate, object]: [Option<Id>; 3],
        reach: &Range<RowId>,
    ) -> Rows<'_> {
        if let (Some(s), Some(p), Some(o)) = (subject, predicate, object) {
            return Rows::One(self.find(self.hash([s, p, o]), [s, p, o]));
        }
        let predicate = match predicate.map(|predicate| self.predicates.get(&predicate)) {
            Some(None) => return Rows::One(None),
            predicate => predicate.flatten(),
        };
        // All of them, whatever their subjects and objects are.
        let mut fewest = match predicate {
            Some(predicate) => {
                let rows = since(&predicate.rows, reach.start);
                Rows::List(&rows[..rows.len() - since(rows, reach.end).len()])
            },
            None => Rows::Range(reach.clone()),
        };
        for (side, term) in [(1, object), (0, subject)] {
            let Some(term) = term else { continue };
            if fewest.len() <= SHORT {
                break;
            }
            let chains = self.chains(predicate, side);
            let ends = chains.ends(term);
            if (ends.len as usize) < fewest.len() {
                fewest = Rows::Chain {
                    list: predicate.map(|predicate| predicate.rows.as_slice()),
                    next: &chains.next,
                    place: ends.first,
                    left: ends.len,
                };
            }
        }
        fewest
    }

    /// How many rows a pattern is likely to match, with `Known::Later` for a position an earlier pattern will have
    /// filled.
    pub fn estimate(&self, [subject, predicate, object]: [Known; 3], from: RowId) -> f64 {
        let share = |rows: usize, keys: usize| rows as f64 / keys.max(1) as f64;
        let (named, rows, fewest) = match predicate {
            Known::Is(id) => {
                let Some(named) = self.predicates.get(&id) else {
                    return 0.0;
                };
                let fewest = since(&named.rows, from).len() as f64;
                (Some(named), named.rows.len(), fewest)
            },
            Known::Later => {
                let rows = self.rows.len();
                let fewest = f64::from(self.end() - from);
                (None, rows, share(rows, self.predicates.len()).min(fewest))
            },
            Known::Open => (None, self.rows.len(), f64::from(self.end() - from)),
        };
        // With both known there is one at most.
        let both = named.is_some() && subject != Known::Open && object != Known::Open;
        let fewest = if both { fewest.min(1.0) } else { fewest };
        let by = |(side, term): (usize, Known)| match term {
            Known::Is(term) => f64::from(self.chains(named, side).ends(term).len),
            // A share is never below one.
            Known::Later if both => f64::INFINITY,
            Known::Later => share(rows, self.chains(named, side).terms),
            Known::Open => f64::INFINITY,
        };
        let sides = [subject, object].into_iter().enumerate();
        sides.map(by).fold(fewest, f64::min)
    }

    /// Whether rows from `from` on could match a pattern with this predicate.
    pub fn has_since(&self, predicate: Option<Id>, from: RowId) -> bool {
        match predicate {
            Some(predicate) => {
                let last = self
                    .predicates
                    .get(&predicate)
                    .and_then(|named| named.rows.last());
                last.is_some_and(|&last| last >= from)
            },
            None => self.end() > from,
        }
    }

    /// Whether a row is one that a pattern may match.
    pub fn is_in(&self, reach: &Reach, row: RowId) -> bool {
        let refused = if reach.working { 0 } else { WORKING };
        let needed = ALIVE | if reach.ground { HELD } else { 0 };
        reach.rows.contains(&row) && self.rows[row as usize].state & (needed | refused) == needed
    }
}

/// The rows of an ascending list from `from` on.
fn since(rows: &[RowId], from: RowId) -> &[RowId] {
    &rows[rows.partition_point(|&row| row < from)..]
}

#[cfg(test)]
#[path = "index_tests.rs"]
mod tests;
