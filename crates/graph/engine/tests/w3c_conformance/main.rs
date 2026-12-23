#[cfg(feature = "query")]
mod answers;
mod controls;
mod jsonld;
mod jsonld_api;
mod manifest;
mod rdf;
mod rdfc;
mod report;
#[cfg(feature = "query")]
mod rdfs;
#[cfg(feature = "query")]
mod rules_eval;
#[cfg(feature = "query")]
mod owl;
#[cfg(feature = "query")]
mod sparql;
#[path = "../page_markup/tree.rs"]
#[allow(dead_code, reason = "the page tests use the rest")]
mod tree;
#[cfg(feature = "query")]
mod update;

use std::path::{Path, PathBuf};

use manifest::walk;
use rdf::{Fmt, adapter_accepts, isomorphic, parse_rdf};
use report::Report;

fn suites_dir() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("W3C_SUITES_DIR") {
        let dir = PathBuf::from(dir);
        return dir.join("rdf-tests").is_dir().then_some(dir);
    }
    let guess = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../../crates");
    guess.join("rdf-tests").is_dir().then_some(guess)
}

#[test]
fn instrument_controls() {
    assert!(parse_rdf(Fmt::NTriples, b"<a> <b>", "").is_err());
    let good = parse_rdf(Fmt::NTriples, b"<http://a/> <http://b/> \"c\" .\n", "").unwrap();
    assert_eq!(good.len(), 1);
    let a = parse_rdf(Fmt::NTriples, b"_:x <http://p/> _:y .\n", "").unwrap();
    let b = parse_rdf(Fmt::NTriples, b"_:q <http://p/> _:r .\n", "").unwrap();
    let c = parse_rdf(Fmt::NTriples, b"_:q <http://p/> _:q .\n", "").unwrap();
    assert!(isomorphic(a.clone(), b));
    assert!(!isomorphic(a, c));
    assert!(adapter_accepts(Fmt::NQuads, b"<a> <b>").unwrap().is_err());
    assert!(
        adapter_accepts(Fmt::NQuads, b"<http://a/> <http://b/> <http://c/> .\n")
            .unwrap()
            .is_ok()
    );
}

#[test]
#[ignore = "needs the vendored W3C suites; see the module doc"]
fn w3c_conformance() {
    let Some(dir) = suites_dir() else {
        println!("W3C suites absent (set W3C_SUITES_DIR): skipping");
        return;
    };
    println!("SUITES\t{}", dir.display());

    let rdf_tests = dir.join("rdf-tests");
    let mut rdf_suites = vec![
        ("rdf12", "rdf/rdf12/manifest.ttl"),
        ("rdf11", "rdf/rdf11/manifest.ttl"),
    ];
    if cfg!(feature = "query") {
        rdf_suites.extend([
            (
                "sparql11-query",
                "sparql/sparql11/manifest-sparql11-query.ttl",
            ),
            (
                "sparql11-update",
                "sparql/sparql11/manifest-sparql11-update.ttl",
            ),
            (
                "sparql11-results",
                "sparql/sparql11/manifest-sparql11-results.ttl",
            ),
            ("sparql12", "sparql/sparql12/manifest.ttl"),
        ]);
    }
    let mut total_pass = 0;
    for (suite, manifest) in rdf_suites {
        let mut entries = Vec::new();
        walk(&rdf_tests.join(manifest), &mut entries).unwrap_or_else(|e| panic!("{suite}: {e}"));
        println!("SUITE\t{suite}\t{} entries", entries.len());
        let mut report = Report::default();
        if suite.starts_with("sparql") {
            #[cfg(feature = "query")]
            sparql::run_sparql(&rdf_tests, &entries, &mut report);
        } else {
            rdf::run_rdf(&rdf_tests, &entries, &mut report);
        }
        total_pass += report
            .leaf
            .iter()
            .filter(|((l, _, _), _)| l == "parser")
            .map(|(_, c)| c.pass)
            .sum::<usize>();
        report.print(suite);
    }

    let jsonld = dir.join("json-ld-api");
    if jsonld.is_dir() {
        let mut report = Report::default();
        jsonld::run_jsonld(&jsonld, &mut report).unwrap_or_else(|e| panic!("json-ld: {e}"));
        total_pass += report
            .leaf
            .iter()
            .filter(|((l, _, _), _)| l == "parser")
            .map(|(_, c)| c.pass)
            .sum::<usize>();
        report.print("jsonld11");
    }
    let canon = dir.join("rdf-canon");
    if canon.is_dir() {
        let mut entries = Vec::new();
        walk(&canon.join("tests/manifest.ttl"), &mut entries)
            .unwrap_or_else(|e| panic!("rdf-canon: {e}"));
        println!("SUITE\trdfc10\t{} entries", entries.len());
        let mut report = Report::default();
        rdfc::run_rdfc(&canon, &entries, &mut report).unwrap_or_else(|e| panic!("rdf-canon: {e}"));
        report.print("rdfc10");
    }
    assert!(
        total_pass > 0,
        "no test passed: the harness is not reading the suites"
    );
}
