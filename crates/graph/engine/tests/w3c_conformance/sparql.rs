use std::path::Path;

use crate::answers;
use crate::manifest::{Entry, local, rel, test_base};
use crate::rdf::{Fmt, isomorphic, parse_rdf};
use crate::report::{Outcome, Report};
use crate::update::{update_control, update_eval};

pub(crate) fn run_sparql(root: &Path, entries: &[Entry], report: &mut Report) {
    use spargebra::SparqlParser;
    for e in entries {
        let manifest = rel(root, e.manifest.parent().unwrap_or(&e.manifest));
        let kind = e.kinds.first().map(String::as_str).unwrap_or("");
        let id = local(&e.id);
        let positive = kind.starts_with("Positive");
        let update = kind.contains("Update");
        let syntax = (kind.starts_with("Positive") || kind.starts_with("Negative"))
            && kind.contains("Syntax");
        let mut indexed_out = None;
        let mut engine_out = None;
        let (category, parser_out) = if syntax {
            let out = match e.action.as_ref().map(std::fs::read) {
                Some(Ok(bytes)) => {
                    let text = String::from_utf8_lossy(&bytes).into_owned();
                    let base = test_base(root, e.action.as_ref().unwrap());
                    let parser = SparqlParser::new().with_base_iri(base).unwrap();
                    let r = if update {
                        parser.parse_update(&text).map(|_| ())
                    } else {
                        parser.parse_query(&text).map(|_| ())
                    };
                    match (r, positive) {
                        (Ok(()), true) | (Err(_), false) => Outcome::Pass,
                        (Err(err), true) => Outcome::Fail(format!("rejected: {err}")),
                        (Ok(()), false) => Outcome::Fail("accepted".into()),
                    }
                },
                _ => Outcome::Fail("action file unreadable".into()),
            };
            ("syntax", out)
        } else if kind == "QueryEvaluationTest" {
            let (parser_out, out, engine) = query_eval(root, e);
            indexed_out = Some(out);
            engine_out = Some(engine);
            ("query-eval", parser_out)
        } else if kind == "UpdateEvaluationTest" {
            indexed_out = Some(update_eval(root, e, load));
            engine_out = Some(update_eval(root, e, load_engine));
            (
                "update-eval",
                Outcome::Skip(
                    "no update executor in the dependencies (spareval runs queries and DELETE/INSERT deltas only)",
                ),
            )
        } else if kind == "CSVResultFormatTest" {
            engine_out = Some(answers::csv(root, e));
            (
                "results-format",
                Outcome::Skip("the engine layer writes the results"),
            )
        } else {
            (
                "other",
                Outcome::Skip("protocol and service tests are out of scope"),
            )
        };
        report.record("parser", &manifest, category, &id, parser_out);
        report.record(
            "indexed",
            &manifest,
            category,
            &id,
            indexed_out.unwrap_or(Outcome::Skip(
                "the indexed layer evaluates queries and updates; syntax is the parser layer's",
            )),
        );
        report.record(
            "engine",
            &manifest,
            category,
            &id,
            engine_out.unwrap_or(Outcome::Skip(
                "the engine layer evaluates queries and updates over its dataset entry points and writes the results; syntax is the parser layer's",
            )),
        );
        report.record(
            "adapter",
            &manifest,
            category,
            &id,
            Outcome::Skip("sparql() makes the same SparqlParser call (no base IRI), then evaluates SELECT and ASK over a kernel Graph; no separate syntax or update entry point"),
        );
    }
    update_control(root, entries, load);
}

fn fmt_of_path(p: &Path) -> Option<Fmt> {
    match p.extension()?.to_str()? {
        "ttl" => Some(Fmt::Turtle),
        "nt" => Some(Fmt::NTriples),
        "nq" => Some(Fmt::NQuads),
        "trig" => Some(Fmt::TriG),
        "rdf" | "xml" => Some(Fmt::Xml),
        _ => None,
    }
}

