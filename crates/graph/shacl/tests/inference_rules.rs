//! The W3C SHACL 1.2 inference-rules suite, run by the engine.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use mere::dataset::{IndexedDataset, View};
use mere::rules::shacl::{LowerError, compile};
use mere_shacl::{GraphSelector, validate};
use oxrdf::vocab::rdf;
use oxrdf::{Dataset, Graph, GraphName, NamedNode, NamedOrBlankNode, Quad, Term, Triple};
use oxrdfcanon::CanonicalizationAlgorithm;

const PIN: &str = "e79670afeeff120e9b3671f3be0913f2055f1f74";
const SUITE: &str = "shacl12-test-suite/tests/inference-rules";
const MF: &str = "http://www.w3.org/2001/sw/DataAccess/tests/test-manifest#";
const SHT: &str = "http://www.w3.org/ns/shacl-test#";
const SH: &str = "http://www.w3.org/ns/shacl#";

fn name(namespace: &str, local: &str) -> NamedNode {
    NamedNode::new_unchecked(format!("{namespace}{local}"))
}

fn read(path: &Path) -> IndexedDataset {
    let text = std::fs::read_to_string(path).unwrap();
    let url = format!("file:///{}", path.display().to_string().replace('\\', "/"));
    mere::parse_turtle(&text, Some(&url)).unwrap_or_else(|error| panic!("{url}: {error}"))
}

fn graph(data: &IndexedDataset) -> Graph {
    data.quads(View::Live)
        .map(|quad| Triple::new(quad.subject, quad.predicate, quad.object))
        .collect()
}

fn object(graph: &Graph, subject: &NamedOrBlankNode, predicate: &NamedNode) -> Option<Term> {
    graph.object_for_subject_predicate(subject, predicate)
}

fn list(graph: &Graph, head: Term) -> Vec<Term> {
    let mut items = Vec::new();
    let mut cell = head;
    while cell != rdf::NIL {
        let node = NamedOrBlankNode::try_from(cell).unwrap();
        items.push(object(graph, &node, &rdf::FIRST).unwrap());
        cell = object(graph, &node, &rdf::REST).unwrap();
    }
    items
}

fn files(manifest: &Path) -> Vec<PathBuf> {
    let text = std::fs::read_to_string(manifest).unwrap();
    let folder = manifest.parent().unwrap();
    text.lines()
        .filter_map(|line| line.trim().strip_prefix("mf:include <"))
        .map(|line| folder.join(line.split('>').next().unwrap()))
        .flat_map(|path| {
            if path.ends_with("manifest.ttl") {
                files(&path)
            } else {
                vec![path]
            }
        })
        .collect()
}

fn same(left: impl IntoIterator<Item = Quad>, right: impl IntoIterator<Item = Quad>) -> bool {
    let [mut left, mut right]: [Dataset; 2] =
        [left.into_iter().collect(), right.into_iter().collect()];
    left = oxrdfcanon::RdfCanonicalizer::new(CanonicalizationAlgorithm::Unstable)
        .canonicalize_dataset(left.iter())
        .expect("unstable canonicalization")
        .collect();
    right = oxrdfcanon::RdfCanonicalizer::new(CanonicalizationAlgorithm::Unstable)
        .canonicalize_dataset(right.iter())
        .expect("unstable canonicalization")
        .collect();
    left == right
}

enum Outcome {
    Pass,
    Refused(String),
    Fail(String),
}

fn inputs(manifest: &Graph, test: &NamedOrBlankNode, path: &Path) -> (IndexedDataset, Graph) {
    let action = object(manifest, test, &name(MF, "action")).unwrap();
    let action = NamedOrBlankNode::try_from(action).unwrap();
    let [data, shapes] = ["dataGraph", "shapesGraph"].map(|part| {
        let file = NamedNode::try_from(object(manifest, &action, &name(SHT, part)).unwrap());
        let file = file.unwrap();
        read(&path.with_file_name(file.as_str().rsplit('/').next().unwrap()))
    });
    let shapes = graph(&shapes);
    (data, shapes)
}

fn expected_facts(manifest: &Graph, expected: &Term, path: &Path) -> Vec<Quad> {
    match expected {
        Term::NamedNode(file) if *file != rdf::NIL => {
            let file = file.as_str().rsplit('/').next().unwrap();
            read(&path.with_file_name(file)).quads(View::Live).collect()
        },
        head => list(manifest, head.clone())
            .into_iter()
            .map(|row| {
                let [subject, predicate, object] = list(manifest, row).try_into().unwrap();
                Quad::new(
                    NamedOrBlankNode::try_from(subject).unwrap(),
                    NamedNode::try_from(predicate).unwrap(),
                    object,
                    GraphName::DefaultGraph,
                )
            })
            .collect(),
    }
}

