//! Queries with `SERVICE` clauses, which ask servers of other people. Nothing here opens a connection: the query
//! pauses with its requests, the host carries them out, and the query goes on with the responses.
//!
//! A server is asked only with a [`Grant`]. It gets the text of its clause and, for the variables that the grant
//! names, those values from the graph here that the rest of the query leaves over.

use std::convert::Infallible;
use std::fmt;

use oxrdf::{NamedNode, Variable};
use oxsdatatypes::DateTime;
use spargebra::algebra::Expression;
use spargebra::term::NamedNodePattern;
use spargebra::vocab::sparql as op;
use web_time::Instant;

use super::Row;
use super::answer::{Answering, Bounds, QueryError, QueryOptions, parse};
use crate::acquire::remote::{Grant, Request, Response};
use crate::dataset::IndexedRead;

mod algebra;
mod asking;
mod clauses;
mod context;
mod tables;
mod work;

use algebra::{each_expression_mut, settle, visible};
use asking::Question;
use clauses::{candidates, nameless, number, put};
use tables::{Tables, made_up};
use work::{Work, pattern_mut};

#[derive(Clone, Default)]
pub struct FederatedOptions {
    /// The time limit also counts while the query waits for responses.
    pub query: QueryOptions,
    /// The first one for a server counts.
    pub grants: Vec<Grant>,
    pub limits: ServiceLimits,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ServiceLimits {
    /// How many rows of values go into one request. A blank node in the responses to two requests counts as two.
    pub rows_per_request: usize,
    /// How many rows of values one clause may send to one server. With more, the query fails.
    pub rows_sent: usize,
    /// For the bodies of all responses together.
    pub bytes_received: Option<usize>,
}

impl Default for ServiceLimits {
    fn default() -> Self {
        Self {
            rows_per_request: 100,
            rows_sent: 10_000,
            bytes_received: Some(64 << 20),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Endpoint {
    Named(NamedNode),
    /// Its values are the servers.
    Variable(Variable),
}

/// A server that a query wants to ask.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Service {
    pub endpoint: Endpoint,
    /// Not we but this server asks it. Both need a grant, also for a value.
    pub through: Option<Endpoint>,
    /// The query goes on without its answer.
    pub silent: bool,
    /// The variables whose values from the graph here could make the question smaller.
    pub values: Vec<Variable>,
}

/// What a server was asked for one clause.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    pub endpoint: NamedNode,
    pub requests: usize,
    /// The variables whose values were sent, and how many rows of them.
    pub values: Vec<Variable>,
    pub sent: usize,
    /// How many rows came back for them.
    pub received: usize,
    /// Why there is no answer. The query went on because the clause is `SILENT`.
    pub failed: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FederatedError {
    Query(QueryError),
    /// These servers may not be asked, and nothing was sent to them.
    NotGranted(Vec<NamedNode>),
    Unsupported(String),
    /// The server did not answer, or not this question.
    Service {
        endpoint: NamedNode,
        reason: String,
    },
    /// There are more rows of values than [`ServiceLimits::rows_sent`].
    TooManyRows {
        endpoint: NamedNode,
        limit: usize,
    },
    /// The responses, up to one of this server, are larger than [`ServiceLimits::bytes_received`].
    TooLarge {
        endpoint: NamedNode,
        limit: usize,
    },
}

impl fmt::Display for FederatedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Query(error) => error.fmt(f),
            Self::NotGranted(endpoints) => {
                f.write_str("no permission to ask ")?;
                let names: Vec<_> = endpoints.iter().map(NamedNode::to_string).collect();
                f.write_str(&names.join(", "))
            },
            Self::Unsupported(reason) => f.write_str(reason),
            Self::Service { endpoint, reason } => write!(f, "no answer from {endpoint}: {reason}"),
            Self::TooManyRows { endpoint, limit } => {
                write!(f, "more than {limit} rows of values for {endpoint}")
            },
            Self::TooLarge { endpoint, limit } => {
                write!(f, "more than {limit} bytes of responses, at {endpoint}")
            },
        }
    }
}

impl std::error::Error for FederatedError {}

impl From<QueryError> for FederatedError {
    fn from(error: QueryError) -> Self {
        Self::Query(error)
    }
}

pub enum FederatedStep {
    Ready(Federated),
    Needs(Box<PausedQuery>),
}

/// A query that waits for the responses to its requests.
pub struct PausedQuery {
    work: Work,
    clause: usize,
    questions: Vec<Question>,
    /// Those of the clause that need no server.
    rows: Vec<Row>,
}

/// A query whose servers have all answered.
pub struct Federated(Box<Work>);

