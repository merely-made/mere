//! What a query gives, and what bounds it.

use std::fmt;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use oxrdf::{GraphName, Term, Triple, Variable};
use spareval::{
    CancellationToken, QueryEvaluationError, QueryEvaluator, QueryResults, QueryableDataset,
};
use spargebra::{Query, SparqlParser};
use web_time::Instant;

use super::IndexedRead;
use super::indexed::TooManyTerms;
use crate::dataset::{IndexedDataset, View};
use crate::model::CoverageNote;

/// Reading the clock takes about as long as reading a statement, so it is not read for each one.
const CHECKS_PER_CLOCK: u32 = 64;

#[derive(Clone, Default)]
pub struct QueryOptions {
    pub base_iri: Option<String>,
    /// What the dataset leaves out. The answer repeats it.
    pub coverage: CoverageNote,
    pub limits: QueryLimits,
    pub cancellation: Option<CancellationToken>,
}

impl From<CoverageNote> for QueryOptions {
    fn from(coverage: CoverageNote) -> Self {
        Self {
            coverage,
            ..Self::default()
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QueryLimits {
    /// Rows, or the statements of a graph.
    pub rows: Option<usize>,
    /// Counted from the start of the query, also while nobody asks for the next row.
    pub time: Option<Duration>,
    /// Bytes for what sorts, groups and joins keep, and as many for the terms that the query computes. The
    /// answer itself is not counted.
    pub memory: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    Rows(usize),
    Time(Duration),
    Memory(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    Complete,
    /// What was given is right, and there may be more.
    Limited(Limit),
    /// As for `Limited`.
    Cancelled,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QueryError {
    Base(String),
    Syntax(Box<crate::dataset::SyntaxError>),
    /// It is a query, but not one that gives what the caller asks for.
    Unsuitable(String),
    Evaluation(String),
    /// The limit came before there was a part of an answer.
    Limited(Limit),
    /// As for `Limited`.
    Cancelled,
}

impl fmt::Display for Limit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rows(rows) => write!(f, "{rows} rows"),
            Self::Time(time) => write!(f, "{time:?}"),
            Self::Memory(bytes) => write!(f, "{bytes} bytes of memory"),
        }
    }
}

impl fmt::Display for QueryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Base(reason) => write!(f, "invalid base IRI: {reason}"),
            Self::Syntax(reason) => write!(f, "invalid query: {reason}"),
            Self::Unsuitable(reason) => f.write_str(reason),
            Self::Evaluation(reason) => write!(f, "query failed: {reason}"),
            Self::Limited(limit) => write!(f, "no answer within {limit}"),
            Self::Cancelled => f.write_str("the query was cancelled"),
        }
    }
}

impl std::error::Error for QueryError {}

impl From<QueryError> for String {
    fn from(error: QueryError) -> Self {
        error.to_string()
    }
}

/// One value or none for each variable.
pub type Row = Vec<Option<Term>>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rows<R = Vec<Row>> {
    pub variables: Vec<Variable>,
    pub rows: R,
}

#[derive(Clone, Debug)]
pub enum Answer<R = Vec<Row>, G = IndexedDataset> {
    /// `SELECT`
    Rows(Rows<R>),
    /// `ASK`
    Boolean(bool),
    /// `CONSTRUCT` and `DESCRIBE`
    Graph(G),
}

#[derive(Clone, Debug)]
pub struct Answered {
    pub answer: Answer,
    pub coverage: CoverageNote,
    pub ended: Ended,
}

/// An answer whose rows or statements are worked out when they are asked for.
pub struct Answering<'a> {
    pub answer: Answer<Items<'a, Row>, Items<'a, Triple>>,
    pub coverage: CoverageNote,
}

/// The rows or the statements of an answer.
pub struct Items<'a, T> {
    source: Box<dyn Iterator<Item = Result<T, QueryEvaluationError>> + 'a>,
    bounds: Bounds,
    given: usize,
    failed: bool,
    ended: Option<Ended>,
}

/// What can end a long run early, for a query or for another reader of a dataset.
#[derive(Clone, Default)]
pub struct Bounds {
    pub limits: QueryLimits,
    pub cancellation: Option<CancellationToken>,
}

