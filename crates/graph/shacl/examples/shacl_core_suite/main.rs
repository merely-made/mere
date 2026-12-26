use std::collections::{BTreeSet, HashSet};
use std::error::Error;
use std::path::Path;

use mere::dataset::{IndexedDataset, IndexedRead, View};
use mere::formats::parse::parse_turtle;
use mere_shacl::{Edition, GraphSelector, ValidationOptions, validate_with};
use oxrdf::vocab::rdf;
use oxrdf::{Graph, NamedNode, NamedOrBlankNode, Term, Triple};

mod node_expr;
mod report;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const TESTS: &str = "https://w3c.github.io/data-shapes/data-shapes-test-suite/tests/";
const MF: &str = "http://www.w3.org/2001/sw/DataAccess/tests/test-manifest#";
const SHT: &str = "http://www.w3.org/ns/shacl-test#";
const SH: &str = "http://www.w3.org/ns/shacl#";

fn iri(ns: &str, local: &str) -> NamedNode {
    NamedNode::new_unchecked(format!("{ns}{local}"))
}

fn objects(graph: &Graph, subject: &NamedOrBlankNode, predicate: &NamedNode) -> Vec<Term> {
    graph
        .objects_for_subject_predicate(subject.as_ref(), predicate.as_ref())
        .map(|term| term.into_owned())
        .collect()
}

fn one(graph: &Graph, subject: &NamedOrBlankNode, predicate: &NamedNode) -> Result<Term> {
    match objects(graph, subject, predicate).as_slice() {
        [term] => Ok(term.clone()),
        _ => Err(format!("expected one {predicate} for {subject}").into()),
    }
}

fn read(root: &Path, base: &str, url: &NamedNode) -> Result<IndexedDataset> {
    let rel = url
        .as_str()
        .strip_prefix(base)
        .ok_or_else(|| format!("fixture URL outside the suite: {url}"))?;
    let file = root.join(rel);
    if !file.canonicalize()?.starts_with(root) {
        return Err(format!("fixture path outside the suite: {}", file.display()).into());
    }
    Ok(parse_turtle(
        &std::fs::read_to_string(file)?,
        Some(url.as_str()),
    )?)
}

fn graph(data: &IndexedDataset) -> Graph {
    data.quads(View::Live).map(Triple::from).collect()
}

fn list(graph: &Graph, mut list: Term) -> Result<Vec<Term>> {
    let mut visited = HashSet::new();
    let mut entries = Vec::new();
    while list != Term::from(rdf::NIL) {
        let cell = NamedOrBlankNode::try_from(list)?;
        if !visited.insert(cell.clone()) {
            return Err("a list that has no end".into());
        }
        entries.push(one(graph, &cell, &rdf::FIRST.into_owned())?);
        list = one(graph, &cell, &rdf::REST.into_owned())?;
    }
    Ok(entries)
}

fn fixture(
    root: &Path,
    base: &str,
    edition: Edition,
    manifest: &Graph,
    case: &NamedOrBlankNode,
) -> Result<(&'static str, &'static str, String)> {
    let action = NamedOrBlankNode::try_from(one(manifest, case, &iri(MF, "action"))?)?;
    let shapes = read(
        root,
        base,
        &NamedNode::try_from(one(manifest, &action, &iri(SHT, "shapesGraph"))?)?,
    )?;
    let data = read(
        root,
        base,
        &NamedNode::try_from(one(manifest, &action, &iri(SHT, "dataGraph"))?)?,
    )?;
    let expected = one(manifest, case, &iri(MF, "result"))?;
    let shapes = graph(&shapes);
    let severities = NamedOrBlankNode::try_from(expected.clone())
        .map(|report| objects(manifest, &report, &iri(SH, "conformanceDisallows")))?
        .into_iter()
        .map(NamedNode::try_from)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let options = ValidationOptions {
        edition,
        conformance_disallows: (!severities.is_empty()).then_some(severities),
        as_rdf: true,
        ..ValidationOptions::default()
    };
    let actual = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let data = IndexedRead::asserted(data, View::Live);
        validate_with(data, GraphSelector::Default, &shapes, &options)
    }));
    let actual = match actual {
        Err(_) => return Ok(("error", "error", "validator panicked".into())),
        Ok(actual) => actual,
    };
    if expected == Term::from(iri(SHT, "Failure")) {
        return Ok(if let Err(error) = actual {
            (
                "pass",
                "skip",
                format!("expected validation failure: {error}"),
            )
        } else {
            (
                "fail",
                "skip",
                "suite expects validation failure, but Mere produced a report".into(),
            )
        });
    }
    let actual = match actual {
        Ok(report) => report,
        Err(error) => return Ok(("error", "error", error.to_string())),
    };
    let expected = NamedOrBlankNode::try_from(expected)?;
    let expected_conforms = report::conforms(manifest, &expected)?;
    let boolean = if actual.conforms == expected_conforms {
        "pass"
    } else {
        "fail"
    };
    let actual_graph: Graph = actual
        .dataset
        .ok_or("no report as RDF")?
        .iter()
        .filter(|q| q.graph_name.is_default_graph())
        .map(|q| Triple::new(q.subject, q.predicate, q.object))
        .collect();
    let actual_report = match report::compare(manifest, &expected, &actual_graph) {
        Ok(None) => return Ok((boolean, "pass", String::new())),
        Ok(Some(diff)) => ("fail", diff),
        Err(error) => ("error", error.to_string()),
    };
    Ok((boolean, actual_report.0, actual_report.1))
}

