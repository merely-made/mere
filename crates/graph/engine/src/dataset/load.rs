//! Loads texts of any length on every core, within limits, and stops when told to.
//!
//! The text comes in parts. Each core reads one and numbers its terms by itself. Then one of them gives the terms
//! the numbers that they get when a single core reads everything. What can't be cut, such as JSON-LD without a list of
//! nodes at its top, is read by one core.

use std::collections::HashSet;
use std::fmt;
use std::io::{self, Read};
use std::iter::Peekable;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use oxjsonld::JsonLdParser;
use oxrdf::{GraphName, Term, Triple};
use oxrdfxml::RdfXmlParser;
use quadstore::{Quad, QuadIndexBuilder, QuadMeta, TermId};
#[cfg(feature = "parallel")]
use rayon::{iter::ParallelBridge, join, prelude::*};

use super::{IndexedDataset, Terms, renumbered};
use crate::acquire::ingest::ContextCache;

mod failure;
mod pieces;
#[cfg(test)]
mod tests;

use failure::{Failure, SourcePosition as Place};
pub use failure::{SourcePosition, SyntaxError};
use pieces::{Piece, Pieces, one_core};

/// The bytes of text in a part, up to the end of a line or a statement.
const PART: usize = if cfg!(test) { 300 } else { 1 << 19 };
/// The statements in a part of a text that only one core can read.
const BATCH: usize = if cfg!(test) { 3 } else { 1 << 12 };
/// A core asks whether to stop after this many statements.
const PATIENCE: usize = if cfg!(test) { 2 } else { 1 << 10 };
/// The most bytes that a row takes while it is sorted.
const ROW: usize = 40;

/// What a load may take, who hears how far it is, and who can stop it.
#[derive(Clone, Copy, Default)]
pub struct LoadOptions<'a> {
    pub limits: LoadLimits,
    /// Asked every few milliseconds, by several threads. The load ends soon after the first yes.
    pub stop: Option<&'a (dyn Fn() -> bool + Sync)>,
    pub progress: Option<&'a (dyn Fn(Progress) + Sync)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LoadLimits {
    pub statements: Option<usize>,
    /// Bytes, while loading. What is loaded takes fewer.
    pub memory: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    Reading {
        bytes: u64,
        statements: usize,
    },
    /// Everything is read. What is left takes less time than that.
    Sorting {
        statements: usize,
    },
}

/// Why there is no dataset. One that was loaded before is still there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadError {
    /// It is over this limit.
    Refused(LoadLimits),
    /// It can't be read, or it is not in the format.
    Failed(String),
    Syntax(Box<SyntaxError>),
    Cancelled,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(LoadLimits {
                statements: Some(most),
                ..
            }) => write!(f, "there are more than {most} statements"),
            Self::Refused(LoadLimits { memory, .. }) => {
                write!(f, "it needs more than {} bytes", memory.unwrap_or_default())
            },
            Self::Syntax(error) => error.fmt(f),
            Self::Failed(reason) => f.write_str(reason),
            Self::Cancelled => f.write_str("the loading was cancelled"),
        }
    }
}

impl std::error::Error for LoadError {}

/// A load as it goes on.
pub(crate) struct Watch<'a> {
    options: LoadOptions<'a>,
    bytes: AtomicU64,
    columns: AtomicU64,
    stopped: AtomicBool,
}

impl<'a> Watch<'a> {
    pub(crate) fn new(options: LoadOptions<'a>) -> Self {
        Self {
            options,
            bytes: AtomicU64::new(0),
            columns: AtomicU64::new(0),
            stopped: AtomicBool::new(false),
        }
    }

    pub(crate) fn reader<R: Read>(&self, from: R) -> Watched<'_, R> {
        Watched { from, watch: self }
    }

    fn stopped(&self) -> bool {
        if !self.stopped.load(Relaxed) && self.options.stop.is_some_and(|stop| stop()) {
            self.stopped.store(true, Relaxed);
        }
        self.stopped.load(Relaxed)
    }

    /// An error if it was told to stop.
    fn go_on(&self) -> io::Result<()> {
        if self.stopped() {
            return Err(io::Error::other("the loading was cancelled"));
        }
        Ok(())
    }

    /// The text that may have to be read again has so many bytes.
    fn check(&self, statements: usize, terms: &Terms, again: usize) -> Result<(), LoadError> {
        let limits = self.options.limits;
        let memory = || {
            terms.memory_bytes() + statements * ROW + again + self.columns.load(Relaxed) as usize
        };
        if self.stopped() {
            return Err(LoadError::Cancelled);
        } else if limits.statements.is_some_and(|most| statements > most) {
            return Err(LoadError::Refused(LoadLimits {
                memory: None,
                ..limits
            }));
        } else if limits.memory.is_some_and(|most| memory() > most) {
            return Err(LoadError::Refused(LoadLimits {
                statements: None,
                ..limits
            }));
        }
        Ok(())
    }

    fn tell(&self, progress: Progress) {
        if let Some(tell) = self.options.progress {
            tell(progress);
        }
    }
}

