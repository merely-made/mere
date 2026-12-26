//! Turtle and TriG can be cut behind each dot that ends a statement. To find them, each token has to end where the
//! reader ends it.

use memchr::{memchr, memchr2};
use oxttl::TriGParser;
use oxttl::trig::LowLevelTriGParser;

use super::{Cut, Look, Reader, Unsure};

/// A graph with a longer name stays in one piece.
const NAME: usize = if cfg!(test) { 60 } else { 1 << 10 };
/// Each piece gets a copy of all prefixes. After more than these, nothing is cut.
const PREFIXES: usize = if cfg!(test) { 12 } else { 1 << 13 };

/// What a directive ends with.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ends {
    Dot,
    Iri,
    Text,
}

pub(super) struct Dots {
    /// Whether it is TriG.
    graphs: bool,
    /// Everything before is looked at.
    at: usize,
    /// No statement has begun since the last one ended.
    between: bool,
    /// Where the statement begins.
    statement: usize,
    directive: Option<Ends>,
    /// Behind the last `\` and what it belongs to.
    escaped: usize,
    /// There is a dot in this statement that may have ended another.
    unclear: bool,
    in_graph: bool,
    /// What opens this graph. It is empty if the graph can't be opened again.
    opening: Vec<u8>,
    cut: Option<Cut>,
    /// It reads the directives, and nothing else.
    said: LowLevelTriGParser,
    /// It has read one.
    news: bool,
}

const MATTERS: [bool; 256] = {
    let mut matters = [false; 256];
    let (bytes, mut at) = (b"\"'<#\\.{}|", 0);
    while at < bytes.len() {
        matters[bytes[at] as usize] = true;
        at += 1;
    }
    matters
};

impl Dots {
    pub(super) fn new(graphs: bool, base: Option<&str>) -> Result<Self, oxiri::IriParseError> {
        let mut said = TriGParser::new();
        if let Some(base) = base {
            said = said.with_base_iri(base)?;
        }
        Ok(Self {
            graphs,
            at: 0,
            between: true,
            statement: 0,
            directive: None,
            escaped: 0,
            unclear: false,
            in_graph: false,
            opening: Vec::new(),
            cut: None,
            said: said.low_level(),
            news: false,
        })
    }

    /// Goes past one token that matters. There is nothing to say if its end is not in the text.
    fn step(&mut self, text: &[u8]) -> Option<Result<(), Unsure>> {
        if self.between {
            self.at = first_token(text, self.at)?;
            self.directive = directive(&text[self.at..])?;
            if self.in_graph && self.directive.is_some() {
                return Some(Err(Unsure));
            }
            self.statement = self.at;
            self.between = false;
            self.unclear = false;
        }
        let mut rest = text[self.at..].iter();
        let Some(more) = rest.position(|byte| MATTERS[usize::from(*byte)]) else {
            self.at = text.len();
            return None;
        };
        self.at += more;
        let at = self.at;
        let next = text.get(at + 1).copied();
        match text[at] {
            b'"' | b'\'' => self.at = string_end(text, at)?,
            b'<' if next? == b'<' => self.at += 2,
            b'<' => self.at += memchr(b'>', &text[at..])? + 1,
            b'#' => self.at += memchr2(b'\n', b'\r', &text[at..])?,
            b'\\' => {
                next?;
                self.at += 2;
                self.escaped = self.at;
            },
            b'.' => return self.dot(text, next?),
            // `{|` and `|}`
            b'|' => {
                next?;
                self.at += 2;
            },
            b'{' if next? == b'|' => self.at += 2,
            b'{' if self.in_graph => return Some(Err(Unsure)),
            b'{' => self.open(text),
            _ => {
                self.at += 1;
                self.in_graph = false;
                self.ended();
            },
        }
        let ended = match self.directive {
            Some(Ends::Iri) => text[at] == b'<',
            Some(Ends::Text) => matches!(text[at], b'"' | b'\''),
            _ => false,
        };
        if ended {
            self.tell(text);
        }
        Some(Ok(()))
    }

    fn dot(&mut self, text: &[u8], next: u8) -> Option<Result<(), Unsure>> {
        let at = self.at;
        let after_name = at > 0 && (in_names(text[at - 1]) || self.escaped == at);
        if next.is_ascii_digit() || after_name && in_names(next) {
            // It is in a name or a number, or it ends a statement and the next one follows at once. That matters if
            // this one is a directive
            if directive(&text[at + 1..])?.is_some() && !in_name(&text[..at]) {
                return Some(Err(Unsure));
            }
            self.unclear = true;
            self.at += 1;
            return Some(Ok(()));
        }
        self.at += 1;
        match self.directive {
            Some(Ends::Dot) => self.tell(text),
            _ => self.ended(),
        }
        Some(Ok(()))
    }

