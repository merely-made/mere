use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::answers;
use crate::judge::{Got, Rows, Table, fmt_of_path, judge, outcome};
use crate::manifest::{Entry, local, rel, test_base};
use crate::rdf::{Fmt, parse_rdf};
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
    let graph = named.then(|| oxrdf::NamedNode::new(base)).transpose();
    let graph = graph.map_err(|e| e.to_string())?;
    let file = FILES.fetch_add(1, Ordering::Relaxed);
    let mut out = oxrdf::Dataset::new();
    for q in ds.iter() {
        let name = match (&graph, q.graph_name) {
            (Some(graph), _) => graph.clone().into(),
            (None, oxrdf::GraphNameRef::BlankNode(node)) => of_file(node, file).into(),
            (None, name) => name.into_owned(),
        };
        let q = triple_of_file(oxrdf::TripleRef::from(q), file).in_graph(name);
        out.insert(&q);
    }
    Ok(out)
}

/// How many files were loaded. No two of them have a blank node in common, whatever its label is.
static FILES: AtomicUsize = AtomicUsize::new(0);

fn of_file(node: oxrdf::BlankNodeRef<'_>, file: usize) -> oxrdf::BlankNode {
    oxrdf::BlankNode::new(format!("f{file}.{}", node.as_str())).unwrap()
}

fn triple_of_file(triple: oxrdf::TripleRef<'_>, file: usize) -> oxrdf::Triple {
    use oxrdf::{NamedOrBlankNodeRef, TermRef};
    let subject = match triple.subject {
        NamedOrBlankNodeRef::BlankNode(node) => of_file(node, file).into(),
        subject => subject.into_owned(),
    };
    let object = match triple.object {
        TermRef::BlankNode(node) => of_file(node, file).into(),
        TermRef::Triple(triple) => triple_of_file(triple.as_ref(), file).into(),
        object => object.into_owned(),
    };
    oxrdf::Triple::new(subject, triple.predicate, object)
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
        Ok(case) => (
            evaluate(root, &case, &case.data),
            evaluate(root, &case, held(&case.data).read(View::Live)),
        ),
    };
    let engine = match query_case(root, e, load_engine) {
        Err(out) => out,
        Ok(case) => answers::evaluate(root, &case, &held(&case.data)),
    };
    (parser, indexed, engine)
}

pub(crate) struct Case {
    pub(crate) data: oxrdf::Dataset,
    pub(crate) text: String,
    pub(crate) query: std::path::PathBuf,
    pub(crate) result: std::path::PathBuf,
    pub(crate) reduced: bool,
}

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
    Ok(Case {
        data,
        text,
        query: q.clone(),
        result: res.clone(),
        reduced: e.reduced,
    })
}

fn evaluate<'a>(root: &Path, case: &Case, dataset: impl spareval::QueryableDataset<'a>) -> Outcome {
    use spareval::{QueryEvaluator, QueryResults};
    use spargebra::SparqlParser;

    outcome(|| {
        let parser = SparqlParser::new()
            .with_base_iri(test_base(root, &case.query))
            .map_err(|e| e.to_string())?;
        let query = parser
            .parse_query(&case.text)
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
        judge(root, &case.result, &got, Rows::of(&query, case.reduced))
    })
}
