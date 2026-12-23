//! Answers in the formats that the W3C defines for them.

use std::borrow::Borrow;
use std::fmt;
use std::io::{self, Write};

use oxrdf::{GraphName, Quad, Variable};
use oxrdfio::RdfFormat;
use sparesults::{QueryResultsFormat, QueryResultsSerializer};

use super::answer::{Answer, Answered, Answering, Ended, QueryError, Row, Rows};
use crate::dataset::View;
use crate::formats::serialize::QuadWriter;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnswerFormat {
    /// For `SELECT` and `ASK`.
    Results(QueryResultsFormat),
    /// For `CONSTRUCT` and `DESCRIBE`.
    Graph(RdfFormat),
}

#[derive(Debug)]
pub enum WriteError {
    /// The format has no form for this kind of answer.
    Format {
        format: AnswerFormat,
        answer: &'static str,
    },
    Query(QueryError),
    Io(io::Error),
}

impl fmt::Display for AnswerFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Results(format) => format.fmt(f),
            Self::Graph(format) => format.fmt(f),
        }
    }
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Format { format, answer } => write!(f, "{format} cannot hold {answer}"),
            Self::Query(error) => error.fmt(f),
            Self::Io(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for WriteError {}

impl From<QueryError> for WriteError {
    fn from(error: QueryError) -> Self {
        Self::Query(error)
    }
}

impl From<io::Error> for WriteError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Writes an answer. No format can say that an answer is cut short, so tell the reader what
/// [`Answered::ended`] says.
pub fn write_answer(
    answered: &Answered,
    format: AnswerFormat,
    writer: impl Write,
) -> Result<(), WriteError> {
    match &answered.answer {
        Answer::Rows(Rows { variables, rows }) => {
            write_rows(variables, rows.iter().map(Ok), format, writer)
        },
        Answer::Boolean(value) => write_boolean(*value, format, writer),
        Answer::Graph(graph) => write_graph(graph.quads(View::Live).map(Ok), format, writer),
    }
}

impl Answering<'_> {
    /// Writes each row or statement as soon as it is known. After an error the writer holds a part
    /// of a document.
    pub fn write(self, format: AnswerFormat, writer: impl Write) -> Result<Ended, WriteError> {
        match self.answer {
            Answer::Rows(Rows {
                variables,
                mut rows,
            }) => {
                write_rows(&variables, rows.by_ref(), format, writer)?;
                Ok(rows.outcome())
            },
            Answer::Boolean(value) => {
                write_boolean(value, format, writer)?;
                Ok(Ended::Complete)
            },
            Answer::Graph(mut triples) => {
                let quads = triples
                    .by_ref()
                    .map(|triple| Ok(triple?.in_graph(GraphName::DefaultGraph)));
                write_graph(quads, format, writer)?;
                Ok(triples.outcome())
            },
        }
    }
}

fn write_rows<R: Borrow<Row>>(
    variables: &[Variable],
    rows: impl Iterator<Item = Result<R, QueryError>>,
    format: AnswerFormat,
    writer: impl Write,
) -> Result<(), WriteError> {
    let AnswerFormat::Results(results) = format else {
        let answer = "rows";
        return Err(WriteError::Format { format, answer });
    };
    let mut writer = QueryResultsSerializer::from_format(results)
        .serialize_solutions_to_writer(writer, variables.to_vec())?;
    for row in rows {
        let row = row?;
        let bound = variables
            .iter()
            .zip(row.borrow())
            .filter_map(|(variable, term)| Some((variable, term.as_ref()?)));
        writer.serialize(bound)?;
    }
    writer.finish()?;
    Ok(())
}

fn write_boolean(value: bool, format: AnswerFormat, writer: impl Write) -> Result<(), WriteError> {
    match format {
        AnswerFormat::Results(results @ (QueryResultsFormat::Json | QueryResultsFormat::Xml)) => {
            QueryResultsSerializer::from_format(results)
                .serialize_boolean_to_writer(writer, value)?;
            Ok(())
        },
        format => {
            let answer = "a yes or no";
            Err(WriteError::Format { format, answer })
        },
    }
}

fn write_graph(
    quads: impl Iterator<Item = Result<Quad, QueryError>>,
    format: AnswerFormat,
    writer: impl Write,
) -> Result<(), WriteError> {
    let AnswerFormat::Graph(rdf) = format else {
        let answer = "a graph";
        return Err(WriteError::Format { format, answer });
    };
    let mut writer = QuadWriter::new(rdf, writer);
    for quad in quads {
        writer.write(quad?)?;
    }
    writer.finish()?;
    Ok(())
}
