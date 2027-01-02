//! What a server is asked, and what its answer is worth.

use std::collections::HashSet;
use std::fmt;
use std::iter;

use oxiri::Iri;
use oxrdf::{Term, Variable};
use spargebra::algebra::{Expression, QueryExpression};
use spargebra::vocab::sparql as op;

use super::algebra::{Names, Part, any_there, certain, steady_there, visible};
use super::clauses::Clause;
use super::work::{Work, no_answer};
use super::{Call, FederatedError};
use crate::acquire::remote::{Grant, RemoteDataset, Request, Response};
use crate::query::{Answer, Row, Rows};

/// What one server is asked for one clause.
pub(super) struct Question {
    call: Call,
    asked: Vec<Asked>,
}

struct Asked {
    request: Request,
    /// The values that it asks about, for the variables of the call.
    values: HashSet<Vec<Term>>,
}

impl Question {
    pub fn requests(&self) -> impl Iterator<Item = &Request> {
        self.asked.iter().map(|asked| &asked.request)
    }
}

impl Clause {
    /// The variables whose values from here make the question smaller. Each row of the server has a value for all
    /// of them.
    pub(super) fn shared(&self, known: &QueryExpression) -> Names {
        &certain(&self.pattern) & &visible(known)
    }
}

impl Work {
    /// `None` if nothing in the graph here could go with an answer.
    pub(super) fn question(
        &self,
        clause: &Clause,
        grant: &Grant,
        known: QueryExpression,
    ) -> Result<Option<Question>, FederatedError> {
        let further = clause.further.iter().map(|further| self.grant(further));
        let grants: Vec<_> = iter::once(Some(grant)).chain(further).collect();
        let granted = |name: &Variable| {
            let allows = |grant: &Option<&Grant>| grant.is_some_and(|g| g.values().contains(name));
            grants.iter().all(allows)
        };
        let shared = clause.shared(&known);
        let names: Vec<_> = shared
            .iter()
            .filter(|name| granted(name))
            .cloned()
            .collect();
        let limit = self.limits.rows_sent;
        // Without a value to send, it only matters whether there is a row at all.
        let enough = if names.is_empty() {
            1
        } else {
            limit.saturating_add(1)
        };
        let all = clause.silent.then(|| known.clone());
        let rows = self.distinct(without_nodes(known, &shared), names.clone(), enough)?;
        let nothing = rows.is_empty();
        if nothing {
            // The rows that are left out stay in the answer if a silent clause gets none.
            let Some(all) = all else { return Ok(None) };
            if self.distinct(all, Vec::new(), 1)?.is_empty() {
                return Ok(None);
            }
        }
        if !names.is_empty() && rows.len() > limit {
            let endpoint = grant.endpoint().clone();
            return Err(FederatedError::TooManyRows { endpoint, limit });
        }

        let everywhere = |column: &usize| rows.iter().all(|row| sendable(row[*column].as_ref()));
        let columns: Vec<_> = (0..names.len()).filter(everywhere).collect();
        let mut seen = HashSet::new();
        let rows: Vec<Vec<Term>> = rows
            .into_iter()
            .map(|row| columns.iter().filter_map(|&c| row[c].clone()).collect())
            .filter(|row: &Vec<_>| seen.insert(row.clone()))
            .collect();

        let size = self.limits.rows_per_request.max(1);
        let fits = rows.len() <= size || steady_there(&clause.pattern);
        let (values, blocks) = if fits && !columns.is_empty() && !nothing {
            let values = columns.iter().map(|&column| names[column].clone());
            (values.collect(), rows.chunks(size).collect())
        } else {
            (Vec::new(), vec![&[][..]])
        };
        let asked = blocks.iter().map(|&rows| {
            let text = Text {
                base: self.base.as_ref(),
                pattern: &clause.pattern,
                names: &values,
                rows,
                nothing,
            };
            Asked {
                request: grant.query(&text.to_string(), &RemoteDataset::default()),
                values: rows.iter().cloned().collect(),
            }
        });
        let asked: Vec<_> = asked.collect();
        let call = Call {
            endpoint: grant.endpoint().clone(),
            requests: asked.len(),
            sent: blocks.iter().map(|rows| rows.len()).sum(),
            values,
            received: 0,
            failed: None,
        };
        Ok(Some(Question { call, asked }))
    }

    /// The rows that the server has for the clause.
    pub(super) fn read_answers(
        &mut self,
        clause: usize,
        question: Question,
        responses: &mut dyn Iterator<Item = Result<Response, String>>,
    ) -> Result<Vec<Row>, FederatedError> {
        let clause = &self.clauses[clause];
        let Question { mut call, asked } = question;
        let mut all: Result<Vec<Row>, String> = Ok(Vec::new());
        for asked in asked {
            let response = responses.next();
            let response = response.unwrap_or_else(|| Err("there is no response".to_owned()));
            if let Ok(response) = &response {
                self.received = self.received.saturating_add(response.body.len());
                if let Some(limit) = self.limits.bytes_received
                    && self.received > limit
                {
                    let endpoint = call.endpoint;
                    return Err(FederatedError::TooLarge { endpoint, limit });
                }
            }
            all = all.and_then(|mut all| {
                all.append(&mut asked.rows(clause, &call, &response?)?);
                Ok(all)
            });
        }
        match all {
            Ok(rows) => {
                call.received = rows.len();
                self.calls.push(call);
                Ok(rows)
            },
            Err(reason) if clause.silent => {
                let server = Term::from(call.endpoint.clone());
                self.coverage.push(no_answer(&server, &reason));
                call.failed = Some(reason);
                self.calls.push(call);
                Ok(vec![clause.empty_row(&server)])
            },
            Err(reason) => {
                let endpoint = call.endpoint;
                Err(FederatedError::Service { endpoint, reason })
            },
        }
    }
}

