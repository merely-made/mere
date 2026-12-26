//! What is wrong in a text, and where. Each core counts from the start of its part.

use std::io;

use memchr::memchr2_iter;
use oxrdfxml::RdfXmlParseError;
use oxttl::{TextPosition, TurtleParseError, TurtleSyntaxError};

use super::LoadError;

/// Line ends, and characters since the last one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Place {
    pub(super) lines: u64,
    pub(super) column: u64,
}

impl Place {
    /// Where a text ends, counted from its start.
    pub(super) fn end_of(text: &[u8]) -> Self {
        let (mut lines, mut last) = (0, 0);
        for at in memchr2_iter(b'\n', b'\r', text) {
            // `\r\n` is one
            lines += u64::from(text[at] == b'\r' || at == 0 || text[at - 1] != b'\r');
            last = at + 1;
        }
        let characters = text[last..].iter().filter(|byte| **byte & 0xC0 != 0x80);
        Self {
            lines,
            column: characters.count() as u64,
        }
    }

    /// A place in the text that follows here.
    pub(super) fn then(self, next: Self) -> Self {
        let column = if next.lines == 0 { self.column } else { 0 };
        Self {
            lines: self.lines + next.lines,
            column: column + next.column,
        }
    }

    /// The same place, counted from this start.
    pub(super) fn since(self, start: Self) -> Self {
        let lines = self.lines.saturating_sub(start.lines);
        let column = if lines == 0 { start.column } else { 0 };
        Self {
            lines,
            column: self.column.saturating_sub(column),
        }
    }
}

/// Why the rest of a part is missing.
pub(super) enum Failure {
    Syntax {
        from: Place,
        to: Place,
        /// Not more than one character is wrong.
        short: bool,
        message: String,
    },
    Other(LoadError),
}

impl Failure {
    pub(super) fn moved(self, by: impl Fn(Place) -> Place) -> Self {
        match self {
            Self::Syntax {
                from,
                to,
                short,
                message,
            } => Self::Syntax {
                from: by(from),
                to: by(to),
                short,
                message,
            },
            other => other,
        }
    }
}

impl From<Failure> for LoadError {
    fn from(failure: Failure) -> Self {
        let (from, to, short, message) = match failure {
            Failure::Syntax {
                from,
                to,
                short,
                message,
            } => (from, to, short, message),
            Failure::Other(error) => return error,
        };
        let (line, column) = (from.lines + 1, from.column + 1);
        let (last, end) = (to.lines + 1, to.column + 1);
        let place = if short {
            format!("at line {line} column {column}")
        } else if line == last {
            format!("at line {line} between columns {column} and {end}")
        } else {
            format!("between line {line} column {column} and line {last} column {end}")
        };
        Self::Failed(format!("Parser error {place}: {message}"))
    }
}

impl From<TurtleSyntaxError> for Failure {
    fn from(error: TurtleSyntaxError) -> Self {
        let (from, to) = (error.location().start, error.location().end);
        let place = |at: TextPosition| Place {
            lines: at.line,
            column: at.column,
        };
        Self::Syntax {
            from: place(from),
            to: place(to),
            short: from.offset + 1 >= to.offset,
            message: error.message().to_owned(),
        }
    }
}

impl From<TurtleParseError> for Failure {
    fn from(error: TurtleParseError) -> Self {
        match error {
            TurtleParseError::Syntax(error) => error.into(),
            TurtleParseError::Io(error) => error.into(),
        }
    }
}

impl From<RdfXmlParseError> for Failure {
    fn from(error: RdfXmlParseError) -> Self {
        Self::Other(LoadError::Failed(error.to_string()))
    }
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self::Other(LoadError::Failed(error.to_string()))
    }
}
