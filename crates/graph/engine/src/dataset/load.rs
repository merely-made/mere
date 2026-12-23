//! Loads texts of any length on every core, within limits, and stops when told to.
//!
//! The text comes in parts. Each core reads one and numbers its terms by itself. Then one of them gives the terms
//! the numbers that they get when a single core reads everything.

use std::fmt;
use std::io::{self, Read};
use std::iter::Peekable;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use oxrdf::{GraphName, TermRef, Triple};
use oxttl::{NQuadsParser, NTriplesParser, TurtleSyntaxError};
use quadstore::{Quad, QuadIndexBuilder, QuadMeta, TermId};
#[cfg(feature = "parallel")]
use rayon::{iter::ParallelBridge, join, prelude::*};

use super::{IndexedDataset, Terms};

#[cfg(test)]
mod tests;

/// The bytes of text in a part, up to the end of a line.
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
    stopped: AtomicBool,
}

impl<'a> Watch<'a> {
    pub(crate) fn new(options: LoadOptions<'a>) -> Self {
        Self {
            options,
            bytes: AtomicU64::new(0),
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

    fn check(&self, statements: usize, terms: &Terms) -> Result<(), LoadError> {
        let limits = self.options.limits;
        let memory = || terms.memory_bytes() + statements * ROW;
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
        if self.watch.stopped() {
            return Err(io::Error::other("the loading was cancelled"));
        }
        let count = self.from.read(buffer)?;
        self.watch.bytes.fetch_add(count as u64, Relaxed);
        Ok(count)
    }
}

/// What a core makes of a part of the text.
struct Part {
    terms: Terms,
    rows: Vec<Quad>,
    lines: u64,
    /// Why the rest is missing.
    failure: Option<Failure>,
}

enum Failure {
    /// It is in the line after this many lines of the part.
    Syntax(TurtleSyntaxError, u64),
    Other(LoadError),
}

impl From<TurtleSyntaxError> for Failure {
    fn from(error: TurtleSyntaxError) -> Self {
        Self::Syntax(error, 0)
    }
}

impl Failure {
    fn after(self, lines: u64) -> LoadError {
        let (error, lines) = match self {
            Self::Syntax(error, more) => (error, lines + more),
            Self::Other(error) => return error,
        };
        let (from, to) = (error.location().start, error.location().end);
        let (line, column) = (lines + from.line + 1, from.column + 1);
        let place = if from.offset + 1 >= to.offset {
            format!("at line {line} column {column}")
        } else if from.line == to.line {
            format!(
                "at line {line} between columns {column} and {}",
                to.column + 1
            )
        } else {
            let (last, end) = (lines + to.line + 1, to.column + 1);
            format!("between line {line} column {column} and line {last} column {end}")
        };
        LoadError::Failed(format!("Parser error {place}: {}", error.message()))
    }
}

impl Part {
    /// A statement often has the subject and the graph of the last one.
    fn number(&mut self, quad: &oxrdf::Quad, last: Option<&(oxrdf::Quad, Quad)>) -> Quad {
        let mut id = |term: TermRef<'_>| self.terms.intern(term);
        let graph = match (&quad.graph_name, last) {
            (GraphName::DefaultGraph, _) => TermId::DEFAULT_GRAPH,
            (name, Some((quad, row))) if quad.graph_name == *name => row.graph,
            (GraphName::NamedNode(name), _) => id(name.into()),
            (GraphName::BlankNode(name), _) => id(name.into()),
        };
        let subject = match last {
            Some((last, row)) if last.subject == quad.subject => row.subject,
            _ => id((&quad.subject).into()),
        };
        Quad {
            subject,
            predicate: id((&quad.predicate).into()),
            object: id((&quad.object).into()),
            graph,
        }
    }

    fn read<E: Into<Failure>>(
        &mut self,
        statements: impl Iterator<Item = Result<oxrdf::Quad, E>>,
        watch: &Watch<'_>,
    ) -> Result<(), Failure> {
        let mut last: Option<(oxrdf::Quad, Quad)> = None;
        for (at, quad) in statements.enumerate() {
            let quad = quad.map_err(Into::into)?;
            let row = self.number(&quad, last.as_ref());
            self.rows.push(row);
            last = Some((quad, row));
            if at % PATIENCE == PATIENCE - 1 && watch.stopped() {
                return Err(Failure::Other(LoadError::Cancelled));
            }
        }
        Ok(())
    }
}

/// Loads N-Triples, or N-Quads if there can be `graphs`. In both, every line stands for itself.
pub(crate) fn load_lines(
    from: impl Read + Send,
    graphs: bool,
    watch: &Watch<'_>,
) -> Result<IndexedDataset, LoadError> {
    let parts = Lines {
        from,
        rest: Vec::new(),
    };
    let read = |text: io::Result<Vec<u8>>, part: &mut Part| {
        let failed = |error: io::Error| Failure::Other(LoadError::Failed(error.to_string()));
        let text = text.map_err(failed)?;
        part.lines = text.iter().filter(|byte| **byte == b'\n').count() as u64;
        let mut read = |text: &[u8]| {
            if graphs {
                part.read(NQuadsParser::new().for_slice(text), watch)
            } else {
                let triples = NTriplesParser::new().for_slice(text);
                part.read(triples.map(|triple| triple.map(in_default_graph)), watch)
            }
        };
        let result = read(&text);
        let Err(Failure::Syntax(error, _)) = &result else {
            return result;
        };
        // What the parser says about a statement or a string without an end depends on what follows, and so on
        // where the part ends. Therefore it reads the line again, with only a comment after it. The place of an
        // error can be the start of the next line.
        let last = error.location().start.line;
        for before in [last.saturating_sub(1), last] {
            let line = text.split(|byte| *byte == b'\n').nth(before as usize);
            let line = [line.unwrap_or_default(), b"\n# \""].concat();
            if let Err(Failure::Syntax(error, _)) = read(&line) {
                return Err(Failure::Syntax(error, before));
            }
        }
        result
    };
    load(parts, read, watch)
}

pub(crate) fn in_default_graph(triple: Triple) -> oxrdf::Quad {
    triple.in_graph(GraphName::DefaultGraph)
}

/// Loads what a parser gives. One core at a time runs it, and the others number the terms.
pub(crate) fn load_statements<E: fmt::Display>(
    statements: impl Iterator<Item = Result<oxrdf::Quad, E>> + Send,
    watch: &Watch<'_>,
) -> Result<IndexedDataset, LoadError> {
    let parts = Batches {
        statements,
        failed: false,
    };
    let read = |(quads, failure): (Vec<_>, Option<LoadError>), part: &mut Part| {
        part.read(quads.into_iter().map(Ok::<_, Failure>), watch)?;
        failure.map_or(Ok(()), |error| Err(Failure::Other(error)))
    };
    load(parts, read, watch)
}

/// Pieces of a text that end where a line does.
struct Lines<R> {
    from: R,
    rest: Vec<u8>,
}

impl<R: Read> Iterator for Lines<R> {
    type Item = io::Result<Vec<u8>>;

    fn next(&mut self) -> Option<Self::Item> {
        let mut text = std::mem::take(&mut self.rest);
        loop {
            let old = text.len();
            match self.from.by_ref().take(PART as u64).read_to_end(&mut text) {
                Err(error) => return Some(Err(error)),
                Ok(0) => return (!text.is_empty()).then_some(Ok(text)),
                Ok(_) => {},
            }
            if let Some(end) = text[old..].iter().rposition(|byte| *byte == b'\n') {
                self.rest = text.split_off(old + end + 1);
                return Some(Ok(text));
            }
        }
    }
}

struct Batches<I> {
    statements: I,
    failed: bool,
}

impl<E: fmt::Display, I: Iterator<Item = Result<oxrdf::Quad, E>>> Iterator for Batches<I> {
    type Item = (Vec<oxrdf::Quad>, Option<LoadError>);

    fn next(&mut self) -> Option<Self::Item> {
        let mut failure = None;
        let quads = self.statements.by_ref().take(BATCH).map_while(|quad| {
            quad.map_err(|error| failure = Some(LoadError::Failed(error.to_string())))
                .ok()
        });
        let quads: Vec<_> = if self.failed {
            Vec::new()
        } else {
            quads.collect()
        };
        self.failed |= failure.is_some();
        (!quads.is_empty() || failure.is_some()).then_some((quads, failure))
    }
}

fn load<P: Send>(
    parts: impl Iterator<Item = P> + Send,
    read: impl Fn(P, &mut Part) -> Result<(), Failure> + Sync,
    watch: &Watch<'_>,
) -> Result<IndexedDataset, LoadError> {
    let mut parts = parts.peekable();
    let empty = Terms::default().for_many();
    let mut loaded = Loaded {
        terms: empty.clone(),
        rows: QuadIndexBuilder::default(),
        lines: 0,
    };
    let read = |text| {
        let mut part = Part {
            terms: empty.clone(),
            rows: Vec::new(),
            lines: 0,
            failure: None,
        };
        part.failure = read(text, &mut part).err();
        part
    };
    let mut round = next_round(&mut parts, &read);
    while !round.is_empty() {
        let add = || loaded.add(round, watch);
        round = if parts.peek().is_some() {
            let (next, added) = join(|| next_round(&mut parts, &read), add);
            added.map(|()| next)?
        } else {
            add()?;
            Vec::new()
        };
    }
    let terms = loaded.terms.finished();
    let statements = loaded.rows.len();
    watch.tell(Progress::Sorting { statements });
    let index = loaded
        .rows
        .finish_unless(&|| watch.stopped())
        .ok_or(LoadError::Cancelled)?;
    Ok(IndexedDataset::of(terms, index))
}

/// Reads a few parts for each core, in order.
#[cfg(feature = "parallel")]
fn next_round<P: Send>(
    parts: &mut Peekable<impl Iterator<Item = P> + Send>,
    read: &(impl Fn(P) -> Part + Sync),
) -> Vec<Part> {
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
fn next_round<P>(
    parts: &mut Peekable<impl Iterator<Item = P>>,
    read: &impl Fn(P) -> Part,
) -> Vec<Part> {
    parts.next().map(read).into_iter().collect()
}

#[cfg(not(feature = "parallel"))]
fn join<A, B>(a: impl FnOnce() -> A, b: impl FnOnce() -> B) -> (A, B) {
    (a(), b())
}

struct Loaded {
    terms: Terms,
    rows: QuadIndexBuilder,
    lines: u64,
}

impl Loaded {
    fn add(&mut self, round: Vec<Part>, watch: &Watch<'_>) -> Result<(), LoadError> {
        let mut statements = self.rows.len();
        let mut parts = Vec::with_capacity(round.len());
        for part in round {
            statements += part.rows.len();
            watch.check(statements, &self.terms)?;
            if let Some(failure) = part.failure {
                return Err(failure.after(self.lines));
            }
            self.lines += part.lines;
            parts.push((part.rows, self.terms.adopt(&part.terms)));
        }
        let renumber = |(rows, ids): &mut (Vec<Quad>, Vec<TermId>)| {
            let new = |id: TermId| match id {
                TermId::DEFAULT_GRAPH => id,
                id => ids[id.as_u32() as usize - 1],
            };
            for row in rows {
                *row = Quad {
                    subject: new(row.subject),
                    predicate: new(row.predicate),
                    object: new(row.object),
                    graph: new(row.graph),
                };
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
        watch.tell(Progress::Reading { bytes, statements });
        Ok(())
    }
}
