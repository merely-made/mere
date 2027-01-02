//! Compares an answer with what a test expects.

use std::path::Path;

use spargebra::Query;
use spargebra::algebra::QueryExpression;

use crate::manifest::test_base;
use crate::rdf::{Fmt, isomorphic, parse_rdf};
use crate::report::Outcome;

const UNREAD: &str = "unsupported result file type";

pub(crate) struct Table {
    pub(crate) variables: Vec<String>,
    pub(crate) rows: Vec<Vec<Option<oxrdf::Term>>>,
}

pub(crate) enum Got {
    Rows(Table),
    Boolean(bool),
    Graph(oxrdf::Dataset),
}

/// How the rows of an answer must agree with those of the test.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Rows {
    AnyOrder,
    InOrder,
    /// Each at least once and not more often, as `REDUCED` lets it be.
    Reduced,
}

impl Rows {
    pub(crate) fn of(query: &Query, reduced: bool) -> Self {
        fn is_sorted(pattern: &QueryExpression) -> bool {
            match pattern {
                QueryExpression::OrderBy { .. } => true,
                QueryExpression::Project { inner, .. }
                | QueryExpression::Distinct { inner }
                | QueryExpression::Slice { inner, .. } => is_sorted(inner),
                _ => false,
            }
        }
        match query {
            _ if reduced => Self::Reduced,
            Query::Select(q) if is_sorted(&q.expression) => Self::InOrder,
            _ => Self::AnyOrder,
        }
    }
}

pub(crate) fn fmt_of_path(p: &Path) -> Option<Fmt> {
    match p.extension()?.to_str()? {
        "ttl" => Some(Fmt::Turtle),
        "nt" => Some(Fmt::NTriples),
        "nq" => Some(Fmt::NQuads),
        "trig" => Some(Fmt::TriG),
        "rdf" | "xml" => Some(Fmt::Xml),
        _ => None,
    }
}

fn norm(term: oxrdf::Term) -> oxrdf::Term {
    use oxrdf::Term;
    if let Term::Literal(l) = &term {
        let dt = l.datatype().as_str();
        if let Some(local) = dt.strip_prefix("http://www.w3.org/2001/XMLSchema#")
            && matches!(local, "integer" | "decimal" | "double" | "float")
            && let Ok(v) = l.value().trim_start_matches('+').parse::<f64>()
        {
            return Term::Literal(oxrdf::Literal::new_typed_unchecked(
                format!("{v:?}"),
                l.datatype().clone(),
            ));
        }
    }
    term
}

fn rows_dataset(
    vars: &[String],
    rows: impl Iterator<Item = Vec<Option<oxrdf::Term>>>,
    in_order: bool,
) -> oxrdf::Dataset {
    let mut ds = oxrdf::Dataset::new();
    for (i, row) in rows.enumerate() {
        let subject = oxrdf::BlankNode::new(format!("row{i}")).unwrap();
        for (var, value) in vars.iter().zip(row) {
            if let Some(value) = value.map(norm) {
                let pred = oxrdf::NamedNode::new(format!("urn:var:{var}")).unwrap();
                ds.insert(oxrdf::Quad::new(
                    subject.clone(),
                    pred,
                    value,
                    oxrdf::GraphName::DefaultGraph,
                ));
            }
        }
        let place = if in_order {
            i.to_string()
        } else {
            String::new()
        };
        ds.insert(oxrdf::Quad::new(
            subject,
            oxrdf::NamedNode::new("urn:row").unwrap(),
            oxrdf::Literal::from(place),
            oxrdf::GraphName::DefaultGraph,
        ));
    }
    ds
}