fn load(root: &Path, path: &Path, named: bool) -> Result<oxrdf::Dataset, String> {
    load_with(root, path, named, parse_rdf)
}

pub(crate) fn load_engine(root: &Path, path: &Path, named: bool) -> Result<oxrdf::Dataset, String> {
    load_with(root, path, named, crate::rdf::engine_parse)
}

type Parse = fn(Fmt, &[u8], &str) -> Result<oxrdf::Dataset, String>;

pub(crate) type Loader = fn(&Path, &Path, bool) -> Result<oxrdf::Dataset, String>;

fn load_with(
    root: &Path,
    path: &Path,
    named: bool,
    parse: Parse,
) -> Result<oxrdf::Dataset, String> {
    let fmt = fmt_of_path(path).ok_or("unrecognised data format")?;
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let base = test_base(root, path);
    let ds = parse(fmt, &bytes, &base)?;
    if !named {
        return Ok(ds);
    }
    let graph = oxrdf::NamedNode::new(base).map_err(|e| e.to_string())?;
    let mut out = oxrdf::Dataset::new();
    for q in ds.iter() {
        let q = q.into_owned();
        out.insert(&oxrdf::Quad::new(
            q.subject,
            q.predicate,
            q.object,
            oxrdf::GraphName::NamedNode(graph.clone()),
        ));
    }
    Ok(out)
}

fn norm(term: oxrdf::Term) -> oxrdf::Term {
    use oxrdf::Term;
    if let Term::Literal(l) = &term {
        let dt = l.datatype().as_str();
        if let Some(local) = dt.strip_prefix("http://www.w3.org/2001/XMLSchema#")
            && matches!(local, "integer" | "decimal" | "double" | "float")
            && let Ok(v) = l.value().trim_start_matches('+').parse::<f64>()
        {
            return Term::Literal(oxrdf::Literal::new_typed_literal(
                format!("{v:?}"),
                l.datatype().into_owned(),
            ));
        }
    }
    term
}

fn rows_dataset(
    vars: &[String],
    rows: impl Iterator<Item = Vec<Option<oxrdf::Term>>>,
) -> oxrdf::Dataset {
    let mut ds = oxrdf::Dataset::new();
    for (i, row) in rows.enumerate() {
        let subject = oxrdf::BlankNode::new(format!("row{i}")).unwrap();
        for (var, value) in vars.iter().zip(row) {
            if let Some(value) = value.map(norm) {
                let pred = oxrdf::NamedNode::new(format!("urn:var:{var}")).unwrap();
                ds.insert(&oxrdf::Quad::new(
                    subject.clone(),
                    pred,
                    value,
                    oxrdf::GraphName::DefaultGraph,
                ));
            }
        }
        let marker = oxrdf::NamedNode::new("urn:row").unwrap();
        ds.insert(&oxrdf::Quad::new(
            subject,
            marker.clone(),
            marker,
            oxrdf::GraphName::DefaultGraph,
        ));
    }
    ds
}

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

/// Compares an answer with the file that the test expects.
pub(crate) fn judge(root: &Path, res: &Path, got: &Got) -> Result<(), String> {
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
        (Got::Rows(got), Got::Rows(want)) => same_rows(got, &want),
        (Got::Boolean(got), Got::Boolean(want)) if *got == want => Ok(()),
        (Got::Graph(got), Got::Graph(want)) if isomorphic(got.clone(), want.clone()) => Ok(()),
        _ => Err("results differ from the expected ones".into()),
    }
}

const RESULT_SET: &str = "http://www.w3.org/2001/sw/DataAccess/tests/result-set#";

fn objects<'a>(
    graph: &'a oxrdf::Dataset,
    subject: oxrdf::NamedOrBlankNodeRef<'_>,
    local: &str,
) -> Vec<oxrdf::TermRef<'a>> {
    let predicate = format!("{RESULT_SET}{local}");
    graph
        .quads_for_subject(subject)
        .filter(|quad| quad.predicate.as_str() == predicate)
        .map(|quad| quad.object)
        .collect()
}

