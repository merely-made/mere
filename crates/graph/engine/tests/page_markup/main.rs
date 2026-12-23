//! Statements that pages make with RDFa, microdata and JSON-LD, and the W3C tests for the first two.

mod hostile;
mod microdata;
mod pages;
#[cfg(feature = "query")]
mod rdfa;
mod rules;
mod tree;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use oxrdf::{Dataset, NamedNode, NamedOrBlankNode, Term, Triple};
use oxttl::TurtleParser;

/// A folder of W3C tests beside this repository, or in `W3C_SUITES_DIR`.
fn suite(folder: &str) -> Option<PathBuf> {
    let suites = std::env::var("W3C_SUITES_DIR").map_or_else(
        |_| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../../crates"),
        PathBuf::from,
    );
    let folder = suites.join(folder);
    if folder.is_dir() {
        return Some(folder);
    }
    println!("{} is absent: skipping", folder.display());
    None
}

fn turtle(path: &Path, base: &str) -> Result<Vec<Triple>, String> {
    let text = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let parser = TurtleParser::new().with_base_iri(base).unwrap();
    let triples: Result<_, _> = parser.for_slice(&text).collect();
    triples.map_err(|error| format!("{}: {error}", path.display()))
}

/// The entries of a test manifest, by name, each with its properties by local name.
fn manifest(path: &Path, base: &str) -> BTreeMap<String, BTreeMap<String, Vec<Term>>> {
    let mut entries: BTreeMap<String, BTreeMap<String, Vec<Term>>> = BTreeMap::new();
    for triple in turtle(path, base).unwrap() {
        if let NamedOrBlankNode::NamedNode(entry) = triple.subject {
            let entry = entries.entry(local(&entry)).or_default();
            entry
                .entry(local(&triple.predicate))
                .or_default()
                .push(triple.object);
        }
    }
    entries.retain(|_, entry| entry.contains_key("action"));
    entries
}

fn local(node: &NamedNode) -> String {
    let name = node.as_str().rsplit(['#', '/']).next();
    name.unwrap_or_default().to_owned()
}

fn canonical(mut dataset: Dataset) -> String {
    dataset.canonicalize(oxrdf::dataset::CanonicalizationAlgorithm::Unstable);
    let mut lines: Vec<_> = dataset.iter().map(|quad| quad.to_string()).collect();
    lines.sort_unstable();
    lines.join("\n")
}

/// Prints one row for each group, and fails on what did not pass.
fn check(suite: &str, results: BTreeMap<String, Vec<(String, Result<(), String>)>>) {
    let mut failed = Vec::new();
    for (group, results) in results {
        let passed = results.iter().filter(|(_, result)| result.is_ok()).count();
        println!(
            "ROW\t{suite}\t{group}\t{passed}\t{}",
            results.len() - passed
        );
        for (test, result) in results {
            if let Err(why) = result {
                failed.push(format!("{group} {test}: {why}"));
            }
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}
