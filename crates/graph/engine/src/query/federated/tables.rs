//! Rows that take the place of a part of a query.

use std::convert::Infallible;
use std::sync::Arc;

use oxiri::Iri;
use oxrdf::{NamedNode, Term, Variable};
use spareval::{QueryEvaluator, QuerySolutionIter, ServiceHandler};
use spargebra::algebra::QueryExpression;
use spargebra::term::{GroundTerm, TriplePattern};

use crate::query::Row;

/// Tables with blank nodes. A query has no way to write them down, so there they are clauses whose server is here.
#[derive(Default)]
pub(super) struct Tables(Vec<Table>);

#[derive(Clone)]
struct Table {
    columns: Arc<[Variable]>,
    rows: Arc<[Row]>,
}

fn ground_term(term: &Term) -> Option<GroundTerm> {
    Some(match term {
        Term::NamedNode(n) => n.clone().into(),
        Term::Literal(l) => l.clone().into(),
        Term::BlankNode(_) => return None,
        Term::Triple(t) => spargebra::term::GroundTriple {
            subject: match &t.subject {
                oxrdf::NamedOrBlankNode::NamedNode(n) => n.clone(),
                _ => return None,
            },
            predicate: t.predicate.clone(),
            object: ground_term(&t.object)?,
        }
        .into(),
    })
}

impl Tables {
    /// The rows as a pattern.
    pub fn add(&mut self, columns: Vec<Variable>, rows: Vec<Row>) -> QueryExpression {
        let ground = |term: &Option<Term>| match term {
            Some(term) => ground_term(term).map(Some),
            None => Some(None),
        };
        let bindings = rows.iter().map(|row| row.iter().map(ground).collect());
        if let Some(bindings) = bindings.collect() {
            return QueryExpression::Values {
                variables: columns,
                bindings,
            };
        }
        let always = |column: &usize| rows.iter().all(|row| row[*column].is_some());
        let (sure, open): (Vec<_>, Vec<_>) = (0..columns.len()).partition(always);
        let sure = any_terms(sure.iter().map(|&column| &columns[column]));
        let shown = open
            .iter()
            .fold(sure, |left, &column| QueryExpression::LeftJoin {
                left: Box::new(left),
                right: Box::new(any_terms([&columns[column]])),
                expression: None,
            });
        let name = name(self.0.len());
        self.0.push(Table {
            columns: columns.into(),
            rows: rows.into(),
        });
        table(name, shown)
    }

    pub fn known_to(&self, evaluator: QueryEvaluator) -> QueryEvaluator {
        let tables = self.0.iter().enumerate();
        tables.fold(evaluator, |evaluator, (number, table)| {
            evaluator.with_service_handler(name(number), table.clone())
        })
    }
}

impl ServiceHandler for Table {
    type Error = Infallible;

    fn handle(
        &self,
        _pattern: &QueryExpression,
        _base_iri: Option<&Iri<oxstr::OxString>>,
    ) -> Result<QuerySolutionIter<'static>, Infallible> {
        let rows = Arc::clone(&self.rows);
        let rows = (0..rows.len()).map(move |row| Ok(rows[row].clone()));
        Ok(QuerySolutionIter::from_tuples(
            Arc::clone(&self.columns),
            rows,
        ))
    }
}

/// Stands for a table that has a value everywhere, in a query that is only looked at.
pub(super) fn made_up<'a>(columns: impl IntoIterator<Item = &'a Variable>) -> QueryExpression {
    table(name(0), any_terms(columns))
}

fn name(number: usize) -> NamedNode {
    NamedNode::new_unchecked(format!("mere:table/{number}"))
}

fn table(name: NamedNode, shown: QueryExpression) -> QueryExpression {
    QueryExpression::Service {
        name: name.into(),
        inner: Box::new(shown),
        silent: false,
    }
}

/// Says that these variables have a value, of any kind.
pub(super) fn any_terms<'a>(variables: impl IntoIterator<Item = &'a Variable>) -> QueryExpression {
    let name = NamedNode::new_unchecked("mere:column");
    let patterns = variables.into_iter().map(|variable| TriplePattern {
        subject: name.clone().into(),
        predicate: name.clone().into(),
        object: variable.clone().into(),
    });
    QueryExpression::Bgp {
        patterns: patterns.collect(),
    }
}