pub(crate) struct Watched<'a, R> {
    from: R,
    watch: &'a Watch<'a>,
}

impl<R: Read> Read for Watched<'_, R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.watch.go_on()?;
        let count = self.from.read(buffer)?;
        self.watch.bytes.fetch_add(count as u64, Relaxed);
        Ok(count)
    }
}

/// What a core makes of a part of the text or of the statements.
#[derive(Default)]
struct Part {
    terms: Terms,
    rows: Vec<Quad>,
    /// The IRIs that `rdf:ID` gives. No two may be the same.
    ids: HashSet<oxstr::OxString>,
    /// Where the text ends, counted from its start.
    end: Place,
}

impl Part {
    /// A statement often has the subject and the graph of the last one.
    fn number(&mut self, quad: &oxrdf::Quad, last: Option<&(oxrdf::Quad, Quad)>) -> Quad {
        let mut id = |term: Term| self.terms.intern(term);
        let graph = match (&quad.graph_name, last) {
            (GraphName::DefaultGraph, _) => TermId::DEFAULT_GRAPH,
            (name, Some((quad, row))) if quad.graph_name == *name => row.graph,
            (GraphName::NamedNode(name), _) => id(name.clone().into()),
            (GraphName::BlankNode(name), _) => id(name.clone().into()),
        };
        let subject = match last {
            Some((last, row)) if last.subject == quad.subject => row.subject,
            _ => id(quad.subject.clone().into()),
        };
        Quad {
            subject,
            predicate: id(quad.predicate.clone().into()),
            object: id(quad.object.clone()),
            graph,
        }
    }

    /// Whether these are all statements. If not, it has the ones before the first mistake.
    fn read<E>(
        &mut self,
        statements: impl Iterator<Item = Result<oxrdf::Quad, E>>,
        watch: &Watch<'_>,
    ) -> bool {
        let mut last: Option<(oxrdf::Quad, Quad)> = None;
        for (at, quad) in statements.enumerate() {
            let Ok(quad) = quad else {
                return false;
            };
            let row = self.number(&quad, last.as_ref());
            self.rows.push(row);
            last = Some((quad, row));
            if at % PATIENCE == PATIENCE - 1 && watch.stopped() {
                return false;
            }
        }
        true
    }
}