/// Reads a table that is written as a graph, as the first SPARQL tests did.
fn result_set(graph: &oxrdf::Dataset) -> Option<Got> {
    use oxrdf::TermRef;
    let nodes = |subject, local| {
        objects(graph, subject, local)
            .into_iter()
            .filter_map(|object| match object {
                TermRef::NamedNode(node) => Some(node.into()),
                TermRef::BlankNode(node) => Some(node.into()),
                _ => None,
            })
            .collect::<Vec<oxrdf::NamedOrBlankNodeRef<'_>>>()
    };
    let text = |term: &TermRef<'_>| match term {
        TermRef::Literal(name) => Some(name.value().to_owned()),
        _ => None,
    };
    let table = graph
        .iter()
        .find(|quad| quad.object.to_string() == format!("<{RESULT_SET}ResultSet>"))?
        .subject;
    let variables: Vec<String> = objects(graph, table, "resultVariable")
        .iter()
        .filter_map(text)
        .collect();
    let rows = nodes(table, "solution")
        .into_iter()
        .map(|solution| {
            let mut row = vec![None; variables.len()];
            for binding in nodes(solution, "binding") {
                let name = text(objects(graph, binding, "variable").first()?)?;
                let at = variables.iter().position(|v| *v == name)?;
                row[at] = Some(objects(graph, binding, "value").first()?.into_owned());
            }
            Some(row)
        })
        .collect::<Option<_>>()?;
    Some(Got::Rows(Table { variables, rows }))
}

fn same_rows(got: &Table, want: &Table) -> Result<(), String> {
    let columns: Vec<_> = want
        .variables
        .iter()
        .map(|v| got.variables.iter().position(|g| g == v))
        .collect();
    let rows: Vec<Vec<_>> = got
        .rows
        .iter()
        .map(|row| {
            columns
                .iter()
                .map(|at| at.and_then(|at| row[at].clone()))
                .collect()
        })
        .collect();
    let (mut a, mut b) = (got.variables.clone(), want.variables.clone());
    a.sort();
    b.sort();
    let first = |rows: &[Vec<Option<oxrdf::Term>>]| {
        rows.first().map(|row| {
            row.iter()
                .map(|t| t.as_ref().map(|t| t.to_string()))
                .collect::<Vec<_>>()
        })
    };
    let note = format!(
        "results differ: got {} rows {:?}, want {} rows {:?}",
        rows.len(),
        first(&rows),
        want.rows.len(),
        first(&want.rows),
    );
    let same = a == b
        && isomorphic(
            rows_dataset(&want.variables, rows.into_iter()),
            rows_dataset(&want.variables, want.rows.iter().cloned()),
        );
    if same { Ok(()) } else { Err(note) }
}

fn from_iris(text: &str, base: &str) -> Vec<oxrdf::NamedNode> {
    use spargebra::Query;
    let Ok(parser) = spargebra::SparqlParser::new().with_base_iri(base) else {
        return Vec::new();
    };
    let Ok(query) = parser.parse_query(text) else {
        return Vec::new();
    };
    let dataset = match &query {
        Query::Select { dataset, .. }
        | Query::Construct { dataset, .. }
        | Query::Describe { dataset, .. }
        | Query::Ask { dataset, .. } => dataset,
    };
    dataset
        .iter()
        .flat_map(|d| d.default.iter().chain(d.named.iter().flatten()))
        .cloned()
        .collect()
}

pub(crate) fn held(data: &oxrdf::Dataset) -> mere::query::IndexedDataset {
    let rows = data.iter().map(|quad| (quad.into_owned(), true));
    mere::query::IndexedDataset::from_quads(rows)
}