fn run(root: &Path, base: &str, edition: Edition, supplemental: Option<&str>) -> Result<()> {
    let manifest = supplemental.unwrap_or("manifest.ttl");
    let mut pending = BTreeSet::from([iri(base, manifest)]);
    let mut seen = BTreeSet::new();
    let mut case_count = 0;
    println!("kind\tfamily\tfixture\tconforms\treport_graph\tdetail");
    while let Some(url) = pending.pop_first() {
        if !seen.insert(url.clone()) {
            continue;
        }
        let file = read(root, base, &url)?;
        let manifest = graph(&file);
        let subject = NamedOrBlankNode::from(url.clone());
        for next in objects(&manifest, &subject, &iri(MF, "include")) {
            pending.insert(NamedNode::try_from(next)?);
        }
        for entries in objects(&manifest, &subject, &iri(MF, "entries")) {
            for case in list(&manifest, entries)? {
                let case = NamedOrBlankNode::try_from(case)?;
                let is = |class: &str| {
                    manifest
                        .contains(Triple::new(case.clone(), rdf::TYPE, iri(SHT, class)).as_ref())
                };
                case_count += 1;
                let rel = url.as_str().strip_prefix(base).unwrap();
                let family = rel.split('/').next().unwrap();
                let (boolean, report, detail) = if supplemental.is_none()
                    && objects(&manifest, &case, &iri(MF, "status"))
                        != [Term::from(iri(SHT, "approved"))]
                {
                    ("skip", "skip", "fixture is not approved".into())
                } else if is("EvalNodeExpr") {
                    match node_expr::compare(file.clone(), &manifest, &case) {
                        Ok(None) => ("pass", "skip", String::new()),
                        Ok(Some(difference)) => ("fail", "skip", difference),
                        Err(error) => ("error", "skip", error.to_string()),
                    }
                } else if !is("Validate") {
                    ("skip", "skip", "fixture is not sht:Validate".into())
                } else {
                    match fixture(root, base, edition, &manifest, &case) {
                        Ok(scores) => scores,
                        Err(error) => ("error", "error", format!("harness: {error}")),
                    }
                };
                println!(
                    "{}\t{family}\t{case}\t{boolean}\t{report}\t{}",
                    if supplemental.is_some() {
                        "SUPPLEMENT"
                    } else {
                        "ROW"
                    },
                    detail.escape_default()
                );
            }
        }
    }
    if case_count == 0 {
        return Err("manifest selected no tests".into());
    }
    eprintln!("Evaluated {case_count} manifest entries at {base}");
    Ok(())
}

fn main() -> Result<()> {
    const USAGE: &str =
        "expected [--edition 1.0] [--supplement relative-file] .../tests/{core,sparql,node-expr}";
    let (mut edition, mut supplemental, mut root) = (Edition::V1_2, None, None);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--edition" => edition = args.next().ok_or(USAGE)?.parse()?,
            "--supplement" => supplemental = Some(args.next().ok_or(USAGE)?),
            _ if root.is_none() => root = Some(arg),
            _ => return Err(USAGE.into()),
        }
    }
    let root = Path::new(&root.ok_or(USAGE)?).canonicalize()?;
    let family = root
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or(USAGE)?;
    let base = format!("{TESTS}{family}/");
    run(&root, &base, edition, supplemental.as_deref())
}
