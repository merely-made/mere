use super::*;
use Semantics::*;
use std::sync::atomic::{AtomicBool, Ordering};

fn parsed(s: &str) -> Ontology {
    let mut reader = Reader::new("urn:root", Limits::default()).unwrap();
    let text = format!("Prefix(:=<urn:example:>) Ontology({s})");
    let Step::Complete(v) = reader
        .supply("urn:root", Syntax::Functional, text.as_bytes())
        .unwrap()
    else {
        panic!()
    };
    v
}
fn fs(reader: &mut Reader<'_>, addr: &str, body: &str) -> Step {
    reader
        .supply(
            addr,
            Syntax::Functional,
            format!("Ontology({body})").as_bytes(),
        )
        .unwrap()
}

#[test]
fn import_closure_is_explicit_cyclic_and_cancellable() {
    let stopped = AtomicBool::new(false);
    let poll = || stopped.load(Ordering::Relaxed);
    let mut r = Reader::new(
        "urn:r",
        Limits {
            stop: Some(&poll),
            ..Limits::default()
        },
    )
    .unwrap();
    let ask = fs(
        &mut r,
        "urn:r",
        "<urn:r> Import(<urn:i>) FunctionalDataProperty(<urn:p>)",
    );
    assert!(matches!(ask,Step::Request(x) if x=="urn:i"));
    assert_eq!(
        r.supply("urn:denied", Syntax::Functional, b"").unwrap_err(),
        Error::UnexpectedDocument
    );
    stopped.store(true, Ordering::Relaxed);
    assert_eq!(
        r.supply("urn:i", Syntax::Functional, b"").unwrap_err(),
        Error::Cancelled
    );
    stopped.store(false, Ordering::Relaxed);
    let Step::Complete(o) = fs(
        &mut r,
        "urn:i",
        "<urn:i> Import(<urn:r>) Declaration(DataProperty(<urn:p>))",
    ) else {
        panic!()
    };
    assert_eq!(o.imports.len(), 2);
    assert!(
        o.violations(Profile::EL, &Limits::default())
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        o.named()
            .quads(View::Live)
            .map(|q| q.graph_name.to_string())
            .collect::<BTreeSet<_>>()
            .len(),
        2
    );
    assert!(
        o.combined()
            .quads(View::Live)
            .all(|q| q.graph_name == GraphName::DefaultGraph)
    );
    stopped.store(true, Ordering::Relaxed);
    assert_eq!(
        o.violations(Profile::EL, &r.limits).unwrap_err(),
        Error::Cancelled
    );
}

#[test]
fn headerless_and_independent_blank_nodes() {
    let mut r = Reader::new("urn:r", Limits::default()).unwrap();
    let Step::Request(a) = fs(&mut r, "urn:r", "Import(<urn:a>) Import(<urn:b>)") else {
        panic!()
    };
    let include=br#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns:e="urn:test:"><rdf:Description rdf:nodeID="n"><e:p rdf:resource="urn:x"/></rdf:Description></rdf:RDF>"#;
    let Step::Request(b) = r.supply(&a, Syntax::RdfXml, include).unwrap() else {
        panic!()
    };
    let Step::Complete(o) = r.supply(&b, Syntax::RdfXml, include).unwrap() else {
        panic!()
    };
    assert_eq!(
        o.combined()
            .quads(View::Live)
            .filter(|q| q.predicate.as_str() == "urn:test:p")
            .count(),
        2
    );
    assert_eq!(o.imports.len(), 3);
}

#[test]
fn versions_and_incompatibilities_need_an_explicit_choice() {
    for other in [
        "<urn:a> <urn:v2>",
        "<urn:b> Annotation(owl:incompatibleWith <urn:v1>)",
    ] {
        let mut r = Reader::new("urn:r", Limits::default()).unwrap();
        let Step::Request(x) = fs(&mut r, "urn:r", "Import(<urn:first>) Import(<urn:second>)")
        else {
            panic!()
        };
        let Step::Request(y) = fs(&mut r, &x, "<urn:a> <urn:v1>") else {
            panic!()
        };
        let Step::Conflict(c) = fs(&mut r, &y, other) else {
            panic!()
        };
        assert_eq!(
            c.paths,
            [
                vec!["urn:r".to_string(), x.clone()],
                vec!["urn:r".into(), y.clone()]
            ]
        );
        assert_eq!(c.identities[0], ("urn:a".into(), Some("urn:v1".into())));
        assert_eq!(
            r.resolve("urn:unrelated").unwrap_err(),
            Error::UnexpectedDocument
        );
        let Step::Complete(o) = r.resolve(&x).unwrap() else {
            panic!()
        };
        assert_eq!(o.resolutions[&y], x);
        assert!(!o.imports.contains_key(&y));
    }
}

