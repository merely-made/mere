//! The work on a query between its first step and its answer.

use oxiri::Iri;
use oxrdf::{NamedNode, Term, Variable};
use spareval::{CancellationToken, QueryEvaluationError, QueryEvaluator};
use spargebra::Query;
use spargebra::algebra::{Expression, QueryExpression};
use spargebra::term::NamedNodePattern;
use spargebra::vocab::sparql as op;
use web_time::Instant;

use super::algebra::{settle, visible};
use super::asking::Question;
use super::clauses::{Clause, candidates, nameless, put};
use super::tables::Tables;
use super::{Call, Federated, FederatedError, FederatedStep, PausedQuery, ServiceLimits};
use crate::acquire::remote::Grant;
use crate::dataset::IndexedRead;
use crate::model::{CoverageLayer, CoverageLimit, CoverageNote};
use crate::query::answer::{Answer, Answering, Bounds, Ended, QueryError, run};
use crate::query::{QueryLimits, Row};

pub(super) struct Work {
    pub read: IndexedRead,
    pub query: Query,
    /// The one that the text of the query declares. That of the host stays here.
    pub base: Option<Iri<oxstr::OxString>>,
    pub clauses: Vec<Clause>,
    pub grants: Vec<Grant>,
    pub limits: ServiceLimits,
    pub bounds: Bounds,
    pub token: CancellationToken,
    /// The token looks at the clock too seldom to see that a host has waited too long.
    pub end: Option<Instant>,
    pub coverage: CoverageNote,
    pub tables: Tables,
    /// Parts that would give other rows each time, with too many rows to keep them.
    pub unsettled: Vec<QueryExpression>,
    /// Bytes
    pub received: usize,
    pub calls: Vec<Call>,
}

impl Work {
    pub fn go_on(mut self) -> Result<FederatedStep, FederatedError> {
        while self.clauses.iter().any(|clause| !clause.answered) {
            if self.end.is_some_and(|end| Instant::now() >= end) {
                return Err(self.bounds.error(QueryEvaluationError::Cancelled).into());
            }
            self.settle()?;
            let (clause, servers) = self.next()?;
            let (questions, rows) = self.ask(clause, servers)?;
            if !questions.is_empty() {
                return Ok(FederatedStep::Needs(Box::new(PausedQuery {
                    work: self,
                    clause,
                    questions,
                    rows,
                })));
            }
            self.answer(clause, rows);
        }
        Ok(FederatedStep::Ready(Federated(Box::new(self))))
    }

    /// Works out once what would be different each time, so that every step sees the same rows.
    pub fn settle(&mut self) -> Result<(), FederatedError> {
        let mut pattern = std::mem::take(pattern_mut(&mut self.query));
        let limit = self.limits.rows_sent;
        let result = settle(&mut pattern, None, &mut |part| {
            if self.unsettled.contains(&part) {
                return Ok(None);
            }
            let columns: Vec<_> = visible(&part).into_iter().collect();
            let rows = self.rows(part.clone(), columns.clone(), limit.saturating_add(1))?;
            if rows.len() > limit {
                self.unsettled.push(part);
                return Ok(None);
            }
            Ok(Some(self.tables.add(columns, rows)))
        });
        *pattern_mut(&mut self.query) = pattern;
        result
    }

    /// The next clause to ask about, with each of its servers and what is known about the rows there.
    pub fn next(&self) -> Result<(usize, Vec<(Term, QueryExpression)>), FederatedError> {
        for (index, known) in candidates(pattern(&self.query), &self.clauses) {
            let server = match &self.clauses[index].endpoint {
                NamedNodePattern::NamedNode(name) => {
                    return Ok((index, vec![(name.clone().into(), known)]));
                },
                NamedNodePattern::Variable(server) => server,
            };
            let names = vec![server.clone()];
            let values = self.distinct(known.clone(), names, usize::MAX)?;
            let values: Option<Vec<Term>> = values.into_iter().flatten().collect();
            // Where it has no value yet, another clause may bring one.
            let Some(values) = values else { continue };
            let servers = values.into_iter().map(|value| {
                let known = match &value {
                    Term::NamedNode(name) => QueryExpression::Filter {
                        expr: Expression::FunctionCall(
                            op::SAME_TERM,
                            vec![server.clone().into(), name.clone().into()],
                        ),
                        inner: Box::new(known.clone()),
                    },
                    _ => QueryExpression::default(),
                };
                (value, known)
            });
            return Ok((index, servers.collect()));
        }
        Err(nameless(&self.clauses))
    }

