//! The six measurements are not additive. One judgment covers the entire
//! test (including its conclusion), independent of its number of serializations.
use super::*;
use mere::owl::{Decision, Limits, Ontology, Profile, Reader, Semantics, Step, Syntax};
use oxrdf::{Dataset, GraphName};

fn document(cases: &Cases, case: &NamedOrBlankNode, syntax: Syntax, body: &str) -> Ontology {
    let mut reader = Reader::new("http://example.org/", Limits::default()).unwrap();
    let mut step = reader
        .supply("http://example.org/", syntax, body.as_bytes())
        .unwrap_or_else(|e| {
            panic!(
                "{} {e:?}: {}",
                cases.text(case, "identifier").unwrap(),
                body.chars().take(240).collect::<String>()
            )
        });
    loop {
        match step {
            Step::Complete(data) => return data,
            Step::Conflict(c) => panic!("{c:?}"),
            Step::Request(address) => {
                let import = cases
                    .objects(case, "importedOntology")
                    .into_iter()
                    .map(|i| NamedOrBlankNode::try_from(i).unwrap())
                    .find(|i| {
                        cases
                            .objects(i, "importedOntologyIRI")
                            .contains(&Term::from(NamedNode::new_unchecked(
                                address.as_str().to_owned(),
                            )))
                    })
                    .unwrap();
                let text = cases.text(&import, "rdfXmlInputOntology").unwrap();
                step = reader
                    .supply(&address, Syntax::RdfXml, text.as_bytes())
                    .unwrap()
            },
        }
    }
}
fn graph(data: &Ontology) -> Dataset {
    data.combined().quads(View::Live)
        .filter(|q|!matches!(&q.object,Term::NamedNode(n) if n.as_str()=="http://www.w3.org/2002/07/owl#Ontology"&&q.predicate==oxrdf::vocab::rdf::TYPE))
        .map(|mut q|{q.graph_name=GraphName::DefaultGraph;q}).collect()
}
fn labels(cases: &Cases, case: &NamedOrBlankNode, profile: Profile) -> bool {
    let profile = Term::from(NamedNode::new_unchecked(format!("{TEST}{profile:?}")));
    let yes = cases.objects(case, "profile").contains(&profile);
    let pred =
        |name: &str| NamedNode::new_unchecked(format!("http://www.w3.org/2002/07/owl#{name}"));
    let has = |s: &NamedOrBlankNode, k: &str, o: Term| {
        cases
            .0
            .quads_matching(View::Live, Some(s), Some(&pred(k)), Some(&o), None)
            .next()
            .is_some()
    };
    let no = cases
        .0
        .quads_matching(
            View::Live,
            None,
            Some(&pred("sourceIndividual")),
            Some(&Term::from(case.clone())),
            None,
        )
        .any(|q| {
            has(
                &q.subject,
                "assertionProperty",
                NamedNode::new_unchecked(format!("{TEST}profile")).into(),
            ) && has(&q.subject, "targetIndividual", profile.clone())
        });
    assert_ne!(yes, no);
    yes
}
fn run_one(premise: &Ontology, goal: Option<&Ontology>, how: Semantics, clash: bool) -> usize {
    let limits = Limits::default();
    match premise.consistency(how, &limits).unwrap() {
        Decision::Clash(support) if clash => assert!(!support.is_empty()),
        Decision::Model(m) if !clash => assert!(!m.empty.is_empty()),
        other => panic!("{other:?}"),
    }
    if let Some(goal) = goal {
        let result = premise.entails(goal, how, &limits).unwrap();
        let Decision::Proved(proof) = result else {
            panic!("{result:?}")
        };
        if goal
            .facts()
            .iter()
            .any(|f| f.property == "owl:propertyChainAxiom")
        {
            assert!(proof.iter().any(|f| f.value == "owl:TransitiveProperty"))
        } else {
            assert_eq!(how, Semantics::Direct);
            assert!(proof.is_empty());
        }
        2
    } else {
        1
    }
}

