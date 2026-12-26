//! A text in pieces, so that each core can read one.
//!
//! N-Triples and N-Quads can be cut after each line. In Turtle and TriG a statement ends with a dot that is not in a
//! string, an IRI, a comment, a name or a number. All that a reader needs to go on from there are the prefixes, the
//! base and, in TriG, the graph that it is in.

use std::io::{self, Cursor, Read};
use std::iter::Peekable;
use std::sync::Arc;

use memchr::memrchr;
use oxttl::{NQuadsParser, NTriplesParser, TriGParser, TurtleParser};

use super::failure::{Failure, Place};
use super::{Part, Watch, in_default_graph};

mod look;
#[cfg(test)]
pub(super) mod tests;

use look::{Cut, Look};

/// What has no end of a statement within so many bytes is not cut any more.
const LONGEST: usize = if cfg!(test) { 3_000 } else { 1 << 24 };
/// Each piece gets a copy of all prefixes. After more than these, nothing is cut.
const PREFIXES: usize = if cfg!(test) { 12 } else { 1 << 13 };

/// A reader with the prefixes and the base of some place in the text.
#[derive(Clone)]
enum Reader {
    NTriples,
    NQuads,
    Turtle(TurtleParser),
    TriG(TriGParser),
}

impl Reader {
    fn of_statements<'n>(
        graphs: bool,
        base: Option<&str>,
        prefixes: impl Iterator<Item = (&'n str, &'n str)>,
    ) -> Result<Self, oxiri::IriParseError> {
        macro_rules! told {
            ($parser:expr) => {{
                let mut parser = $parser;
                if let Some(base) = base {
                    parser = parser.with_base_iri(base)?;
                }
                for (name, iri) in prefixes {
                    parser = parser.with_prefix(name, iri)?;
                }
                parser
            }};
        }
        Ok(if graphs {
            Self::TriG(told!(TriGParser::new()))
        } else {
            Self::Turtle(told!(TurtleParser::new()))
        })
    }
}

pub(super) struct Piece {
    reader: Arc<Reader>,
    text: Vec<u8>,
    /// Before it, the graph that the piece begins in is opened again.
    begin: usize,
    /// After it, the graph that the piece ends in is closed.
    end: usize,
    /// Whether it ends where a statement does.
    alone: bool,
}

impl Piece {
    pub(super) fn read(&self, part: &mut Part, watch: &Watch<'_>) -> bool {
        if !self.alone {
            return false;
        }
        part.end = Place::end_of(&self.text[self.begin..self.end]);
        let text = &self.text;
        macro_rules! triples {
            ($parser:expr) => {{
                let triples = $parser.for_slice(text);
                part.read(triples.map(|triple| triple.map(in_default_graph)), watch)
            }};
        }
        match (*self.reader).clone() {
            Reader::NTriples => triples!(NTriplesParser::new()),
            Reader::NQuads => part.read(NQuadsParser::new().for_slice(text), watch),
            Reader::Turtle(parser) => triples!(parser),
            Reader::TriG(parser) => part.read(parser.for_slice(text), watch),
        }
    }
}

type Statements<'a> = Box<dyn Iterator<Item = Result<oxrdf::Quad, Failure>> + Send + 'a>;

/// One core reads all of these pieces.
pub(super) fn one_core<'a>(
    mut pieces: impl Iterator<Item = io::Result<Piece>> + Send + 'a,
) -> Statements<'a> {
    let mut first = match pieces.next() {
        Some(Ok(first)) => first,
        Some(Err(error)) => return Box::new(std::iter::once(Err(error.into()))),
        None => return Box::new(std::iter::empty()),
    };
    first.text.truncate(first.end);
    let begin = Place::end_of(&first.text[..first.begin]);
    let more = pieces.map(|piece| {
        let mut piece = piece?;
        piece.text.truncate(piece.end);
        piece.text.drain(..piece.begin);
        Ok(piece.text)
    });
    let from = Texts {
        text: Cursor::new(first.text),
        more: more.peekable(),
    };
    macro_rules! read {
        ($parser:expr, $quad:expr) => {
            Box::new($parser.for_reader(from).map(move |statement| {
                let failed = |error| Failure::from(error).moved(|place| place.since(begin));
                statement.map($quad).map_err(failed)
            }))
        };
    }
    match (*first.reader).clone() {
        Reader::NTriples => read!(NTriplesParser::new(), in_default_graph),
        Reader::NQuads => read!(NQuadsParser::new(), |quad| quad),
        Reader::Turtle(parser) => read!(parser, in_default_graph),
        Reader::TriG(parser) => read!(parser, |quad| quad),
    }
}

/// Reads one text after the other.
struct Texts<I: Iterator> {
    text: Cursor<Vec<u8>>,
    more: Peekable<I>,
}

