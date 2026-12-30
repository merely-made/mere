//! The W3C OWL 2 cases in the RL profile, scored against the first-party OWL 2 RL pack.
//! `owl-test/profile-RL.rdf` carries no licence statement, so it stays out of this repository.

use std::collections::{BTreeMap, BTreeSet};

use mere::dataset::{IndexedDataset, View};
use mere::profile::owl2rl::VIOLATES;
use mere::profile::{load::Limits, load_local_rule_shape_selection};
use oxrdf::{Literal, NamedNode, NamedOrBlankNode, Quad, Term};

use super::rdf::{Fmt, engine_parse};
use super::rdfs::entails_graph;

mod extended;
const TEST: &str = "http://www.w3.org/2007/OWL/testOntology#";
const BLAKE3: &str = "9688061ac4eb1b985086161d3d71ddfbdd9cd12a815bd000ac0a65f038c2a745";

/// Conclusions that the RL/RDF rules do not reach, by what they say. Theorem PR1 of OWL 2 Profiles promises only
/// class, property and `sameAs` assertions about named individuals.
const UNREACHED: [(&str, &[&str]); 4] = [
    (
        "things are different",
        &[
            "New-Feature-DisjointDataProperties-002",
            "New-Feature-DisjointObjectProperties-001",
            "New-Feature-DisjointObjectProperties-002",
            "WebOnt-differentFrom-001",
            "owl2-rl-rules-fp-differentFrom",
            "owl2-rl-rules-ifp-differentFrom",
        ],
    ),
    (
        "a class expression, such as everything but girls",
        &[
            "DisjointClasses-001",
            "DisjointClasses-003",
            "New-Feature-ObjectQCR-002",
            "WebOnt-I5.26-010",
            "WebOnt-I5.5-005",
        ],
    ),
    (
        "an axiom about a property",
        &[
            "WebOnt-I5.8-006",
            "WebOnt-I5.8-008",
            "WebOnt-I5.8-009",
            "chain2trans1",
        ],
    ),
    (
        "takes a reflexive property, which the profile leaves out",
        &["New-Feature-ReflexiveProperty-001"],
    ),
];

struct Cases(IndexedDataset);

impl Cases {
    fn objects(&self, subject: &NamedOrBlankNode, name: &str) -> Vec<Term> {
        let predicate = NamedNode::new_unchecked(format!("{TEST}{name}"));
        self.0
            .quads_matching(View::Live, Some(subject), Some(&predicate), None, None)
            .map(|quad| quad.object)
            .collect()
    }

    fn text(&self, subject: &NamedOrBlankNode, name: &str) -> Option<String> {
        self.objects(subject, name)
            .into_iter()
            .find_map(|term| match term {
                Term::Literal(literal) => Some(Literal::destruct(literal).0),
                _ => None,
            })
    }

    fn of_type(&self, kind: &str) -> Vec<NamedOrBlankNode> {
        let rdf_type = NamedNode::from(oxrdf::vocab::rdf::TYPE);
        let kind = Term::from(NamedNode::new_unchecked(format!("{TEST}{kind}")));
        let mut found: Vec<_> = self
            .0
            .quads_matching(View::Live, None, Some(&rdf_type), Some(&kind), None)
            .map(|quad| quad.subject)
            .collect();
        found.sort_by_key(ToString::to_string);
        found
    }
}

/// `oxrdfxml` reads only double-quoted entity values, though XML allows either quote.
fn parse(text: &str) -> Vec<Quad> {
    let text: String = text
        .split_inclusive('>')
        .map(|part| {
            if part.contains("<!ENTITY") {
                part.replace('\'', "\"")
            } else {
                part.to_owned()
            }
        })
        .collect();
    engine_parse(Fmt::Xml, text.as_bytes(), "http://example.org/")
        .unwrap()
        .into_iter()
        .map(oxrdf::QuadRef::into_owned)
        .collect()
}

