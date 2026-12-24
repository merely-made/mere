//! W3C's entailment tests, each under the regime and with the datatypes that it names.

use std::path::Path;

use mere::dataset::{IndexedDataset, View};
use mere::entailment::{Entailment, EntailmentOptions, Regime};
use mere::query::Ended;
use mere::values::{Datatype, Datatypes};
use mere_test_suites::{assert_pinned, suite};
use oxrdf::{Term, Triple};

use crate::manifest::{Entry, Index, MF, local, walk};
use crate::rdfs::{PIN, read_graph};
use crate::report::Outcome;

#[test]
#[ignore = "needs the W3C suites in paredros"]
fn w3c_entailment() {
    let root = suite("rdf-tests");
    let mut wrong = Vec::new();
    for (folder, count) in [("rdf/rdf11/rdf-mt", 48), ("rdf/rdf12/rdf-semantics", 29)] {
        assert_pinned(&root, folder, PIN);
        let mut entries = Vec::new();
        walk(&root.join(folder).join("manifest.ttl"), &mut entries).unwrap();
        assert_eq!(entries.len(), count, "{folder}");
        for case in &entries {
            let why = match outcome(&root, case) {
                Outcome::Pass => continue,
                Outcome::Fail(why) => why,
                Outcome::Skip(why) => why.to_owned(),
            };
            wrong.push(format!("{folder} {}: {why}", local(&case.id)));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

pub(crate) fn outcome(root: &Path, case: &Entry) -> Outcome {
    let index = Index::load(&case.manifest).unwrap();
    let objects = |name| index.objects(&case.id, &format!("{MF}{name}"));
    let regime = match objects("entailmentRegime").as_slice() {
        [Term::Literal(name)] => name.value().to_owned(),
        other => return Outcome::Fail(format!("no regime: {other:?}")),
    };
    let regime = match regime.as_str() {
        "simple" => Regime::Simple,
        "RDF" => Regime::Rdf,
        "RDFS" => Regime::Rdfs,
        _ => return Outcome::Skip("a regime that is not W3C's"),
    };
    let recognized = objects("recognizedDatatypes");
    let recognized = recognized.iter().flat_map(|head| index.list(head));
    let recognized = recognized.map(|name| match name {
        Term::NamedNode(iri) => Datatype::from_iri(iri.as_str()).expect("a datatype of RDF or XSD"),
        other => panic!("not a datatype: {other}"),
    });
    let options = EntailmentOptions {
        regime,
        datatypes: Datatypes::from_iter(recognized),
        ..EntailmentOptions::default()
    };
    let graph = read_graph(root, case.action.as_deref().expect("a graph"));
    let graph = IndexedDataset::from_quads(graph.into_iter().map(|quad| (quad, true)));
    let graph = graph.read(View::Live);
    let expected = match case.kinds.as_slice() {
        [kind] if kind == "PositiveEntailmentTest" => true,
        [kind] if kind == "NegativeEntailmentTest" => false,
        kinds => return Outcome::Fail(format!("unknown kind {kinds:?}")),
    };
    let (answer, told) = if let Some(claim) = &case.result {
        let claim = read_graph(root, claim).into_iter().map(Triple::from);
        let answer = graph.entails(claim, &options).unwrap();
        let expected = if expected {
            Entailment::Follows
        } else {
            Entailment::NotDerived
        };
        (answer == expected, format!("{answer:?}"))
    } else {
        // Instead of a graph the test has `false`: does the graph contradict itself?
        let answer = graph.contradictions(&options).unwrap();
        assert_eq!(answer.ended, Ended::Complete);
        (
            answer.found.is_empty() != expected,
            format!("{:?}", answer.found),
        )
    };
    if answer {
        Outcome::Pass
    } else {
        Outcome::Fail(told)
    }
}
