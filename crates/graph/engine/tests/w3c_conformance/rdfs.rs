// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use std::path::Path;
use std::process::Command;

use mere::dataset::{IndexedDataset, View};
use mere::profile::{load::Limits, load_local_rule_shape_selection};
use oxrdf::{Quad, Term};
use spareval::{QueryEvaluator, QueryResults};
use spargebra::SparqlParser;

use super::manifest::{Entry, Index, MF, local, test_base, walk};
use super::rdf::{Fmt, engine_parse};

const PIN: &str = "3cbb83bd6d325bcddb1e2496037adb770a9cd769";
const SUITE: &str = "rdf/rdf11/rdf-mt";

#[test]
#[ignore = "requires the pinned rdf-tests checkout (W3C_SUITES_DIR)"]
fn rdf_mt_rdfs_entailment() {
    let repo = super::suites_dir()
        .expect("the local W3C fixtures")
        .join("rdf-tests");
    assert!(
        Command::new("git")
            .current_dir(&repo)
            .args(["diff", "--quiet", PIN, "--", SUITE])
            .status()
            .unwrap()
            .success()
    );
    let manifest = repo.join(SUITE).join("manifest.ttl");
    let mut entries = Vec::new();
    walk(&manifest, &mut entries).unwrap();
    let index = Index::load(&manifest).unwrap();
    let bytes = eidetic::pack::compile_authored(include_str!("../fixtures/rdfs-lens.toml"))
        .unwrap()
        .1;
    let loaded = load_local_rule_shape_selection(&bytes, &Limits::default()).unwrap();
    let rules = &loaded.rules[0].set;
    let mut passes = [0, 0];
    let mut scored = [0, 0];
    let mut outside = [0, 0];
    for case in entries {
        if !index
            .objects(&case.id, &format!("{MF}entailmentRegime"))
            .iter()
            .any(|term| matches!(term, Term::Literal(literal) if literal.value() == "RDFS"))
        {
            continue;
        }
        assert!(!case.rejected);
        let positive = match case.kinds.as_slice() {
            [kind] if kind == "PositiveEntailmentTest" => true,
            [kind] if kind == "NegativeEntailmentTest" => false,
            _ => panic!("unexpected RDFS manifest entry: {}", case.id),
        };
        let id = local(case.id.trim_end_matches('>'));
        let Some(goal) = &case.result else {
            let result = index.objects(&case.id, &format!("{MF}result"));
            assert!(
                matches!(result.as_slice(), [Term::Literal(literal)] if literal.value() == "false")
            );
            println!("OUTSIDE {id} premise consistency");
            outside[0] += 1;
            continue;
        };
        if extra_datatypes(&index, &case) {
            println!("OUTSIDE {id} datatype interpretation");
            outside[1] += 1;
            continue;
        }
        let input = read_graph(&repo, case.action.as_deref().expect("premise graph"));
        let obligations = read_graph(&repo, goal);
        let source = IndexedDataset::from_quads(input.iter().cloned().map(|quad| (quad, true)));
        let derived = mere::rules::evaluate(&source, rules).unwrap();
        let closure = IndexedDataset::from_quads(
            input
                .into_iter()
                .chain(derived.into_iter().map(|fact| fact.quad))
                .map(|quad| (quad, true)),
        );
        let entailed = entails_graph(&closure, &obligations);
        let bucket = usize::from(!positive);
        scored[bucket] += 1;
        if entailed == positive {
            passes[bucket] += 1;
            println!("PASS {id}");
        } else {
            println!(
                "FAIL {id}: manifest expects entailed={positive}, closure yielded entailed={entailed}"
            );
            for quad in &obligations {
                println!("  {quad}");
            }
        }
    }
    println!(
        "RDFS graph positives {}/{}; graph negatives {}/{}; outside consistency {}, datatype {}",
        passes[0], scored[0], passes[1], scored[1], outside[0], outside[1]
    );
    assert_eq!(scored, [7, 5], "in-profile positive and negative cases");
    assert_eq!(outside, [10, 2], "consistency and datatype exclusions");
    assert_eq!(passes, scored, "RDFS graph verdict differences");
}

fn extra_datatypes(index: &Index, case: &Entry) -> bool {
    let recognized = index.objects(&case.id, &format!("{MF}recognizedDatatypes"));
    recognized
        .iter()
        .flat_map(|head| index.list(head))
        .any(|term| {
            let Term::NamedNode(iri) = term else {
                return true;
            };
            !matches!(
                iri.as_str(),
                "http://www.w3.org/2001/XMLSchema#string"
                    | "http://www.w3.org/1999/02/22-rdf-syntax-ns#langString"
            )
        })
}

fn read_graph(repo: &Path, path: &Path) -> Vec<Quad> {
    let format = match path.extension().and_then(|ext| ext.to_str()) {
        Some("ttl") => Fmt::Turtle,
        Some("nt") => Fmt::NTriples,
        _ => panic!("unexpected RDF format {}", path.display()),
    };
    let text = std::fs::read(path).unwrap();
    engine_parse(format, &text, &test_base(repo, path))
        .unwrap()
        .into_iter()
        .map(oxrdf::QuadRef::into_owned)
        .collect()
}

// RDF graph entailment checks for an instance of the conclusion graph in
// the closure. Ground triples remain exact and shared blanks become one
// existential variable, including when blank labels differ from the input.
fn entails_graph(closure: &IndexedDataset, goal: &[Quad]) -> bool {
    let pattern: String = goal.iter().map(|quad| format!("{quad} .\n")).collect();
    let query = SparqlParser::new()
        .parse_query(&format!("ASK WHERE {{ {pattern} }}"))
        .unwrap();
    let QueryResults::Boolean(result) = QueryEvaluator::new()
        .prepare(&query)
        .execute(closure.read(View::Live))
        .unwrap()
    else {
        unreachable!()
    };
    result
}

#[test]
fn rdfs_entailment_checker_shares_existential_blank_bindings() {
    let closure = mere::parse_turtle(
        "_:here <urn:p> <urn:a> ; <urn:q> <urn:b> . _:there <urn:q> <urn:c> .",
        None,
    )
    .unwrap();
    let goal = |object| {
        mere::parse_turtle(
            &format!("_:another <urn:p> <urn:a> ; <urn:q> <{object}> ."),
            None,
        )
        .unwrap()
        .quads(View::Live)
        .collect::<Vec<_>>()
    };
    assert!(entails_graph(&closure, &goal("urn:b")));
    assert!(!entails_graph(&closure, &goal("urn:c")));
}