impl<I: Iterator<Item = io::Result<Vec<u8>>>> Read for Texts<I> {
    /// Gives as much as it can, because a parser looks at a long token again each time.
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let mut count = 0;
        loop {
            count += self.text.read(&mut buffer[count..])?;
            if count == buffer.len() {
                return Ok(count);
            }
            match self.more.next_if(|text| text.is_ok() || count == 0) {
                Some(text) => self.text = Cursor::new(text?),
                None => return Ok(count),
            }
        }
    }
}

pub(super) struct Pieces<R> {
    /// Nothing once all is read.
    from: Option<R>,
    /// Why there is no more text, if it isn't the end.
    failed: Option<io::Error>,
    part: usize,
    /// What is read and not given yet.
    text: Vec<u8>,
    begin: usize,
    /// It knows what is said before `text`.
    reader: Arc<Reader>,
    /// Nothing if a statement ends with its line.
    look: Option<Look>,
    /// Whether the pieces can still be read alone.
    alone: bool,
}

impl<R: Read> Pieces<R> {
    /// Pieces of N-Triples or N-Quads, of about `part` bytes.
    pub(super) fn of_lines(from: R, graphs: bool, part: usize) -> Self {
        let reader = if graphs {
            Reader::NQuads
        } else {
            Reader::NTriples
        };
        Self::new(from, reader, None, part)
    }

    /// Pieces of Turtle or TriG.
    pub(super) fn of_statements(
        from: R,
        graphs: bool,
        base: Option<&str>,
        part: usize,
    ) -> Result<Self, oxiri::IriParseError> {
        let reader = Reader::of_statements(graphs, base, std::iter::empty())?;
        Ok(Self::new(from, reader, Some(Look::new(base)?), part))
    }

    fn new(from: R, reader: Reader, look: Option<Look>, part: usize) -> Self {
        Self {
            from: Some(from),
            failed: None,
            part,
            text: Vec::new(),
            begin: 0,
            reader: Arc::new(reader),
            look,
            alone: true,
        }
    }

    /// The last place where the text can be cut. It was looked at up to `old`.
    fn cut(&mut self, old: usize) -> Option<Cut> {
        let after = |at| Cut {
            at,
            in_graph: false,
        };
        if !self.alone {
            return Some(after(self.text.len()));
        }
        let Some(look) = &mut self.look else {
            return memrchr(b'\n', &self.text[old..]).map(|at| after(old + at + 1));
        };
        match look.go_on(&self.text) {
            Ok(None) if self.text.len() <= LONGEST => None,
            Ok(Some(cut)) => Some(cut),
            _ => {
                self.alone = false;
                Some(after(self.text.len()))
            },
        }
    }

    /// The text before the cut.
    fn piece(&mut self, cut: Cut) -> Piece {
        let opening = match &self.look {
            Some(look) if cut.in_graph => look.opening(),
            _ => b"",
        };
        let begin = opening.len();
        let mut rest = Vec::with_capacity(begin + self.text.len() - cut.at + self.part);
        rest.extend_from_slice(opening);
        rest.extend_from_slice(&self.text[cut.at..]);
        let mut text = std::mem::replace(&mut self.text, rest);
        text.truncate(cut.at);
        let mut piece = Piece {
            reader: self.reader.clone(),
            text,
            begin: std::mem::replace(&mut self.begin, begin),
            end: cut.at,
            alone: self.alone,
        };
        if let (Some(look), true) = (&mut self.look, self.alone) {
            // A reader wants to see what follows a token
            let more: &[u8] = if cut.in_graph { b"}" } else { b"\n" };
            piece.text.extend_from_slice(more);
            look.moved(cut.at, begin);
            if let Some((base, prefixes)) = look.news() {
                let graphs = matches!(*self.reader, Reader::TriG(_));
                let reader = Reader::of_statements(graphs, base, prefixes);
                self.reader = Arc::new(reader.expect("these IRIs are read already"));
            }
            self.alone = look.prefixes() <= PREFIXES;
        }
        piece
    }
}

impl<R: Read> Iterator for Pieces<R> {
    type Item = io::Result<Piece>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let old = self.text.len();
            let Some(from) = &mut self.from else {
                return self.failed.take().map(Err);
            };
            let read = from.take(self.part as u64).read_to_end(&mut self.text);
            if let Ok(read) = read
                && read == self.part
            {
                if let Some(cut) = self.cut(old) {
                    return Some(Ok(self.piece(cut)));
                }
                continue;
            }
            self.from = None;
            self.failed = read.err();
            if !self.text.is_empty() {
                let text = std::mem::take(&mut self.text);
                return Some(Ok(Piece {
                    reader: self.reader.clone(),
                    begin: self.begin,
                    end: text.len(),
                    text,
                    alone: self.alone,
                }));
            }
        }
    }
}