pub(super) fn run(cases: &Cases) {
    use Profile::*;
    let mut agreements = 0;
    let mut grammar = 0;
    let mut horned_differences = BTreeSet::new();
    let mut serialization_differences = BTreeSet::new();
    let mut direct = 0;
    let mut rdf = 0;
    let mut dual = 0;
    let mut compared = 0;
    let mut judges = 0;
    let mut negatives = 0;
    let mut discrepancies = BTreeSet::new();
    let records = cases.of_type("ProfileIdentificationTest");
    assert_eq!(records.len(), 91);
    for case in records {
        let id = cases.text(&case, "identifier").unwrap();
        let mut rejected = BTreeMap::new();
        let mut inputs = vec![];
        for role in ["Premise", "Input", "Conclusion", "NonConclusion"] {
            let mut docs = vec![];
            for (prefix, syntax) in [("fs", Syntax::Functional), ("rdfXml", Syntax::RdfXml)] {
                let key = format!("{prefix}{role}Ontology");
                let Some(body) = cases.text(&case, &key) else {
                    continue;
                };
                let body: String = body
                    .split_inclusive('>')
                    .map(|part| {
                        if part.contains("<!ENTITY") {
                            part.replace('\'', "\"")
                        } else {
                            part.to_owned()
                        }
                    })
                    .collect();
                let data = document(cases, &case, syntax, &body);
                for p in [EL, QL, RL] {
                    let findings = data
                        .violations(p, &Limits::default())
                        .unwrap_or_else(|e| panic!("{id} {key} {e:?}"));
                    if let Some(v) = findings.first() {
                        rejected.entry(p).or_insert_with(|| {
                            format!(
                                "{key}: {} {} {} {}",
                                v.restriction, v.axiom.subject, v.axiom.property, v.axiom.value
                            )
                        });
                    }
                }
                if prefix == "fs"
                    && let Ok(dir) = std::env::var("OWL_COMPARISON")
                {
                    let path = std::path::Path::new(&dir).join(format!("{id}.{key}.ofn.plain.rdf"));
                    let other = document(
                        cases,
                        &case,
                        Syntax::RdfXml,
                        &std::fs::read_to_string(path).unwrap(),
                    );
                    if !super::super::rdf::isomorphic(graph(&data), graph(&other)) {
                        horned_differences.insert((id.clone(), key.clone()));
                        println!(
                            "HORNED-DIFF {id} {key} {} {}",
                            graph(&data).len(),
                            graph(&other).len()
                        )
                    }
                    compared += 1;
                }
                docs.push(data);
            }
            if docs.len() == 2 {
                dual += 1;
                if !super::super::rdf::isomorphic(graph(&docs[0]), graph(&docs[1])) {
                    serialization_differences.insert((id.clone(), role));
                    // The FS conclusion also declares hasAunt. The assertion is identical.
                    let mut fs = graph(&docs[0]);
                    let declaration = Quad::new(
                        NamedNode::new("http://example.org/hasAunt").unwrap(),
                        oxrdf::vocab::rdf::TYPE,
                        NamedNode::new("http://www.w3.org/2002/07/owl#ObjectProperty").unwrap(),
                        GraphName::DefaultGraph,
                    );
                    assert!(fs.remove(&declaration));
                    assert!(super::super::rdf::isomorphic(fs, graph(&docs[1])));
                    println!(
                        "SERIAL-DIFF {id} {role} {} {}",
                        graph(&docs[0]).len(),
                        graph(&docs[1]).len()
                    )
                }
            }
            if let Some(data) = docs.into_iter().next() {
                inputs.push(data)
            }
        }
        for p in [EL, QL, RL] {
            let label = labels(cases, &case, p);
            negatives += usize::from(!label);
            judges += 1;
            let expected = reviewed(&id, p).unwrap_or(label);
            if let Some(value) = reviewed(&id, p) {
                assert_ne!(value, label)
            }
            assert_eq!(
                expected,
                !rejected.contains_key(&p),
                "{id} {p:?} {rejected:?}"
            );
            grammar += 1;
            if label == rejected.contains_key(&p) {
                println!("MISMATCH {id} {p:?} fixture={label} {:?}", rejected.get(&p));
                discrepancies.insert((id.clone(), p));
            } else {
                agreements += 1;
            }
        }
        let only_direct = id.ends_with("-Direct");
        if only_direct
            || cases.text(&case, "rdfXmlPremiseOntology").is_none()
                && cases.text(&case, "fsPremiseOntology").is_some()
        {
            let clash = cases.of_type("InconsistencyTest").contains(&case);
            assert_eq!(inputs.len(), if clash { 1 } else { 2 });
            let n = run_one(&inputs[0], inputs.get(1), Semantics::Direct, clash);
            direct += n;
            if !only_direct {
                let m = run_one(&inputs[0], inputs.get(1), Semantics::RdfBased, clash);
                assert_eq!(n, m);
                rdf += m;
            }
        }
    }
    println!("OWL cross-check dual={dual} Horned={compared}");
    assert_eq!((judges, negatives, direct, rdf), (273, 60, 9, 5));
    assert_eq!(discrepancies.len(), 29);
    assert_eq!(dual, 50);
    assert_eq!(
        serialization_differences,
        BTreeSet::from([("New-Feature-ObjectPropertyChain-001".into(), "Conclusion")])
    );
    if std::env::var_os("OWL_COMPARISON").is_some() {
        assert_eq!(compared, 55);
        // Horned serializes n-ary equality as a star rather than adjacent
        // pairs, also for nested and annotated axioms. W3C supplies the
        // matching adjacent-pair serialization for all five (checked above).
        let known = [
            "equivalent-classes-3-annotation",
            "equivalent-classes-3",
            "no-builtin-prefixes",
            "ontology-annotation-annotation",
            "same-individual-3-annotation",
        ];
        assert_eq!(
            horned_differences,
            known
                .into_iter()
                .map(|name| (format!("FS2RDF-{name}-ar"), "fsPremiseOntology".to_string()))
                .collect()
        );
    }
    println!("OWL-MEASURE grammar {grammar} {judges}");
    println!("OWL-MEASURE labels {agreements} {judges}");
    println!("OWL-MEASURE direct {direct} 9");
    println!("OWL-MEASURE rdf {rdf} 5");
}