#[test]
#[ignore = "requires the W3C OWL 2 cases (W3C_SUITES_DIR/owl-test/profile-RL.rdf)"]
fn owl2_rl_profile_cases() {
    let path = mere_test_suites::suite("owl-test").join("profile-RL.rdf");
    let bytes = std::fs::read(&path).unwrap();
    let digest = eidetic::schema::Hash::digest(eidetic::schema::HashFn::Blake3, &bytes);
    let digest = digest.to_multihash_bytes();
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    assert!(hex.ends_with(BLAKE3), "the case file changed: {hex}");
    let cases = Cases(IndexedDataset::from_quads(
        parse(std::str::from_utf8(&bytes).unwrap())
            .into_iter()
            .map(|quad| (quad, true)),
    ));
    let lens = include_str!("../fixtures/rdfs-lens.toml")
        .replace("rdfs = true", "rdfs = false")
        .replace("owl2-rl = false", "owl2-rl = true");
    let bytes = eidetic::pack::compile_authored(&lens).unwrap().1;
    let loaded = load_local_rule_shape_selection(&bytes, &Limits::default()).unwrap();
    let rules = &loaded.rules[0].set;

    let rdf_based = Term::from(NamedNode::new_unchecked(format!("{TEST}RDF-BASED")));
    use mere::{
        dataset::IndexedRead,
        profile::owl2rl::conclusions::{Options, Verdict, check},
    };
    let mut verified = 0;
    let mut failed = Vec::new();
    let mut tally = BTreeMap::<&str, [usize; 3]>::new();
    for kind in [
        "PositiveEntailmentTest",
        "NegativeEntailmentTest",
        "ConsistencyTest",
        "InconsistencyTest",
    ] {
        let row = tally.entry(kind).or_default();
        for case in cases.of_type(kind) {
            let id = cases.text(&case, "identifier").unwrap();
            let premise = cases
                .text(&case, "rdfXmlPremiseOntology")
                .or_else(|| cases.text(&case, "rdfXmlInputOntology"));
            let (Some(premise), true) = (
                premise,
                cases.objects(&case, "semantics").contains(&rdf_based),
            ) else {
                println!("OUTSIDE {kind} {id}");
                row[2] += 1;
                continue;
            };
            let mut held = parse(&premise);
            for import in cases.objects(&case, "importedOntology") {
                let import = NamedOrBlankNode::try_from(import).unwrap();
                held.extend(parse(&cases.text(&import, "rdfXmlInputOntology").unwrap()));
            }
            let source = IndexedDataset::from_quads(held.iter().cloned().map(|quad| (quad, true)));
            let derived = mere::rules::evaluate(&source, rules).unwrap();
            let violated = derived
                .iter()
                .any(|fact| fact.quad.predicate.as_str() == VIOLATES);
            let closure = IndexedDataset::from_quads(
                held.into_iter()
                    .chain(derived.into_iter().map(|fact| fact.quad))
                    .map(|quad| (quad, true)),
            );
            let goal = |name| parse(&cases.text(&case, name).unwrap());
            let (passed, detail) = match kind {
                "ConsistencyTest" => (!violated, Vec::new()),
                "InconsistencyTest" => (violated, Vec::new()),
                "PositiveEntailmentTest" => {
                    let goal = goal("rdfXmlConclusionOntology");
                    let missing = goal
                        .iter()
                        .filter(|quad| !entails_graph(&closure, &[(*quad).clone()]))
                        .cloned()
                        .collect();
                    (entails_graph(&closure, &goal), missing)
                },
                _ => {
                    let negative = goal("rdfXmlNonConclusionOntology");
                    let held = !violated && !entails_graph(&closure, &negative);
                    assert!(
                        !matches!(
                            check(
                                &IndexedRead::asserted(closure.clone(), View::Live),
                                &negative,
                                &Options::default()
                            ),
                            Verdict::Proved { .. }
                        ),
                        "{id}"
                    );
                    (held, Vec::new())
                },
            };
            row[usize::from(!passed)] += 1;
            if !passed {
                println!("FAIL {kind} {id}");
                assert_eq!(kind, "PositiveEntailmentTest");
                let conclusion = goal("rdfXmlConclusionOntology");
                verify_proof(&id, closure, conclusion, &source, rules);
                verified += 1;
                failed.push((kind, id));
                for quad in detail {
                    println!("  missing {quad}");
                }
            }
        }
    }
    for (kind, [passed, failed, outside]) in &tally {
        println!("OWL2-RL {kind} pass {passed} fail {failed} outside {outside}");
    }
    let failed: BTreeSet<_> = failed
        .iter()
        .map(|(kind, id)| (*kind, id.as_str()))
        .collect();
    let unreached = UNREACHED.iter().flat_map(|(_, ids)| *ids);
    let unreached = unreached.map(|id| ("PositiveEntailmentTest", *id));
    assert_eq!(failed, unreached.collect());
    let expected = [
        ("ConsistencyTest", [73, 0, 3]),
        ("InconsistencyTest", [11, 0, 3]),
        ("NegativeEntailmentTest", [6, 0, 0]),
        ("PositiveEntailmentTest", [11, 16, 3]),
    ];
    assert_eq!(tally, BTreeMap::from(expected));
    assert_eq!(verified, 16);
    println!("OWL-MEASURE supplementary {verified} 16");
    extended::run(&cases);
}