impl Bounds {
    /// It is cancelled when the caller says so and when the time is over, which begins now. As it does not look
    /// at the clock each time, it can say `false` again after it said `true`.
    pub fn token(&self) -> CancellationToken {
        let caller = self.cancellation.clone();
        let Some(time) = self.limits.time else {
            return caller.unwrap_or_default();
        };
        let end = Instant::now().checked_add(time);
        let checks = AtomicU32::new(0);
        CancellationToken::with_check(move || {
            // A count that another thread overwrites does no harm.
            let check = checks.load(Ordering::Relaxed);
            checks.store(check.wrapping_add(1), Ordering::Relaxed);
            caller.as_ref().is_some_and(CancellationToken::is_cancelled)
                || check.is_multiple_of(CHECKS_PER_CLOCK)
                    && end.is_some_and(|end| Instant::now() >= end)
        })
    }

    pub(super) fn evaluator(&self, token: CancellationToken) -> QueryEvaluator {
        let evaluator = QueryEvaluator::new().with_cancellation_token(token);
        match self.limits.memory {
            Some(bytes) => evaluator.with_memory_limit(bytes),
            None => evaluator,
        }
    }

    /// What stopped the evaluator, or the error if nothing here did.
    pub(super) fn end(&self, error: QueryEvaluationError) -> Result<Ended, QueryError> {
        let memory = self.limits.memory.map(Limit::Memory);
        Ok(match &error {
            QueryEvaluationError::Cancelled => self.stopped(),
            QueryEvaluationError::MemoryLimit => memory.map_or(Ended::Cancelled, Ended::Limited),
            QueryEvaluationError::Dataset(error)
                if matches!(
                    error.downcast_ref::<TooManyTerms>(),
                    Some(TooManyTerms::Interrupted)
                ) =>
            {
                self.stopped()
            },
            QueryEvaluationError::Dataset(error) if error.is::<TooManyTerms>() => {
                memory.map_or(Ended::Cancelled, Ended::Limited)
            },
            _ => return Err(QueryError::Evaluation(error.to_string())),
        })
    }

    /// Why the token was cancelled.
    pub fn stopped(&self) -> Ended {
        let caller = self.cancellation.as_ref();
        match self.limits.time {
            Some(time) if !caller.is_some_and(CancellationToken::is_cancelled) => {
                Ended::Limited(Limit::Time(time))
            },
            _ => Ended::Cancelled,
        }
    }

    pub(crate) fn error(&self, error: QueryEvaluationError) -> QueryError {
        match self.end(error) {
            Ok(Ended::Limited(limit)) => QueryError::Limited(limit),
            Ok(_) => QueryError::Cancelled,
            Err(error) => error,
        }
    }
}

impl<T> Items<'_, T> {
    /// How it ended: `None` while there may be more, and after an error.
    pub fn ended(&self) -> Option<Ended> {
        self.ended
    }

    /// For a caller that has read all of it, without an error.
    pub(super) fn outcome(&self) -> Ended {
        self.ended.expect("read to the end without an error")
    }
}

impl<T> Iterator for Items<'_, T> {
    type Item = Result<T, QueryError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.failed || self.ended.is_some() {
            return None;
        }
        self.ended = Some(match self.source.next() {
            None => Ended::Complete,
            Some(Err(error)) => match self.bounds.end(error) {
                Ok(ended) => ended,
                Err(error) => {
                    self.failed = true;
                    return Some(Err(error));
                },
            },
            Some(Ok(item)) => match self.bounds.limits.rows {
                Some(rows) if self.given >= rows => Ended::Limited(Limit::Rows(rows)),
                _ => {
                    self.given += 1;
                    return Some(Ok(item));
                },
            },
        });
        None
    }
}

impl<'a> IndexedRead<'a> {
    /// Starts to answer a query, so that a host can show the first row before the last one is known.
    pub fn query(
        mut self,
        query: &str,
        options: QueryOptions,
    ) -> Result<Answering<'a>, QueryError> {
        self.limit_terms(options.limits.memory);
        let query = parse(query, options.base_iri.as_deref())?;
        let bounds = Bounds {
            limits: options.limits,
            cancellation: options.cancellation,
        };
        self.stop.0 = bounds.token();
        let evaluator = bounds.evaluator(self.stop.0.clone());
        run(self, &query, &evaluator, bounds, options.coverage)
    }
}

pub(super) fn parser(base_iri: Option<&str>) -> Result<SparqlParser, String> {
    let parser = SparqlParser::new();
    match base_iri {
        Some(base) => parser.with_base_iri(base).map_err(|e| e.to_string()),
        None => Ok(parser),
    }
}