    /// The questions for a clause, and those of its rows that need no server.
    pub fn ask(
        &mut self,
        clause: usize,
        servers: Vec<(Term, QueryExpression)>,
    ) -> Result<(Vec<Question>, Vec<Row>), FederatedError> {
        self.check_granted(servers.iter().filter_map(|(server, _)| match server {
            Term::NamedNode(name) => Some(name),
            _ => None,
        }))?;
        let clause = &self.clauses[clause];
        let mut questions = Vec::new();
        let mut rows = Vec::new();
        for (server, known) in servers {
            let grant = match &server {
                Term::NamedNode(name) => self.grant(name),
                _ => None,
            };
            if let Some(grant) = grant {
                questions.extend(self.question(clause, grant, known)?);
                continue;
            }
            if !clause.silent {
                let reason = format!("{server} is not the address of a server");
                return Err(FederatedError::Unsupported(reason));
            }
            let limit = no_answer(&server, "it is not the address of a server");
            self.coverage.push(limit);
            rows.push(clause.empty_row(&server));
        }
        Ok((questions, rows))
    }

    /// Puts the rows of a clause into its place.
    pub fn answer(&mut self, clause: usize, rows: Vec<Row>) {
        let clause = &mut self.clauses[clause];
        clause.answered = true;
        let table = self.tables.add(clause.columns(), rows);
        put(pattern_mut(&mut self.query), &clause.name, table);
    }

    pub fn check_granted<'a>(
        &self,
        endpoints: impl Iterator<Item = &'a NamedNode>,
    ) -> Result<(), FederatedError> {
        let mut missing: Vec<NamedNode> = Vec::new();
        for endpoint in endpoints {
            if self.grant(endpoint).is_none() && !missing.contains(endpoint) {
                missing.push(endpoint.clone());
            }
        }
        if missing.is_empty() {
            Ok(())
        } else {
            Err(FederatedError::NotGranted(missing))
        }
    }

    pub fn grant(&self, endpoint: &NamedNode) -> Option<&Grant> {
        let mut grants = self.grants.iter();
        grants.find(|grant| grant.endpoint() == endpoint)
    }

    pub fn distinct(
        &self,
        pattern: QueryExpression,
        columns: Vec<Variable>,
        limit: usize,
    ) -> Result<Vec<Row>, QueryError> {
        let pattern = QueryExpression::Project {
            inner: Box::new(pattern),
            variables: columns.clone(),
        };
        let pattern = QueryExpression::Distinct {
            inner: Box::new(pattern),
        };
        self.rows(pattern, columns, limit)
    }

    /// The first rows of a pattern about the graph here.
    pub fn rows(
        &self,
        pattern: QueryExpression,
        columns: Vec<Variable>,
        limit: usize,
    ) -> Result<Vec<Row>, QueryError> {
        let pattern = QueryExpression::Project {
            inner: Box::new(pattern),
            variables: columns,
        };
        let query = Query::Select(spargebra::query::SelectQuery {
            dataset: self.query.dataset().cloned(),
            expression: QueryExpression::Slice {
                inner: Box::new(pattern),
                offset: 0,
                limit: Some(limit as u64),
            },
            base_iri: self.query.base_iri().cloned(),
        });
        // The query's limit on rows is for its own answer.
        let limits = QueryLimits {
            rows: None,
            ..self.bounds.limits
        };
        let cancellation = self.bounds.cancellation.clone();
        let answered = self
            .run(
                &query,
                Bounds {
                    limits,
                    cancellation,
                },
            )?
            .finish()?;
        match (answered.answer, answered.ended) {
            (Answer::Rows(rows), Ended::Complete) => Ok(rows.rows),
            (_, Ended::Limited(limit)) => Err(QueryError::Limited(limit)),
            _ => Err(QueryError::Cancelled),
        }
    }

    pub fn run(&self, query: &Query, bounds: Bounds) -> Result<Answering<'_>, QueryError> {
        let mut read = self.read.read();
        read.limit_terms(bounds.limits.memory);
        let evaluator = self.evaluator();
        run(read, query, &evaluator, bounds, self.coverage.clone())
    }

    pub fn evaluator(&self) -> QueryEvaluator {
        self.tables
            .known_to(self.bounds.evaluator(self.token.clone()))
    }
}

pub(super) fn no_answer(server: &Term, reason: &str) -> CoverageLimit {
    let reason = format!("no answer from {server}: {reason}");
    CoverageLimit::new(CoverageLayer::Residency, reason)
}

pub(super) fn pattern(query: &Query) -> &QueryExpression {
    match query {
        Query::Select(q) => &q.expression,
        Query::Construct(q) => &q.expression,
        Query::Describe(q) => &q.pattern,
        Query::Ask(q) => &q.expression,
    }
}

pub(super) fn pattern_mut(query: &mut Query) -> &mut QueryExpression {
    match query {
        Query::Select(q) => &mut q.expression,
        Query::Construct(q) => &mut q.expression,
        Query::Describe(q) => &mut q.pattern,
        Query::Ask(q) => &mut q.expression,
    }
}