fn verify_proof(
    id: &str,
    closure: IndexedDataset,
    conclusion: Vec<Quad>,
    source: &IndexedDataset,
    rules: &mere::rules::ValidatedRuleSet,
) {
    use mere::{
        dataset::IndexedRead,
        profile::owl2rl::conclusions::{Options, Verdict, check},
    };
    let read = IndexedRead::asserted(closure, View::Live);
    let verdict = check(&read, &conclusion, &Options::default());
    let Verdict::Proved { support } = verdict else {
        panic!("{id}: {verdict:?}")
    };
    assert!(!support.is_empty());
    assert!(support.iter().all(|q| {
        read.quads_matching(
            Some(&q.subject),
            Some(&q.predicate),
            Some(&q.object),
            Some(&q.graph_name),
        )
        .next()
        .is_some()
    }));
    let replay = |skip: usize| {
        let data = IndexedDataset::from_quads(
            support
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != skip)
                .map(|(_, q)| (q.clone(), true)),
        );
        matches!(
            check(
                &IndexedRead::asserted(data, View::Live),
                &conclusion,
                &Options::default()
            ),
            Verdict::Proved { .. }
        )
    };
    assert!(replay(usize::MAX), "{id}");
    assert!((0..support.len()).any(|i| !replay(i)), "{id}");
    // Check the missing part of the goal without relying on an unrelated
    // declaration or ontology header also being present in the goal.
    let question: Vec<_> = conclusion
        .iter()
        .filter(|q| !source.quads(View::Live).any(|p| &p == *q))
        .cloned()
        .collect();
    assert!(matches!(
        check(&read, &question, &Options::default()),
        Verdict::Proved { .. }
    ));
    let held: Vec<_> = source.quads(View::Live).collect();
    let essential = held.iter().any(|removed| {
        if !support.contains(removed)||matches!(&removed.object,Term::NamedNode(n) if n.as_str()=="http://www.w3.org/2002/07/owl#Ontology"){return false}
                        let reduced = IndexedDataset::from_quads(
                            held.iter()
                                .filter(|q| *q != removed)
                                .cloned()
                                .map(|q| (q, true)),
                        );
                        let extra = mere::rules::evaluate(&reduced, rules).unwrap();
                        let snapshot = IndexedDataset::from_quads(
                            reduced
                                .quads(View::Live)
                                .chain(extra.into_iter().map(|f| f.quad))
                                .map(|q| (q, true)),
                        );
                        !matches!(
                            check(
                                &IndexedRead::asserted(snapshot, View::Live),
                                &question,
                                &Options::default()
                            ),
                            Verdict::Proved { .. }
                        )
                    });
    assert!(essential, "{id}: removal must change the proof");
    println!("OWL-CHECK {id} proved; support replay and removal passed");
}