pub(crate) fn read_results(
    format: sparesults::QueryResultsFormat,
    bytes: &[u8],
) -> Result<Got, String> {
    use sparesults::{QueryResultsParser, SliceQueryResultsParserOutput};
    match QueryResultsParser::from_format(format).for_slice(bytes) {
        Ok(SliceQueryResultsParserOutput::Solutions(sols)) => {
            let variables: Vec<String> =
                sols.variables().iter().map(|v| v.as_str().into()).collect();
            let mut rows = Vec::new();
            for s in sols {
                let s = s.map_err(|e| e.to_string())?;
                rows.push(
                    variables
                        .iter()
                        .map(|v| s.get(v.as_str()).cloned())
                        .collect(),
                );
            }
            Ok(Got::Rows(Table { variables, rows }))
        },
        Ok(SliceQueryResultsParserOutput::Boolean(value)) => Ok(Got::Boolean(value)),
        Err(err) => Err(err.to_string()),
    }
}

fn results_format(res: &Path) -> Option<sparesults::QueryResultsFormat> {
    use sparesults::QueryResultsFormat;
    match res.extension().and_then(|x| x.to_str()).unwrap_or("") {
        "srx" => Some(QueryResultsFormat::Xml),
        "srj" => Some(QueryResultsFormat::Json),
        "tsv" => Some(QueryResultsFormat::Tsv),
        _ => None,
    }
}

/// Compares an answer with the file that the test expects.
pub(crate) fn judge(root: &Path, res: &Path, got: &Got, rows: Rows) -> Result<(), String> {
    let bytes = std::fs::read(res).map_err(|e| e.to_string())?;
    let want = match (got, results_format(res)) {
        (Got::Graph(_), _) => {
            let fmt = fmt_of_path(res).ok_or(UNREAD)?;
            Got::Graph(parse_rdf(fmt, &bytes, &test_base(root, res))?)
        },
        (_, Some(format)) => read_results(format, &bytes)
            .map_err(|err| format!("expected result unparseable: {err}"))?,
        (_, None) => {
            let fmt = fmt_of_path(res).ok_or(UNREAD)?;
            result_set(&parse_rdf(fmt, &bytes, &test_base(root, res))?).ok_or(UNREAD)?
        },
    };
    match (got, want) {
        (Got::Rows(got), Got::Rows(want)) => same_rows(got, &want, rows),
        (Got::Boolean(got), Got::Boolean(want)) if *got == want => Ok(()),
        (Got::Graph(got), Got::Graph(want)) if isomorphic(got.clone(), want.clone()) => Ok(()),
        _ => Err("results differ from the expected ones".into()),
    }
}

const RESULT_SET: &str = "http://www.w3.org/2001/sw/DataAccess/tests/result-set#";

fn objects(
    graph: &oxrdf::Dataset,
    subject: &oxrdf::NamedOrBlankNode,
    local: &str,
) -> Vec<oxrdf::Term> {
    let predicate = format!("{RESULT_SET}{local}");
    graph
        .quads_for_subject(subject)
        .filter(|quad| quad.predicate.as_str() == predicate)
        .map(|quad| quad.object)
        .collect()
}

/// Reads a table or a yes or no that is written as a graph, as the first SPARQL tests did.
fn result_set(graph: &oxrdf::Dataset) -> Option<Got> {
    use oxrdf::Term;
    let nodes = |subject: &oxrdf::NamedOrBlankNode, local: &str| {
        objects(graph, subject, local)
            .into_iter()
            .filter_map(|object| match object {
                Term::NamedNode(node) => Some(node.into()),
                Term::BlankNode(node) => Some(node.into()),
                _ => None,
            })
            .collect::<Vec<oxrdf::NamedOrBlankNode>>()
    };
    let text = |term: &Term| match term {
        Term::Literal(name) => Some(name.value().to_owned()),
        _ => None,
    };
    let table = graph
        .iter()
        .find(|quad| quad.object.to_string() == format!("<{RESULT_SET}ResultSet>"))?
        .subject;
    if let Some(value) = objects(graph, &table, "boolean").first().and_then(text) {
        return Some(Got::Boolean(value == "true"));
    }
    let variables: Vec<String> = objects(graph, &table, "resultVariable")
        .iter()
        .filter_map(text)
        .collect();
    let mut rows = nodes(&table, "solution")
        .into_iter()
        .map(|solution| {
            let mut row = vec![None; variables.len()];
            for binding in nodes(&solution, "binding") {
                let name = text(objects(graph, &binding, "variable").first()?)?;
                let at = variables.iter().position(|v| *v == name)?;
                row[at] = Some(objects(graph, &binding, "value").first()?.clone());
            }
            let place = objects(graph, &solution, "index");
            let place = place.first().and_then(text);
            Some((place.and_then(|place| place.parse::<usize>().ok()), row))
        })
        .collect::<Option<Vec<_>>>()?;
    rows.sort_by_key(|(place, _)| *place);
    let rows = rows.into_iter().map(|(_, row)| row).collect();
    Some(Got::Rows(Table { variables, rows }))
}