impl Asked {
    fn rows(self, clause: &Clause, call: &Call, response: &Response) -> Result<Vec<Row>, String> {
        let answer = self.request.answer(response);
        let Answer::Rows(Rows { variables, rows }) = answer.map_err(|error| error.to_string())?
        else {
            return Err("it has no rows".to_owned());
        };
        let shown = visible(&clause.pattern);
        let mut others = variables.iter().filter(|name| !shown.contains(name));
        if let Some(other) = others.next().filter(|_| !shown.is_empty()) {
            return Err(format!("nobody asked for a column {other}"));
        }
        let sure = certain(&clause.pattern);
        let columns = clause.columns();
        let place = |name: &Variable| columns.iter().position(|column| column == name);
        let places: Vec<_> = variables.iter().map(place).collect();
        let asked: Vec<_> = call.values.iter().filter_map(place).collect();
        let server = columns.iter().position(|name| clause.is_server(name));
        let endpoint = Term::from(call.endpoint.clone());

        let mut kept = Vec::new();
        for values in rows {
            let mut row: Row = vec![None; columns.len()];
            for (place, value) in places.iter().zip(values) {
                if let Some(place) = place {
                    row[*place] = value;
                }
            }
            let mut cells = columns.iter().zip(&row);
            if let Some((name, _)) = cells.find(|(name, v)| v.is_none() && sure.contains(name)) {
                return Err(format!("it has a row without a value for {name}"));
            }
            // A server that does not read `VALUES` gives the same rows to each request.
            let about: Vec<_> = asked
                .iter()
                .filter_map(|&place| row[place].clone())
                .collect();
            if !asked.is_empty() && !self.values.contains(&about) {
                continue;
            }
            if let Some(server) = server
                && *row[server].get_or_insert_with(|| endpoint.clone()) != endpoint
            {
                continue;
            }
            kept.push(row);
        }
        Ok(kept)
    }
}

/// Leaves out each row that has a blank node where the server has a value: it can't be the same node.
fn without_nodes(known: QueryExpression, shared: &Names) -> QueryExpression {
    shared.iter().fold(known, |inner, name| {
        let open = Expression::FunctionCall(op::LOGICAL_NOT, vec![Expression::Bound(name.clone())]);
        let node = Expression::FunctionCall(op::IS_BLANK, vec![name.clone().into()]);
        let other = Expression::FunctionCall(op::LOGICAL_NOT, vec![node]);
        QueryExpression::Filter {
            expr: Expression::Or(Box::new(open), Box::new(other)),
            inner: Box::new(inner),
        }
    })
}

/// Whether every server can read this value, and nothing in it ends the place in the query where it stands.
fn sendable(value: Option<&Term>) -> bool {
    let iri = |iri: &str| iri.chars().all(|c| c > ' ' && !r#"<>"{}|^`\"#.contains(c));
    let word =
        |word: &str, right: fn(&u8) -> bool| !word.is_empty() && word.bytes().all(|b| right(&b));
    match value {
        Some(Term::NamedNode(name)) => iri(name.as_str()),
        Some(Term::Literal(literal)) => {
            let mut parts = literal
                .language()
                .into_iter()
                .flat_map(|tag| tag.split('-'));
            parts
                .next()
                .is_none_or(|part| word(part, u8::is_ascii_alphabetic))
                && parts.all(|part| word(part, u8::is_ascii_alphanumeric))
                && literal.direction().is_none()
                && iri(literal.datatype().as_str())
        },
        _ => false,
    }
}

/// The query for one request.
struct Text<'a> {
    base: Option<&'a Iri<oxstr::OxString>>,
    pattern: &'a QueryExpression,
    names: &'a [Variable],
    rows: &'a [Vec<Term>],
    /// Whether it only matters that there is an answer.
    nothing: bool,
}

impl fmt::Display for Text<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let makes_names = any_there(self.pattern, &mut |part| {
            matches!(
                part,
                Part::Expression(Expression::FunctionCall(name, _)) if *name==op::IRI
            )
        });
        if let Some(base) = self.base.filter(|_| makes_names) {
            write!(f, "BASE <{base}> ")?;
        }
        f.write_str("SELECT")?;
        let shown = visible(self.pattern);
        if shown.is_empty() {
            f.write_str(" (1 AS ?row)")?;
        }
        for name in shown {
            write!(f, " {name}")?;
        }
        write!(f, " WHERE {{ {} }}", self.pattern)?;
        if self.nothing {
            return f.write_str(" LIMIT 0");
        }
        if self.names.is_empty() {
            return Ok(());
        }
        f.write_str(" VALUES (")?;
        for name in self.names {
            write!(f, " {name}")?;
        }
        f.write_str(" ) {")?;
        for row in self.rows {
            f.write_str(" (")?;
            for value in row {
                write!(f, " {value}")?;
            }
            f.write_str(" )")?;
        }
        f.write_str(" }")
    }
}
