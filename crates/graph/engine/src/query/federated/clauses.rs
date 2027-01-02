//! The `SERVICE` clauses of a query.

use oxrdf::{NamedNode, Term, Variable};
use spargebra::algebra::QueryExpression;
use spargebra::term::NamedNodePattern;

use super::FederatedError;
use super::algebra::{Part, any_there, asking, each_pattern_mut, visible};
use super::context::known_at;
use super::tables::any_terms;
use crate::query::Row;

/// A `SERVICE` that is not inside of another one.
pub(super) struct Clause {
    /// What it is called in the query until it has an answer.
    pub name: NamedNode,
    pub endpoint: NamedNodePattern,
    pub pattern: QueryExpression,
    pub silent: bool,
    /// The servers that this one would ask.
    pub further: Vec<NamedNode>,
    pub answered: bool,
}

impl Clause {
    /// The columns of its answer.
    pub fn columns(&self) -> Vec<Variable> {
        let mut columns = visible(&self.pattern);
        if let NamedNodePattern::Variable(server) = &self.endpoint {
            columns.insert(server.clone());
        }
        columns.into_iter().collect()
    }

    pub fn is_server(&self, name: &Variable) -> bool {
        matches!(&self.endpoint, NamedNodePattern::Variable(server) if server == name)
    }

    /// The one row of a silent clause whose server gives no answer.
    pub fn empty_row(&self, server: &Term) -> Row {
        let columns = self.columns();
        let value = |column| self.is_server(column).then(|| server.clone());
        columns.iter().map(value).collect()
    }
}

/// Takes the clauses out of a query, in the order of its text, and leaves a name in the place of each.
pub(super) fn number(query: &mut QueryExpression) -> Result<Vec<Clause>, FederatedError> {
    let mut clauses = Vec::new();
    let mut unknown = None;
    each_pattern_mut(query, &mut |pattern| {
        let QueryExpression::Service {
            name,
            inner,
            silent,
        } = pattern
        else {
            return;
        };
        let mut further = Vec::new();
        any_there(inner, &mut |part| {
            match part {
                Part::Pattern(QueryExpression::Service {
                    name: NamedNodePattern::NamedNode(name),
                    ..
                }) if !further.contains(name) => further.push(name.clone()),
                Part::Pattern(QueryExpression::Service {
                    name: NamedNodePattern::Variable(name),
                    ..
                }) => unknown = Some(name.clone()),
                _ => {},
            }
            false
        });
        clauses.push(Clause {
            name: asking(clauses.len()),
            endpoint: name.clone(),
            pattern: inner.as_ref().clone(),
            silent: *silent,
            further,
            answered: false,
        });
        if let NamedNodePattern::Variable(server) = &*name {
            let server = any_terms([server]);
            **inner = QueryExpression::Join {
                left: Box::new(server),
                right: std::mem::take(inner),
            };
        }
        *name = asking(clauses.len() - 1).into();
    });
    match unknown {
        None => Ok(clauses),
        Some(server) => Err(FederatedError::Unsupported(format!(
            "another server would find out by itself which servers {server} are"
        ))),
    }
}

/// The clauses that may be asked about next, each with what is known about its rows.
pub(super) fn candidates<'a>(
    query: &'a QueryExpression,
    clauses: &'a [Clause],
) -> impl Iterator<Item = (usize, QueryExpression)> + 'a {
    let waiting = clauses.iter().enumerate();
    let waiting = waiting.filter(|(_, clause)| !clause.answered);
    waiting.filter_map(|(index, clause)| {
        let known = known_at(query, &clause.name)?;
        let ready = match &clause.endpoint {
            NamedNodePattern::NamedNode(_) => true,
            NamedNodePattern::Variable(server) => visible(&known).contains(server),
        };
        ready.then_some((index, known))
    })
}

pub(super) fn put(query: &mut QueryExpression, clause: &NamedNode, answer: QueryExpression) {
    let mut answer = Some(answer);
    each_pattern_mut(query, &mut |pattern| {
        let found = matches!(
            pattern,
            QueryExpression::Service { name: NamedNodePattern::NamedNode(name), .. } if name == clause
        );
        if found && let Some(answer) = answer.take() {
            *pattern = answer;
        }
    });
}

pub(super) fn nameless(clauses: &[Clause]) -> FederatedError {
    let waiting = clauses.iter().find(|clause| !clause.answered);
    let server = waiting.map_or_else(String::new, |clause| clause.endpoint.to_string());
    FederatedError::Unsupported(format!(
        "{server} should be a server, but not every row has a value for it"
    ))
}