/// The servers that a query wants to ask, so that a host can ask the person first. A variable gets its values only
/// when the query runs.
pub fn services(query: &str, base_iri: Option<&str>) -> Result<Vec<Service>, FederatedError> {
    let mut query = parse(query, base_iri)?;
    let pattern = pattern_mut(&mut query);
    let mut clauses = number(pattern)?;
    let mut found = Vec::new();
    while clauses.iter().any(|clause| !clause.answered) {
        let Ok(()) = settle(pattern, None, &mut |part| {
            Ok::<_, Infallible>(Some(made_up(&visible(&part))))
        });
        let next = candidates(pattern, &clauses).next();
        let (index, known) = next.ok_or_else(|| nameless(&clauses))?;
        let clause = &mut clauses[index];
        clause.answered = true;
        let service = Service {
            endpoint: Endpoint::from(&clause.endpoint),
            through: None,
            silent: clause.silent,
            values: clause.shared(&known).into_iter().collect(),
        };
        let further = clause.further.iter().map(|endpoint| Service {
            endpoint: Endpoint::Named(endpoint.clone()),
            through: Some(service.endpoint.clone()),
            ..service.clone()
        });
        let further: Vec<_> = further.collect();
        found.push(service);
        found.extend(further);
        put(pattern, &clause.name, made_up(&clause.columns()));
    }
    Ok(found)
}

pub fn sparql_federated_on(
    read: IndexedRead,
    query: &str,
    options: FederatedOptions,
) -> Result<FederatedStep, FederatedError> {
    let base_iri = options.query.base_iri.as_deref();
    // It refuses a query that could not go on later.
    services(query, base_iri)?;
    let base = parse(query, None).ok();
    let base = base.and_then(|query| query.base_iri().cloned());
    let mut query = parse(query, base_iri)?;
    let pattern = pattern_mut(&mut query);
    let clauses = number(pattern)?;
    // It has to be the same moment in each step.
    let now = DateTime::now();
    each_expression_mut(pattern, &mut |expression| {
        if matches!(expression, Expression::FunctionCall(name, _) if *name==op::NOW) {
            *expression = Expression::Literal(now.into());
        }
    });
    let bounds = Bounds {
        limits: options.query.limits,
        cancellation: options.query.cancellation,
    };
    let work = Work {
        read,
        query,
        base,
        clauses,
        grants: options.grants,
        limits: options.limits,
        token: bounds.token(),
        end: bounds
            .limits
            .time
            .and_then(|time| Instant::now().checked_add(time)),
        bounds,
        coverage: options.query.coverage,
        tables: Tables::default(),
        unsettled: Vec::new(),
        received: 0,
        calls: Vec::new(),
    };
    let named = work.clauses.iter().flat_map(|clause| {
        let own = match &clause.endpoint {
            NamedNodePattern::NamedNode(name) => Some(name),
            NamedNodePattern::Variable(_) => None,
        };
        own.into_iter().chain(&clause.further)
    });
    work.check_granted(named)?;
    work.go_on()
}

impl PausedQuery {
    /// They can all be carried out at the same time.
    pub fn requests(&self) -> impl Iterator<Item = &Request> {
        self.questions.iter().flat_map(Question::requests)
    }

    /// What is left of [`ServiceLimits::bytes_received`]. A host can stop reading there.
    #[must_use]
    pub fn bytes_left(&self) -> Option<usize> {
        let limit = self.work.limits.bytes_received?;
        Some(limit.saturating_sub(self.work.received))
    }

    /// Takes one response for each request, in the same order, or why there is none.
    pub fn resume(
        self,
        responses: impl IntoIterator<Item = Result<Response, String>>,
    ) -> Result<FederatedStep, FederatedError> {
        let Self {
            mut work,
            clause,
            questions,
            mut rows,
        } = self;
        let mut responses = responses.into_iter();
        for question in questions {
            rows.append(&mut work.read_answers(clause, question, &mut responses)?);
        }
        work.answer(clause, rows);
        work.go_on()
    }
}

impl Federated {
    /// Starts to answer the query. The coverage note names the servers that gave no answer.
    pub fn answer(&self) -> Result<Answering<'_>, QueryError> {
        let work = &self.0;
        work.run(&work.query, work.bounds.clone())
    }

    #[must_use]
    pub fn calls(&self) -> &[Call] {
        &self.0.calls
    }
}

impl From<&NamedNodePattern> for Endpoint {
    fn from(endpoint: &NamedNodePattern) -> Self {
        match endpoint {
            NamedNodePattern::NamedNode(name) => Self::Named(name.clone()),
            NamedNodePattern::Variable(variable) => Self::Variable(variable.clone()),
        }
    }
}
