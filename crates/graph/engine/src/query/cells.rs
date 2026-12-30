//! Incremental SELECT delivery. Only final solutions enter this cursor. Values
//! are committed by CellEnd, rows by RowEnd. Discard an unfinished row on End.
use super::{Bounds, Ended, IndexedRead, Limit, QueryError, QueryOptions, answer::parse};
use oxrdf::{BaseDirection, NamedNodeRef, Term, Variable, vocab::xsd};
use spareval::{QueryResults, SolutionCell};
use std::num::NonZeroUsize;
use std::ops::ControlFlow;

#[derive(Debug)]
pub enum Event<'a> {
    Columns(&'a [Variable]),
    Row,
    Unbound,
    Term(&'a Term),
    Literal {
        datatype: NamedNodeRef<'a>,
        language: Option<&'a str>,
        direction: Option<BaseDirection>,
    },
    Text(&'a str),
    CellEnd,
    RowEnd,
    End(Ended),
}

impl IndexedRead<'_> {
    /// Emit complete UTF-8 characters (at least one per nonempty piece).
    /// The sink controls back pressure; Break cancels. An error is terminal.
    ///
    /// # Errors
    /// Reports parse and evaluation errors. An error terminates the stream;
    /// discard a partial row just as on cancellation.
    pub fn query_cells(
        self,
        query: &str,
        options: QueryOptions,
        piece_bytes: NonZeroUsize,
        mut sink: impl FnMut(Event<'_>) -> ControlFlow<()>,
    ) -> Result<Ended, QueryError> {
        let end = self.visit_cells(query, options, piece_bytes.get().clamp(4, 65536), &mut sink)?;
        let _ = sink(Event::End(end));
        Ok(end)
    }

    fn visit_cells(
        mut self,
        query: &str,
        options: QueryOptions,
        size: usize,
        sink: &mut impl FnMut(Event<'_>) -> ControlFlow<()>,
    ) -> Result<Ended, QueryError> {
        let parsed = parse(query, options.base_iri.as_deref())?;
        let bounds = Bounds {
            limits: options.limits,
            cancellation: options.cancellation,
        };
        self.limit_terms(bounds.limits.memory);
        let token = bounds.token();
        self.stop.0 = token.clone();
        let evaluator = bounds.evaluator(token.clone());
        let mut rows = match evaluator.prepare(&parsed).execute(self) {
            Ok(QueryResults::Solutions(rows)) => rows,
            Ok(_) => {
                return Err(QueryError::Unsuitable(
                    "cell delivery requires SELECT".into(),
                ));
            },
            Err(e) => return bounds.end(e),
        };
        macro_rules! send {
            ($event:expr) => {{
                if token.is_cancelled() {
                    return Ok(bounds.stopped());
                }
                if sink($event).is_break() {
                    return Ok(Ended::Cancelled);
                }
            }};
        }
        send!(Event::Columns(rows.variables()));
        let mut count = 0;
        while let Some(row) = rows.next_cells() {
            let row = match row {
                Ok(r) => r,
                Err(e) => return bounds.end(e),
            };
            if let Some(n) = bounds.limits.rows
                && count >= n
            {
                return Ok(Ended::Limited(Limit::Rows(n)));
            }
            send!(Event::Row);
            for cell in &row {
                let mut rest = match cell {
                    None => {
                        send!(Event::Unbound);
                        ""
                    },
                    Some(SolutionCell::Term(Term::Literal(lit))) => {
                        send!(Event::Literal {
                            datatype: lit.datatype(),
                            language: lit.language(),
                            direction: lit.direction()
                        });
                        lit.value()
                    },
                    Some(SolutionCell::Text(text)) => {
                        send!(Event::Literal {
                            datatype: xsd::STRING,
                            language: None,
                            direction: None
                        });
                        text.as_str()
                    },
                    Some(SolutionCell::Term(other)) => {
                        send!(Event::Term(other));
                        ""
                    },
                };
                while !rest.is_empty() {
                    let mut n = rest.len().min(size);
                    while !rest.is_char_boundary(n) {
                        n -= 1;
                    }
                    send!(Event::Text(&rest[..n]));
                    rest = &rest[n..];
                }
                send!(Event::CellEnd);
            }
            send!(Event::RowEnd);
            count += 1;
        }
        Ok(Ended::Complete)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::query::{Answer, View, sparql_on};
    #[test]
    fn confirmed_only_and_interruption() {
        let data = crate::parse_trig("", None).unwrap();
        let v = "abc🎵".repeat(30000);
        let query = format!(
            r#"SELECT (GROUP_CONCAT(?x;separator="") AS ?all) WHERE {{ VALUES ?x {{ "{v}" "{v}" }} }}"#
        );
        let want = v.repeat(2);
        let Answer::Rows(whole) = sparql_on(&data, &query, View::Live, QueryOptions::default())
            .unwrap()
            .answer
        else {
            panic!()
        };
        assert_eq!(
            whole.rows[0][0],
            Some(oxrdf::Literal::from(want.clone()).into())
        );
        for cancel in [true, false] {
            let mut text = String::new();
            let mut ends = vec![];
            let mut complete = false;
            let outcome = data
                .read(View::Live)
                .query_cells(
                    &query,
                    QueryOptions::default(),
                    NonZeroUsize::new(251).unwrap(),
                    |event| {
                        match event {
                            Event::Text(t) => {
                                text.push_str(t);
                                if cancel {
                                    return ControlFlow::Break(());
                                }
                            },
                            Event::End(e) => ends.push(e),
                            Event::RowEnd => complete = true,
                            _ => {},
                        }
                        ControlFlow::Continue(())
                    },
                )
                .unwrap();
            assert_eq!(ends, vec![outcome]);
            assert_eq!(complete, !cancel);
            if cancel {
                assert_eq!(outcome, Ended::Cancelled);
                assert!(text.len() <= 251);
            } else {
                assert_eq!(text, want);
            }
        }
        for (last, having, missing) in [
            ("3", "", 1),
            ("UNDEF", "", 1),
            ("\"valid\"", "HAVING(COUNT(?x)>2)", 0),
        ] {
            let mut unbound = 0;
            let q = format!(
                r#"SELECT (GROUP_CONCAT(?x) AS ?g) WHERE {{VALUES ?x {{ "first" {last} }} }} {having}"#
            );
            data.read(View::Live)
                .query_cells(&q, QueryOptions::default(), NonZeroUsize::MIN, |event| {
                    match event {
                        Event::Text(_) => panic!(),
                        Event::Unbound => unbound += 1,
                        _ => {},
                    }
                    ControlFlow::Continue(())
                })
                .unwrap();
            assert_eq!(unbound, missing);
        }
    }

    #[test]
    fn typed_text_empty_and_unbound_are_distinct() {
        use oxrdf::{GraphName, Literal, NamedNode, Quad};
        let values = [
            Literal::new_directional_language_tagged_literal(
                "موسيقى".repeat(50),
                "ar",
                BaseDirection::Rtl,
            )
            .unwrap(),
            Literal::new_language_tagged_literal("école", "fr").unwrap(),
            Literal::new_typed_literal("007", xsd::INTEGER),
            Literal::from(""),
        ];
        for lit in values {
            let data = crate::dataset::IndexedDataset::from_quads([(
                Quad::new(
                    NamedNode::new_unchecked("urn:s"),
                    NamedNode::new_unchecked("urn:p"),
                    lit.clone(),
                    GraphName::DefaultGraph,
                ),
                true,
            )]);
            let (mut text, mut opened, mut closed, mut missing) = (String::new(), 0, 0, 0);
            let end = data
                .read(View::Live)
                .query_cells(
                    "SELECT ?v ?unbound WHERE { ?s ?p ?v }",
                    QueryOptions::default(),
                    NonZeroUsize::new(5).unwrap(),
                    |e| {
                        match e {
                            Event::Literal {
                                datatype,
                                language,
                                direction,
                            } => {
                                assert_eq!(
                                    (datatype, language, direction),
                                    (lit.datatype(), lit.language(), lit.direction())
                                );
                                opened += 1;
                            },
                            Event::Text(t) => {
                                assert!(t.len() <= 5);
                                text += t;
                            },
                            Event::Unbound => missing += 1,
                            Event::CellEnd => closed += 1,
                            _ => {},
                        }
                        ControlFlow::Continue(())
                    },
                )
                .unwrap();
            assert_eq!(end, Ended::Complete);
            assert_eq!((opened, missing, closed), (1, 1, 2));
            assert_eq!(text, lit.value());
        }
    }

    #[test]
    fn cancelling_the_last_piece_does_not_commit_the_row() {
        let token = super::super::CancellationToken::new();
        let data = crate::parse_trig("", None).unwrap();
        let options = QueryOptions {
            cancellation: Some(token.clone()),
            ..Default::default()
        };
        let mut seen = false;
        let end = data
            .read(View::Live)
            .query_cells(
                r#"SELECT ("last" AS ?v) WHERE {}"#,
                options,
                NonZeroUsize::new(4).unwrap(),
                |event| {
                    match event {
                        Event::Text("last") => {
                            seen = true;
                            token.cancel();
                        },
                        Event::CellEnd | Event::RowEnd => panic!(),
                        _ => {},
                    }
                    ControlFlow::Continue(())
                },
            )
            .unwrap();
        assert!(seen);
        assert_eq!(end, Ended::Cancelled);
    }
}