fn query_eval(root: &Path, e: &Entry) -> (Outcome, Outcome, Outcome) {
    use mere::query::View;
    let (parser, indexed) = match query_case(root, e, load) {
        Err(out) => (out.clone(), out),
        Ok((data, text, q, res)) => (
            evaluate(root, &q, &res, &text, &data),
            evaluate(root, &q, &res, &text, held(&data).read(View::Live)),
        ),
    };
    let engine = match query_case(root, e, load_engine) {
        Err(out) => out,
        Ok((data, text, q, res)) => answers::evaluate(root, &q, &res, &text, &held(&data)),
    };
    (parser, indexed, engine)
}

type Case = (
    oxrdf::Dataset,
    String,
    std::path::PathBuf,
    std::path::PathBuf,
);

pub(crate) fn query_case(root: &Path, e: &Entry, load: Loader) -> Result<Case, Outcome> {
    let (Some(q), Some(res)) = (
        e.parts.get("query").and_then(|v| v.first()),
        e.result.as_ref(),
    ) else {
        return Err(Outcome::Skip(
            "no query or result file in the manifest entry",
        ));
    };
    let mut data = oxrdf::Dataset::new();
    let loaded = e
        .parts
        .get("data")
        .into_iter()
        .flatten()
        .map(|p| load(root, p, false))
        .chain(
            e.parts
                .get("graphData")
                .into_iter()
                .flatten()
                .map(|p| load(root, p, true)),
        );
    for d in loaded {
        match d {
            Ok(d) => d.iter().for_each(|q| {
                data.insert(q);
            }),
            Err(err) => return Err(Outcome::Fail(format!("data unreadable: {err}"))),
        }
    }
    let Ok(text) = std::fs::read_to_string(q) else {
        return Err(Outcome::Fail("query file unreadable".into()));
    };
    for iri in from_iris(&text, &test_base(root, q)) {
        let held = data.iter().any(
            |d| matches!(d.graph_name, oxrdf::GraphNameRef::NamedNode(n) if n == iri.as_ref()),
        );
        if held {
            continue;
        }
        let Some(rest) = iri.as_str().strip_prefix(crate::manifest::TEST_BASE) else {
            continue;
        };
        let file = root.join(rest);
        if file.is_file() {
            match load(root, &file, true) {
                Ok(d) => d.iter().for_each(|q| {
                    data.insert(q);
                }),
                Err(err) => return Err(Outcome::Fail(format!("FROM data unreadable: {err}"))),
            }
        }
    }
    Ok((data, text, q.clone(), res.clone()))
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

fn evaluate<'a>(
    root: &Path,
    q: &Path,
    res: &Path,
    text: &str,
    dataset: impl spareval::QueryableDataset<'a>,
) -> Outcome {
    use spareval::{QueryEvaluator, QueryResults};
    use spargebra::SparqlParser;

    outcome(|| {
        let parser = SparqlParser::new()
            .with_base_iri(test_base(root, q))
            .map_err(|e| e.to_string())?;
        let query = parser
            .parse_query(text)
            .map_err(|e| format!("rejected: {e}"))?;
        let results = QueryEvaluator::new()
            .prepare(&query)
            .execute(dataset)
            .map_err(|e| format!("evaluation: {e}"))?;
        let got = match results {
            QueryResults::Boolean(value) => Got::Boolean(value),
            QueryResults::Solutions(sols) => {
                let variables: Vec<String> =
                    sols.variables().iter().map(|v| v.as_str().into()).collect();
                let mut rows = Vec::new();
                for s in sols {
                    let s = s.map_err(|e| format!("evaluation: {e}"))?;
                    rows.push(s.into_values());
                }
                Got::Rows(Table { variables, rows })
            },
            QueryResults::Graph(triples) => {
                let mut graph = oxrdf::Dataset::new();
                for t in triples {
                    let t = t.map_err(|e| format!("evaluation: {e}"))?;
                    graph.insert(&t.in_graph(oxrdf::GraphName::DefaultGraph));
                }
                Got::Graph(graph)
            },
        };
        judge(root, res, &got)
    })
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