pub(super) fn parse(query: &str, base_iri: Option<&str>) -> Result<Query, QueryError> {
    parser(base_iri)
        .map_err(QueryError::Base)?
        .parse_query(query)
        .map_err(|error| QueryError::Syntax(Box::new(error.into())))
}

pub(super) fn start<'a>(
    dataset: impl QueryableDataset<'a>,
    query: &str,
    options: QueryOptions,
) -> Result<Answering<'a>, QueryError> {
    let query = parse(query, options.base_iri.as_deref())?;
    let bounds = Bounds {
        limits: options.limits,
        cancellation: options.cancellation,
    };
    let evaluator = bounds.evaluator(bounds.token());
    run(dataset, &query, &evaluator, bounds, options.coverage)
}

pub(super) fn run<'a>(
    dataset: impl QueryableDataset<'a>,
    query: &Query,
    evaluator: &QueryEvaluator,
    bounds: Bounds,
    coverage: CoverageNote,
) -> Result<Answering<'a>, QueryError> {
    let results = evaluator
        .prepare(query)
        .execute(dataset)
        .map_err(|error| bounds.error(error))?;
    let answer = match results {
        QueryResults::Solutions(solutions) => Answer::Rows(Rows {
            variables: solutions.variables().to_vec(),
            rows: items(
                solutions.map(|row| row.map(|r| r.values().to_vec())),
                bounds,
            ),
        }),
        QueryResults::Boolean(value) => Answer::Boolean(value),
        QueryResults::Graph(triples) => Answer::Graph(items(triples, bounds)),
    };
    Ok(Answering { answer, coverage })
}

fn items<'a, T>(
    source: impl Iterator<Item = Result<T, QueryEvaluationError>> + 'a,
    bounds: Bounds,
) -> Items<'a, T> {
    Items {
        source: Box::new(source),
        bounds,
        given: 0,
        failed: false,
        ended: None,
    }
}

impl Answering<'_> {
    /// Works out the whole answer.
    pub fn finish(self) -> Result<Answered, QueryError> {
        let (answer, ended) = match self.answer {
            Answer::Rows(Rows {
                variables,
                mut rows,
            }) => {
                let all = rows.by_ref().collect::<Result<_, _>>()?;
                let answer = Answer::Rows(Rows {
                    variables,
                    rows: all,
                });
                (answer, rows.outcome())
            },
            Answer::Boolean(value) => (Answer::Boolean(value), Ended::Complete),
            Answer::Graph(mut triples) => {
                let quads = triples
                    .by_ref()
                    .map(|triple| Ok((triple?.in_graph(GraphName::DefaultGraph), true)))
                    .collect::<Result<Vec<_>, QueryError>>()?;
                let answer = Answer::Graph(IndexedDataset::from_quads(quads));
                (answer, triples.outcome())
            },
        };
        Ok(Answered {
            answer,
            coverage: self.coverage,
            ended,
        })
    }
}

impl Answered {
    /// The answer as a table of text, with a name for each column. An `ASK` is one cell, and a graph
    /// has a row for each statement.
    pub fn table(&self, text: impl Fn(&Term) -> String) -> (Vec<String>, Vec<Vec<Option<String>>>) {
        match &self.answer {
            Answer::Rows(Rows { variables, rows }) => (
                variables.iter().map(|v| v.as_str().to_owned()).collect(),
                rows.iter()
                    .map(|row| row.iter().map(|term| term.as_ref().map(&text)).collect())
                    .collect(),
            ),
            Answer::Boolean(value) => (
                vec!["result".to_owned()],
                vec![vec![Some(text(&oxrdf::Literal::from(*value).into()))]],
            ),
            Answer::Graph(graph) => (
                ["subject", "predicate", "object"]
                    .map(str::to_owned)
                    .to_vec(),
                graph
                    .quads(View::Live)
                    .map(|quad| {
                        [quad.subject.into(), quad.predicate.into(), quad.object]
                            .map(|term: Term| Some(text(&term)))
                            .to_vec()
                    })
                    .collect(),
            ),
        }
    }
}

/// An IRI, the value of a literal, or `_:` and a label. The type and the language of a literal are
/// lost, and an IRI looks like a literal with the same characters.
pub fn plain_text(term: &Term) -> String {
    match term {
        Term::NamedNode(n) => n.as_str().to_owned(),
        Term::Literal(l) => l.value().to_owned(),
        Term::BlankNode(_) | Term::Triple(_) => term.to_string(),
    }
}

#[cfg(test)]
#[path = "answer_tests.rs"]
mod tests;