// Review of the original labels. Section references: https://www.w3.org/TR/owl2-profiles/
// OWL 2 Conformance 3.1.1.1 covers every input document including a conclusion.
// This oracle is test data, never an exception in the implementation.
fn reviewed(id: &str, p: Profile) -> Option<bool> {
    use Profile::*;
    match (id, p) {
        // 3.2.5: only a single property on the left, not a chain.
        ("FS2RDF-propertychain-2-annotated-ar" | "FS2RDF-propertychain-2-ar", QL) => Some(false),
        // 2.2.5 and 3.2.5: SameIndividual is permitted in EL, excluded in QL.
        (
            "FS2RDF-same-individual-2-annotation-ar" | "FS2RDF-same-individual-3-annotation-ar",
            EL | QL,
        ) => Some(p == EL),
        ("WebOnt-I4.6-003" | "WebOnt-I4.6-004", EL) => Some(true),
        // 2.2.3, 2.2.5: DataHasValue and FunctionalDataProperty. Consistency is separate.
        ("functionality-clash", EL) => Some(true),
        // 4.2.5: the object property productions exclude reflexivity.
        ("New-Feature-ReflexiveProperty-001", RL) => Some(false),
        // 2.2.1: xsd:float.
        ("Plus and Minus Zero are Distinct", EL) => Some(false),
        // 2.2.1, 3.2.1: anonymous individual. 3.2.5: a QL class assertion must name a class.
        ("WebOnt-I5.26-001" | "WebOnt-I5.26-002", EL | QL) => Some(false),
        ("WebOnt-description-logic-104", QL) => Some(false),
        // 3.2.3, 3.2.5: intersection is not a QL subClassExpression in DisjointClasses.
        (
            "WebOnt-I5.26-005"
            | "WebOnt-disjointWith-003"
            | "WebOnt-disjointWith-004"
            | "WebOnt-disjointWith-005"
            | "WebOnt-disjointWith-006"
            | "WebOnt-disjointWith-007"
            | "WebOnt-disjointWith-008"
            | "WebOnt-disjointWith-009",
            QL,
        ) => Some(false),
        // 2.2.3, 3.2.3, 4.2.3: minimum cardinality and union in the conclusion.
        ("WebOnt-I5.26-010", _) => Some(false),
        ("WebOnt-I5.5-005", EL | QL) => Some(false),
        _ => None,
    }
}