fn same_rows(got: &Table, want: &Table, how: Rows) -> Result<(), String> {
    let columns: Vec<_> = want
        .variables
        .iter()
        .map(|v| got.variables.iter().position(|g| g == v))
        .collect();
    let mut rows: Vec<Vec<_>> = got
        .rows
        .iter()
        .map(|row| {
            columns
                .iter()
                .map(|at| at.and_then(|at| row[at].clone()))
                .collect()
        })
        .collect();
    let mut wanted = want.rows.clone();
    if how == Rows::Reduced {
        let count = |of: &[_], row| of.iter().filter(|&other| other == row).count();
        if let Some(row) = rows
            .iter()
            .find(|&row| count(&rows, row) > count(&wanted, row))
        {
            return Err(format!("too often: {row:?}"));
        }
        for rows in [&mut rows, &mut wanted] {
            rows.sort_by_cached_key(|row| format!("{row:?}"));
            rows.dedup();
        }
    }
    let (mut a, mut b) = (got.variables.clone(), want.variables.clone());
    a.sort();
    b.sort();
    let shown = |rows: &[Vec<Option<oxrdf::Term>>]| {
        let row = rows.first().map(|row| {
            row.iter()
                .map(|t| t.as_ref().map(|t| t.to_string()))
                .collect::<Vec<_>>()
        });
        format!("{} rows {row:?}", rows.len())
    };
    let note = format!(
        "results differ: got {}, want {}",
        shown(&rows),
        shown(&wanted)
    );
    let table =
        |rows: Vec<_>| rows_dataset(&want.variables, rows.into_iter(), how == Rows::InOrder);
    if a == b && isomorphic(table(rows), table(wanted)) {
        Ok(())
    } else {
        Err(note)
    }
}

pub(crate) fn outcome(run: impl FnOnce() -> Result<(), String>) -> Outcome {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
        Ok(Ok(())) => Outcome::Pass,
        Ok(Err(msg)) if msg == UNREAD => {
            Outcome::Skip("expected result in a format the harness does not read")
        },
        Ok(Err(msg)) => Outcome::Fail(msg),
        Err(_) => Outcome::Fail("evaluator panicked".into()),
    }
}

/// The comparison notices what it is there for.
#[test]
fn rows_are_compared_as_the_query_asks() {
    let table = |rows: &[&str]| {
        let row = |value: &&str| vec![Some(oxrdf::Literal::from((*value).to_owned()).into())];
        Table {
            variables: vec!["x".into()],
            rows: rows.iter().map(row).collect(),
        }
    };
    let same = |got: &[&str], want: &[&str], how| same_rows(&table(got), &table(want), how).is_ok();
    assert!(same(&["a", "b"], &["b", "a"], Rows::AnyOrder));
    assert!(!same(&["a", "b"], &["b", "a"], Rows::InOrder));
    assert!(same(&["a", "b"], &["a", "b"], Rows::InOrder));
    assert!(!same(&["a", "a"], &["a"], Rows::AnyOrder));
    assert!(same(&["b", "a"], &["a", "a", "b"], Rows::Reduced));
    assert!(!same(&["a", "b", "b"], &["a", "a", "b"], Rows::Reduced));
    assert!(!same(&["a"], &["a", "b"], Rows::Reduced));
}