/// What a core makes a part of.
trait Source: Send {
    /// Whether all of its statements are read. If not, the part has the ones before the first mistake.
    fn read(&mut self, part: &mut Part, watch: &Watch<'_>) -> bool;

    /// How many more bytes are kept, if it has to be read again when something after it can't be read.
    fn again(&self) -> Option<usize> {
        None
    }
}

pub(crate) fn in_default_graph(triple: Triple) -> oxrdf::Quad {
    triple.in_graph(GraphName::DefaultGraph)
}

/// Loads N-Triples, or N-Quads if there can be `graphs`.
pub(crate) fn load_lines(
    from: impl Read + Send,
    graphs: bool,
    watch: &Watch<'_>,
) -> Result<IndexedDataset, LoadError> {
    load_pieces(Pieces::of_lines(from, graphs, PART), watch)
}

/// Loads Turtle, or TriG if there can be `graphs`.
pub(crate) fn load_turtle(
    from: impl Read + Send,
    graphs: bool,
    base: Option<&str>,
    watch: &Watch<'_>,
) -> Result<IndexedDataset, LoadError> {
    let pieces = Pieces::of_statements(from, graphs, base, PART);
    let pieces = pieces.map_err(|error| LoadError::Failed(error.to_string()))?;
    load_pieces(pieces, watch)
}

pub(crate) fn load_rdfxml(
    from: impl Read + Send,
    base: Option<&str>,
    watch: &Watch<'_>,
) -> Result<IndexedDataset, LoadError> {
    let mut parser = RdfXmlParser::new();
    if let Some(base) = base {
        let based = parser.with_base_iri(base);
        parser = based.map_err(|error| LoadError::Failed(error.to_string()))?;
    }
    load_pieces(Pieces::of_elements(from, parser, PART), watch)
}

/// Loads JSON-LD, with the contexts that it can name.
pub(crate) fn load_jsonld(
    from: impl Read + Send,
    parser: JsonLdParser,
    contexts: ContextCache,
    watch: &Watch<'_>,
) -> Result<IndexedDataset, LoadError> {
    load_pieces(Pieces::of_items(from, parser, contexts, PART), watch)
}

fn load_pieces(
    pieces: Pieces<impl Read + Send>,
    watch: &Watch<'_>,
) -> Result<IndexedDataset, LoadError> {
    let mut loaded = Loaded::default();
    let mut pieces = pieces.peekable();
    let left = loaded.add_pieces(&mut pieces, watch)?;
    if !left.is_empty() {
        // What a reader says about a mistake can depend on all that follows. So one core reads on from here
        let ids = std::mem::take(&mut loaded.ids);
        let pieces = left.into_iter().chain(pieces);
        loaded.add_statements(one_core(pieces, ids, watch), watch)?;
    }
    loaded.finished(watch)
}

/// Loads what a parser gives. One core at a time runs it, and the others number the terms.
#[cfg(test)]
fn load_statements<E: Into<Failure>>(
    statements: impl Iterator<Item = Result<oxrdf::Quad, E>> + Send,
    watch: &Watch<'_>,
) -> Result<IndexedDataset, LoadError> {
    let failed = Into::into;
    let mut loaded = Loaded::default();
    loaded.add_statements(statements.map(|quad| quad.map_err(failed)), watch)?;
    loaded.finished(watch)
}

struct Batches<I>(I);

/// Statements up to a mistake.
struct Batch {
    quads: Vec<oxrdf::Quad>,
    failure: Option<Failure>,
}

impl Source for Batch {
    fn read(&mut self, part: &mut Part, watch: &Watch<'_>) -> bool {
        let quads = std::mem::take(&mut self.quads).into_iter();
        part.read(quads.map(Ok::<_, Failure>), watch) && self.failure.is_none()
    }
}

impl<I: Iterator<Item = Result<oxrdf::Quad, Failure>>> Iterator for Batches<I> {
    type Item = Batch;

    fn next(&mut self) -> Option<Batch> {
        let mut failure = None;
        let statements = self.0.by_ref().take(BATCH);
        let quads = statements.map_while(|quad| quad.map_err(|error| failure = Some(error)).ok());
        let quads: Vec<_> = quads.collect();
        (!quads.is_empty() || failure.is_some()).then_some(Batch { quads, failure })
    }
}

/// Reads a few parts for each core, in order.
#[cfg(feature = "parallel")]
fn next_round<P: Send, T: Send>(
    parts: &mut Peekable<impl Iterator<Item = P> + Send>,
    read: &(impl Fn(P) -> T + Sync),
) -> Vec<T> {
    let Some(first) = parts.next() else {
        return Vec::new();
    };
    if parts.peek().is_none() {
        return vec![read(first)];
    }
    let more = parts.by_ref().take(2 * rayon::current_num_threads());
    let round = std::iter::once(first).chain(more).enumerate().par_bridge();
    let mut round: Vec<_> = round.map(|(at, part)| (at, read(part))).collect();
    round.sort_unstable_by_key(|(at, _)| *at);
    round.into_iter().map(|(_, part)| part).collect()
}

#[cfg(not(feature = "parallel"))]
fn next_round<P, T>(
    parts: &mut Peekable<impl Iterator<Item = P>>,
    read: &impl Fn(P) -> T,
) -> Vec<T> {
    parts.next().map(read).into_iter().collect()
}

#[cfg(not(feature = "parallel"))]
fn join<A, B>(a: impl FnOnce() -> A, b: impl FnOnce() -> B) -> (A, B) {
    (a(), b())
}

struct Loaded {
    terms: Terms,
    rows: QuadIndexBuilder,
    ids: HashSet<oxstr::OxString>,
    /// Where the text that is loaded ends.
    end: Place,
    /// The bytes that are kept, because they may have to be read again.
    again: usize,
}

impl Default for Loaded {
    fn default() -> Self {
        Self {
            terms: Terms::default().for_many(),
            rows: QuadIndexBuilder::default(),
            ids: HashSet::new(),
            end: Place::default(),
            again: 0,
        }
    }
}

impl Loaded {
    /// Adds all that can be read alone. Gives back the first piece that can't, and those that were taken after it.
    fn add_pieces(
        &mut self,
        pieces: &mut Peekable<impl Iterator<Item = io::Result<Piece>> + Send>,
        watch: &Watch<'_>,
    ) -> Result<Vec<io::Result<Piece>>, LoadError> {
        let mut left = self.add(pieces, watch)?;
        let last = left.last_mut().and_then(|last| last.as_mut().ok());
        let Some(keys) = last.and_then(|last| last.keys.take()) else {
            return Ok(left);
        };
        // The end of the text says something about all of it. If the reader had failed there, that would be the last.
        let last = left.pop();
        for piece in left.iter_mut().flatten() {
            piece.begin_with(&keys, 0);
        }
        let mut again = left.into_iter().peekable();
        let mut left = self.add(&mut again, watch)?;
        if !left.is_empty() {
            left.extend(again);
            for piece in left.iter_mut().flatten() {
                piece.begin_with(b"", keys.len());
            }
            left.extend(last);
        }
        Ok(left)
    }