    fn open(&mut self, text: &[u8]) {
        self.at += 1;
        self.in_graph = true;
        self.opening.clear();
        let opening = &text[self.statement..self.at];
        // `[]` is another graph each time
        if !self.unclear && opening.len() <= NAME && !opening.contains(&b'[') {
            self.opening.extend_from_slice(opening);
            // `{|` is another token
            self.opening.push(b' ');
        }
    }

    /// Here ends a directive.
    fn tell(&mut self, text: &[u8]) {
        self.said.extend_from_slice(&text[self.statement..self.at]);
        // If it is wrong, the piece's reader says so
        let _ = self.said.parse_next();
        self.news = true;
        self.ended();
    }

    /// Here ends a statement.
    fn ended(&mut self) {
        self.between = true;
        if !self.in_graph || !self.opening.is_empty() {
            self.cut = Some(Cut {
                at: self.at,
                inside: self.in_graph,
            });
        }
    }
}

impl Look for Dots {
    fn go_on(&mut self, text: &[u8]) -> Result<Option<Cut>, Unsure> {
        if self.said.prefixes().count() > PREFIXES {
            return Err(Unsure);
        }
        while let Some(result) = self.step(text) {
            result?;
        }
        Ok(self.cut.take())
    }

    fn opening(&self) -> &[u8] {
        &self.opening
    }

    /// A reader wants to see what follows a token.
    fn closing(&self, cut: Cut) -> &[u8] {
        if cut.inside { b"}" } else { b"\n" }
    }

    fn moved(&mut self, from: usize, to: usize) {
        self.at = self.at - from + to;
        self.statement = self.statement.saturating_sub(from) + to;
        self.escaped = self.escaped.saturating_sub(from) + to;
    }

    fn reader(&mut self) -> Option<Reader> {
        let (base, prefixes) = (self.said.base_iri(), self.said.prefixes());
        std::mem::take(&mut self.news).then(|| {
            Reader::of_statements(self.graphs, base, prefixes).expect("these IRIs are read already")
        })
    }
}

/// Goes past white space and comments.
fn first_token(text: &[u8], mut at: usize) -> Option<usize> {
    loop {
        match *text.get(at)? {
            b' ' | b'\t' | b'\r' | b'\n' => at += 1,
            b'#' => at += memchr2(b'\n', b'\r', &text[at..])?,
            _ => return Some(at),
        }
    }
}

/// Whether a directive begins here, and what it ends with.
fn directive(text: &[u8]) -> Option<Option<Ends>> {
    let sign = usize::from(*text.first()? == b'@');
    let word = &text[sign..];
    let end = word.iter().position(|byte| !byte.is_ascii_alphabetic())?;
    let (word, next) = (&word[..end], word[end]);
    // `prefix:` is a name, and `@prefix:` is not
    let whole = sign == 1 || !in_names(next);
    let is = |name: &str| whole && word.eq_ignore_ascii_case(name.as_bytes());
    let ends = if is("prefix") || is("base") {
        Ends::Iri
    } else if is("version") {
        Ends::Text
    } else {
        return Some(None);
    };
    Some(Some(if sign == 1 { Ends::Dot } else { ends }))
}

/// Whether a name can have it, if only as a part of an escape.
fn in_names(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"_-:.%\\".contains(&byte) || byte >= 0x80
}

/// Whether the text ends in a name that goes on after a dot. That needs a prefix and something behind it.
fn in_name(text: &[u8]) -> bool {
    let before = text.iter().rposition(|byte| !in_names(*byte));
    let name = &text[before.map_or(0, |at| at + 1)..];
    let prefix = name.iter().position(|byte| *byte == b':');
    prefix.is_some_and(|at| at + 1 < name.len())
}

fn string_end(text: &[u8], at: usize) -> Option<usize> {
    let quote = text[at];
    let long = *text.get(at + 1)? == quote && *text.get(at + 2)? == quote;
    let mut end = at + if long { 3 } else { 1 };
    loop {
        end += memchr2(quote, b'\\', text.get(end..)?)?;
        if text[end] == b'\\' {
            end += 2;
        } else if !long {
            return Some(end + 1);
        } else if *text.get(end + 1)? == quote && *text.get(end + 2)? == quote {
            return Some(end + 3);
        } else {
            end += 1;
        }
    }
}