fn run(path: &Path) -> Outcome {
    let manifest = graph(&read(path));
    let infer = Term::from(name(SHT, "Infer"));
    let validation = Term::from(name(SHT, "Validate"));
    let (test, infers) = manifest
        .triples_for_predicate(&rdf::TYPE)
        .find_map(|triple| {
            let kind = triple.object;
            (kind == infer || kind == validation).then(|| (triple.subject, kind == infer))
        })
        .expect("one test");
    let (data, shapes) = inputs(&manifest, &test, path);
    let expected = object(&manifest, &test, &name(MF, "result")).unwrap();
    let fails = expected == name(SHT, "Failure");
    let sets: Vec<_> = if infers {
        Vec::new()
    } else {
        shapes
            .triples_for_predicate(&name(SH, "entailment"))
            .map(|triple| NamedNode::try_from(triple.object).unwrap())
            .collect()
    };
    let lowered = match compile(&shapes, &sets) {
        Ok(lowered) => lowered,
        Err(LowerError::Failure { .. }) if fails => return Outcome::Pass,
        Err(error @ LowerError::Failure { .. }) => return Outcome::Fail(error.to_string()),
        Err(LowerError::Unsupported { reason, .. }) => return Outcome::Refused(reason),
    };
    if fails {
        return Outcome::Fail("ran where the suite expects a failure".into());
    }
    let held: HashSet<_> = data.quads(View::Live).collect();
    let clock = mere::rules::RuleReplayContext::capture();
    let options = mere::rules::EvalOptions::default();
    let facts = lowered
        .replay(&data, &options, &clock)
        .unwrap_or_else(|error| panic!("{}: {error}\n{lowered:?}", path.display()));
    for fact in &facts {
        assert!(
            fact.support.premises.iter().all(|p| held.contains(p)),
            "{}: leaked temporary support for {}",
            path.display(),
            fact.quad
        );
    }
    let inferred: HashSet<_> = facts
        .into_iter()
        .map(|f| f.quad)
        .filter(|q| !held.contains(q))
        .collect();
    let mut rules: Vec<_> = shapes.iter().collect();
    rules.reverse();
    let permuted: Graph = rules.into_iter().collect();
    let mut reversed: Vec<_> = data.quads(View::Live).collect();
    reversed.reverse();
    let input = IndexedDataset::from_quads(reversed.into_iter().map(|q| (q, true)));
    let again = compile(&permuted, &sets)
        .unwrap()
        .replay(&input, &options, &clock)
        .unwrap();
    let replay: HashSet<_> = again
        .into_iter()
        .map(|f| f.quad)
        .filter(|q| !held.contains(q))
        .collect();
    assert_eq!(
        inferred,
        replay,
        "{}: replay after permutation",
        path.display()
    );
    if !infers {
        let report = NamedOrBlankNode::try_from(expected).unwrap();
        let conforms = object(&manifest, &report, &name(SH, "conforms")).unwrap();
        let Term::Literal(conforms) = conforms else {
            panic!("sh:conforms");
        };
        let all = held.into_iter().chain(inferred).map(|quad| (quad, true));
        let data = IndexedDataset::from_quads(all);
        let found = validate(data, View::Live, GraphSelector::Default, &shapes).unwrap();
        let wanted = conforms.value() == "true";
        return if found.conforms == wanted {
            Outcome::Pass
        } else {
            Outcome::Fail(format!("{:?}", found.findings))
        };
    }
    let wanted = expected_facts(&manifest, &expected, path);
    if same(inferred.iter().cloned(), wanted.iter().cloned()) {
        Outcome::Pass
    } else {
        let show = |quads: Vec<String>| quads.join("\n    ");
        Outcome::Fail(format!(
            "inferred\n    {}\n  wanted\n    {}\n{lowered:?}",
            show(inferred.iter().map(ToString::to_string).collect()),
            show(wanted.iter().map(ToString::to_string).collect()),
        ))
    }
}

#[test]
#[ignore = "needs the W3C suites in paredros"]
fn shacl_inference_rules_suite() {
    let checkout = mere_test_suites::suite("data-shapes");
    mere_test_suites::assert_pinned(&checkout, SUITE, PIN);
    let mut passed = 0;
    let mut failed = 0;
    let mut refused = BTreeMap::new();
    for path in files(&checkout.join(SUITE).join("manifest.ttl")) {
        let id = path.file_stem().unwrap().to_string_lossy().into_owned();
        match run(&path) {
            Outcome::Pass => {
                println!("PASS {id}");
                passed += 1;
            },
            Outcome::Refused(reason) => {
                println!("REFUSED {id}: {reason}");
                refused.insert(id, reason);
            },
            Outcome::Fail(why) => {
                println!("FAIL {id}: {why}");
                failed += 1;
            },
        }
    }
    println!(
        "SHACL-INFERENCE pass {passed} refused {} fail {failed}",
        refused.len()
    );
    assert_eq!(failed, 0);
    assert_eq!((passed, refused.len()), (48, 0));
}