    /// Adds what the cores read, in order. Gives back the first part that can't be read, and those that were taken
    /// after it. If the ones before it have to be read again, they are there too, and nothing is loaded.
    fn add<P: Source>(
        &mut self,
        parts: &mut Peekable<impl Iterator<Item = P> + Send>,
        watch: &Watch<'_>,
    ) -> Result<Vec<P>, LoadError> {
        let empty = self.terms.for_many();
        let mut kept = Vec::new();
        let read = |mut from: P| {
            let mut part = Part {
                terms: empty.clone(),
                ..Part::default()
            };
            let all = from.read(&mut part, watch);
            (from, part, all)
        };
        let mut round = next_round(parts, &read);
        while !round.is_empty() {
            let add = || self.add_round(round, &mut kept, watch);
            let (next, left) = if parts.peek().is_some() {
                join(|| next_round(parts, &read), add)
            } else {
                (Vec::new(), add())
            };
            let left = left?;
            if !left.is_empty() {
                if !kept.is_empty() {
                    let again = self.again;
                    *self = Self::default();
                    self.again = again;
                }
                kept.extend(left);
                kept.extend(next.into_iter().map(|(from, ..)| from));
                return Ok(kept);
            }
            round = next;
        }
        Ok(Vec::new())
    }

    fn add_round<P: Source>(
        &mut self,
        round: Vec<(P, Part, bool)>,
        kept: &mut Vec<P>,
        watch: &Watch<'_>,
    ) -> Result<Vec<P>, LoadError> {
        let mut statements = self.rows.len();
        let mut parts = Vec::with_capacity(round.len());
        let mut left = Vec::new();
        for (from, part, all) in round {
            if left.is_empty() {
                statements += part.rows.len();
                watch.check(statements, &self.terms, self.again)?;
            }
            if !all || !left.is_empty() || !self.ids.is_disjoint(&part.ids) {
                left.push(from);
                continue;
            }
            self.ids.extend(part.ids);
            self.end = self.end.then(part.end);
            parts.push((part.rows, self.terms.adopt(&part.terms)));
            if let Some(more) = from.again() {
                self.again += more;
                kept.push(from);
            }
        }
        let renumber = |(rows, ids): &mut (Vec<Quad>, Vec<TermId>)| {
            for row in rows {
                *row = renumbered(row, ids);
            }
        };
        #[cfg(feature = "parallel")]
        parts.par_iter_mut().for_each(renumber);
        #[cfg(not(feature = "parallel"))]
        parts.iter_mut().for_each(renumber);
        for row in parts.iter().flat_map(|part| &part.0) {
            self.rows.push(row, &QuadMeta::HELD);
        }
        let bytes = watch.bytes.load(Relaxed);
        let statements = self.rows.len();
        watch.tell(Progress::Reading { bytes, statements });
        Ok(left)
    }

    fn add_statements(
        &mut self,
        statements: impl Iterator<Item = Result<oxrdf::Quad, Failure>> + Send,
        watch: &Watch<'_>,
    ) -> Result<(), LoadError> {
        let left = self.add(&mut Batches(statements).peekable(), watch)?;
        match left.into_iter().find_map(|batch| batch.failure) {
            Some(failure) => Err(failure.moved(|place| self.end.then(place)).into()),
            None => Ok(()),
        }
    }

    fn finished(self, watch: &Watch<'_>) -> Result<IndexedDataset, LoadError> {
        let terms = self.terms.finished();
        let statements = self.rows.len();
        watch.tell(Progress::Sorting { statements });
        let index = self.rows.finish_unless(&|| watch.stopped());
        let index = index.ok_or(LoadError::Cancelled)?;
        Ok(IndexedDataset::of(terms, index))
    }
}
