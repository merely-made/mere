//! The W3C SHACL 1.2 inference-rules suite, lowered into pack rules and run by the engine.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use mere::dataset::{IndexedDataset, View};
use mere::rules::shacl::{LowerError, lower};
use mere_shacl::{GraphSelector, validate};
use oxrdf::dataset::CanonicalizationAlgorithm;
use oxrdf::vocab::rdf;
use oxrdf::{Dataset, Graph, GraphName, NamedNode, NamedOrBlankNode, Quad, Term, Triple};

const PIN: &str = "e79670afeeff120e9b3671f3be0913f2055f1f74";
const SUITE: &str = "shacl12-test-suite/tests/inference-rules";
const MF: &str = "http://www.w3.org/2001/sw/DataAccess/tests/test-manifest#";
const SHT: &str = "http://www.w3.org/ns/shacl-test#";
const SH: &str = "http://www.w3.org/ns/shacl#";

/// Cases whose rules have no equal in SPARQL 1.2 RL, refused before anything runs.
const REFUSED: [&str; 7] = [
    "SPARQLRule-focus-nodes-isolated",
    "expectedPredicate-also-inferred",
    "expectedPredicate-example",
    "expectedPredicate-layers",
    "run-once-blank-node-feed",
    "same-order",
    "temp-triples-example",
];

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
    graph
        .object_for_subject_predicate(subject, predicate)
        .map(oxrdf::TermRef::into_owned)
}

fn list(graph: &Graph, head: Term) -> Vec<Term> {
    let mut items = Vec::new();
    let mut cell = head;
    while cell != Term::from(rdf::NIL) {
        let node = NamedOrBlankNode::try_from(cell).unwrap();
        items.push(object(graph, &node, &rdf::FIRST.into()).unwrap());
        cell = object(graph, &node, &rdf::REST.into()).unwrap();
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
    left.canonicalize(CanonicalizationAlgorithm::Unstable);
    right.canonicalize(CanonicalizationAlgorithm::Unstable);
    left == right
}

enum Outcome {
    Pass,
    Refused(String),
    Fail(String),
}

fn run(path: &Path) -> Outcome {
    let manifest = graph(&read(path));
    let infer = Term::from(name(SHT, "Infer"));
    let validation = Term::from(name(SHT, "Validate"));
    let (test, infers) = manifest
        .triples_for_predicate(rdf::TYPE)
        .find_map(|triple| {
            let kind = triple.object.into_owned();
            (kind == infer || kind == validation)
                .then(|| (triple.subject.into_owned(), kind == infer))
        })
        .expect("one test");
    let action = object(&manifest, &test, &name(MF, "action")).unwrap();
    let action = NamedOrBlankNode::try_from(action).unwrap();
    let [data, shapes] = ["dataGraph", "shapesGraph"].map(|part| {
        let file = NamedNode::try_from(object(&manifest, &action, &name(SHT, part)).unwrap());
        let file = file.unwrap();
        read(&path.with_file_name(file.as_str().rsplit('/').next().unwrap()))
    });
    let shapes = graph(&shapes);
    let expected = object(&manifest, &test, &name(MF, "result")).unwrap();
    let fails = expected == name(SHT, "Failure").into();
    let sets: Vec<_> = if infers {
        Vec::new()
    } else {
        shapes
            .triples_for_predicate(&name(SH, "entailment"))
            .map(|triple| NamedNode::try_from(triple.object.into_owned()).unwrap())
            .collect()
    };
    let lowered = match lower(&shapes, &sets) {
        Ok(lowered) => lowered,
        Err(LowerError::Failure { .. }) if fails => return Outcome::Pass,
        Err(error @ LowerError::Failure { .. }) => return Outcome::Fail(error.to_string()),
        Err(LowerError::Unsupported { reason, .. }) => return Outcome::Refused(reason),
    };
    if fails {
        return Outcome::Fail("ran where the suite expects a failure".into());
    }
    let held: HashSet<_> = data.quads(View::Live).collect();
    let inferred: HashSet<_> = mere::rules::evaluate(&data, &lowered.set)
        .unwrap_or_else(|error| panic!("{}: {error}\n{}", path.display(), lowered.source))
        .into_iter()
        .map(|fact| fact.quad)
        .filter(|quad| !held.contains(quad))
        .collect();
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
    let wanted: Vec<_> = match &expected {
        Term::NamedNode(file) if *file != rdf::NIL => {
            let file = file.as_str().rsplit('/').next().unwrap();
            read(&path.with_file_name(file)).quads(View::Live).collect()
        },
        head => list(&manifest, head.clone())
            .into_iter()
            .map(|row| {
                let [subject, predicate, object] = list(&manifest, row).try_into().unwrap();
                Quad::new(
                    NamedOrBlankNode::try_from(subject).unwrap(),
                    NamedNode::try_from(predicate).unwrap(),
                    object,
                    GraphName::DefaultGraph,
                )
            })
            .collect(),
    };
    if same(inferred.iter().cloned(), wanted.iter().cloned()) {
        Outcome::Pass
    } else {
        let show = |quads: Vec<String>| quads.join("\n    ");
        Outcome::Fail(format!(
            "inferred\n    {}\n  wanted\n    {}\n{}",
            show(inferred.iter().map(ToString::to_string).collect()),
            show(wanted.iter().map(ToString::to_string).collect()),
            lowered.source
        ))
    }
}

#[test]
#[ignore = "requires the pinned Data Shapes checkout (MERE_DATA_SHAPES_DIR)"]
fn shacl_inference_rules_suite() {
    let checkout = std::env::var_os("MERE_DATA_SHAPES_DIR").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../../crates/data-shapes"),
        PathBuf::from,
    );
    let pinned = Command::new("git")
        .current_dir(&checkout)
        .args(["diff", "--quiet", PIN, "--", SUITE])
        .status()
        .unwrap();
    assert!(pinned.success(), "the suite files must match {PIN}");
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
    let refused: Vec<_> = refused.keys().map(String::as_str).collect();
    assert_eq!(refused, REFUSED);
}
