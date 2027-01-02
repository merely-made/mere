//! Reader coordinates are zero-based. The end of a diagnostic is exclusive.
use super::LoadError;
use memchr::memchr2_iter;
use oxjsonld::JsonLdParseError;
use oxrdfxml::RdfXmlParseError;
use oxttl::{TurtleParseError, TurtleSyntaxError};
use std::{fmt, io, ops::Range};

/// A position in the original source, independent of the parser's read buffer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SourcePosition {
    pub line: u64,
    /// Unicode scalar values since the last line ending.
    pub character_column: u64,
    pub byte_column: u64,
    /// UTF-8 bytes since the beginning of the input.
    pub offset: u64,
}

/// A syntax diagnostic. Some readers (notably RDF/XML) report a message
/// without identifying any particular source span.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyntaxError {
    pub range: Option<Range<SourcePosition>>,
    pub message: String,
}

impl fmt::Display for SyntaxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(range) = &self.range {
            let (a, b) = (range.start, range.end);
            let (line, column) = (a.line + 1, a.character_column + 1);
            let (last, end) = (b.line + 1, b.character_column + 1);
            if a.offset + 1 >= b.offset {
                write!(f, "Syntax error at line {line} column {column}: ")?;
            } else if line == last {
                write!(
                    f,
                    "Syntax error at line {line} between columns {column} and {end}: "
                )?;
            } else {
                write!(
                    f,
                    "Syntax error between line {line} column {column} and line {last} column {end}: "
                )?;
            }
        }
        f.write_str(&self.message)
    }
}
impl std::error::Error for SyntaxError {}

impl SourcePosition {
    pub(super) fn end_of(text: &[u8]) -> Self {
        let (mut line, mut last) = (0, 0);
        for at in memchr2_iter(b'\n', b'\r', text) {
            line += u64::from(text[at] == b'\r' || at == 0 || text[at - 1] != b'\r');
            last = at + 1;
        }
        let suffix = &text[last..];
        let character_column = suffix.iter().filter(|b| **b & 0xc0 != 0x80).count() as u64;
        Self {
            line,
            character_column,
            byte_column: suffix.len() as u64,
            offset: text.len() as u64,
        }
    }

    pub(super) fn then(self, next: Self) -> Self {
        let join = |left, right| if next.line == 0 { left + right } else { right };
        Self {
            line: self.line + next.line,
            character_column: join(self.character_column, next.character_column),
            byte_column: join(self.byte_column, next.byte_column),
            offset: self.offset + next.offset,
        }
    }

    pub(super) fn since(self, start: Self) -> Self {
        let line = self.line.saturating_sub(start.line);
        let trim = |n: u64, prefix| {
            if line == 0 {
                n.saturating_sub(prefix)
            } else {
                n
            }
        };
        Self {
            line,
            character_column: trim(self.character_column, start.character_column),
            byte_column: trim(self.byte_column, start.byte_column),
            offset: self.offset.saturating_sub(start.offset),
        }
    }
}

#[cfg(feature = "query")]
impl From<spargebra::SparqlSyntaxError> for SyntaxError {
    fn from(error: spargebra::SparqlSyntaxError) -> Self {
        let pos = |at: spargebra::TextPosition| SourcePosition {
            line: at.line,
            character_column: at.character_column,
            byte_column: at.column,
            offset: at.offset,
        };
        let at = error.location();
        Self {
            range: Some(pos(at.start)..pos(at.end)),
            message: error.message().to_owned(),
        }
    }
}

pub(super) struct Failure(pub(super) LoadError);

impl Failure {
    pub(super) fn moved(mut self, by: impl Fn(SourcePosition) -> SourcePosition) -> Self {
        if let LoadError::Syntax(error) = &mut self.0
            && let Some(range) = &mut error.range
        {
            range.start = by(range.start);
            range.end = by(range.end);
        }
        self
    }

    fn syntax(range: Option<Range<SourcePosition>>, message: String) -> Self {
        Self(LoadError::Syntax(Box::new(SyntaxError { range, message })))
    }

    pub(super) fn json(error: JsonLdParseError, characters: impl Fn(u64, u64) -> u64) -> Self {
        match error {
            JsonLdParseError::Syntax(error) => {
                let pos = |at: oxjsonld::TextPosition| SourcePosition {
                    line: at.line,
                    byte_column: at.column,
                    offset: at.offset,
                    character_column: characters(at.offset, at.column),
                };
                Self::syntax(
                    error.location().map(|at| pos(at.start)..pos(at.end)),
                    error.message().to_owned(),
                )
            },
            JsonLdParseError::Io(error) => error.into(),
        }
    }
}

impl From<Failure> for LoadError {
    fn from(error: Failure) -> Self {
        error.0
    }
}

impl From<TurtleSyntaxError> for Failure {
    fn from(error: TurtleSyntaxError) -> Self {
        let pos = |at: oxttl::TextPosition| SourcePosition {
            line: at.line,
            character_column: at.character_column,
            byte_column: at.column,
            offset: at.offset,
        };
        let at = error.location();
        Self::syntax(Some(pos(at.start)..pos(at.end)), error.message().to_owned())
    }
}

impl From<TurtleParseError> for Failure {
    fn from(error: TurtleParseError) -> Self {
        match error {
            TurtleParseError::Syntax(e) => e.into(),
            TurtleParseError::Io(e) => e.into(),
        }
    }
}
impl From<RdfXmlParseError> for Failure {
    fn from(error: RdfXmlParseError) -> Self {
        match error {
            RdfXmlParseError::Syntax(e) => Self::syntax(None, e.to_string()),
            RdfXmlParseError::Io(e) => e.into(),
        }
    }
}
impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self(LoadError::Failed(error.to_string()))
    }
}