#[test]
fn profiles_have_negative_controls_and_explain_positions() {
    use Profile::*;
    for (s, outside) in [
        ("SubClassOf(:A ObjectSomeValuesFrom(:r :B))", vec![RL]),
        ("SubClassOf(ObjectUnionOf(:A :B) :C)", vec![EL, QL]),
        ("SubClassOf(:A ObjectUnionOf(:B :C))", vec![EL, QL, RL]),
        ("ReflexiveObjectProperty(:p)", vec![RL]),
        (
            "SubClassOf(:A ObjectMaxCardinality(2 :p))",
            vec![EL, QL, RL],
        ),
        ("SameIndividual(:x :y)", vec![QL]),
        ("NegativeObjectPropertyAssertion(:p :i :j)", vec![QL]),
        ("ClassAssertion(ObjectHasSelf(:p) :a)", vec![QL, RL]),
        ("SubClassOf(ObjectSomeValuesFrom(:p owl:Thing) :A)", vec![]),
        ("SubClassOf(:A ObjectMaxCardinality(1 :p))", vec![EL, QL]),
        ("DisjointUnion(:A :B :C)", vec![EL, QL, RL]),
    ] {
        let data = parsed(s);
        for p in [EL, QL, RL] {
            let reasons = data.violations(p, &Limits::default()).unwrap();
            assert_eq!(
                !reasons.is_empty(),
                outside.contains(&p),
                "{p:?} {s}: {reasons:?}"
            );
            for reason in reasons {
                assert_eq!(reason.axiom.source, "urn:root");
                assert!(!reason.restriction.is_empty())
            }
        }
    }
}

#[test]
fn malformed_unsupported_over_limit_are_not_profile_judgments() {
    let read = |input: &[u8], limits| {
        Reader::new("urn:test", limits)
            .unwrap()
            .supply("urn:test", Syntax::Functional, input)
            .unwrap_err()
    };
    assert!(matches!(
        read(b"Ontology(", Limits::default()),
        Error::Invalid(_)
    ));
    assert!(matches!(
        read(b"Ontology(NotAnAxiom(<urn:p>))", Limits::default()),
        Error::Unsupported(_)
    ));
    assert_eq!(
        read(
            b"Ontology()",
            Limits {
                statements: 0,
                ..Default::default()
            }
        ),
        Error::Limit
    );
    assert_eq!(
        read(
            b"Ontology()",
            Limits {
                bytes: 1,
                ..Default::default()
            }
        ),
        Error::Limit
    );
}

#[test]
fn evidence_disappears_without_the_constraint() {
    let limits = Limits::default();
    for how in [Direct, RdfBased] {
        for (a, b) in [
            (
                r#"FunctionalDataProperty(:age)"#,
                r#"ClassAssertion(DataHasValue(:age "18"^^xsd:integer) :i) ClassAssertion(DataHasValue(:age "19"^^xsd:integer) :i)"#,
            ),
            (
                "DataPropertyRange(:age xsd:integer)",
                r#"ClassAssertion(DataHasValue(:age "text") :i)"#,
            ),
            (
                "FunctionalDataProperty(:age)",
                r#"DataPropertyAssertion(:age :i "+0.0"^^xsd:float) DataPropertyAssertion(:age :i "-0.0"^^xsd:float)"#,
            ),
        ] {
            let given = format!("Declaration(DataProperty(:age)) {b}");
            assert!(matches!(
                parsed(&format!("{a} {given}"))
                    .consistency(how, &limits)
                    .unwrap(),
                Decision::Clash(_)
            ));
            assert!(matches!(
                parsed(&given).consistency(how, &limits).unwrap(),
                Decision::Undecided
            ));
        }
        let equal = parsed(
            r#"Declaration(DataProperty(:age)) FunctionalDataProperty(:age) DataPropertyAssertion(:age :i "18"^^xsd:integer) DataPropertyAssertion(:age :i "018"^^xsd:integer)"#,
        );
        assert!(matches!(
            equal.consistency(how, &limits).unwrap(),
            Decision::Undecided
        ));
        let chain = parsed("SubObjectPropertyOf(ObjectPropertyChain(:p :p) :p)");
        for body in ["", "TransitiveObjectProperty(:other)"] {
            assert!(matches!(
                parsed(body).entails(&chain, how, &limits).unwrap(),
                Decision::Undecided
            ));
        }
        let premise = parsed("EquivalentClasses(:C :D)");
        let goal = parsed(r#"AnnotationAssertion(rdfs:comment :C "hello")"#);
        assert_eq!(
            matches!(
                premise.entails(&goal, how, &limits).unwrap(),
                Decision::Proved(_)
            ),
            how == Direct
        );
        assert!(matches!(
            premise
                .entails(&parsed("ClassAssertion(:C :x)"), how, &limits)
                .unwrap(),
            Decision::Undecided
        ));
    }
}
