use oxrdf::vocab::rdf;
use oxrdf::{BlankNode, GraphName, Literal, Quad, Term, Triple};

use super::*;

fn iri(local: &str) -> NamedNode {
    NamedNode::new_unchecked(format!("https://example.test/{local}"))
}

fn shapes(turtle: &str) -> Graph {
    mere::parse_turtle(turtle, None)
        .unwrap()
        .quads(View::Live)
        .map(|quad| Triple::new(quad.subject, quad.predicate, quad.object))
        .collect()
}

fn validate_1_0(
    data: &Arc<IndexedDataset>,
    selector: GraphSelector,
    shapes: &Graph,
) -> ValidationReport {
    let options = ValidationOptions {
        edition: Edition::V1_0,
        as_rdf: true,
        ..ValidationOptions::default()
    };
    let data = IndexedRead::asserted(data.clone(), View::Live);
    validate_with(data, selector, shapes, &options).unwrap()
}

fn as_rdf(report: &ValidationReport) -> &Dataset {
    report.dataset.as_ref().expect("the report as RDF")
}

#[test]
fn named_live_view_cannot_borrow_required_property_from_other_graphs_or_history() {
    let kept = iri("kept");
    let missing = iri("required");
    let subject = iri("river-map");
    let dataset = Arc::new(IndexedDataset::from_quads([
        (
            Quad::new(
                subject.clone(),
                iri("seen"),
                Literal::from("yes"),
                kept.clone(),
            ),
            true,
        ),
        (
            Quad::new(
                subject.clone(),
                missing.clone(),
                Literal::from("yes"),
                iri("other"),
            ),
            true,
        ),
        (
            Quad::new(
                subject.clone(),
                missing.clone(),
                Literal::from("yes"),
                GraphName::DefaultGraph,
            ),
            true,
        ),
        (
            Quad::new(
                subject.clone(),
                missing.clone(),
                Literal::from("yes"),
                kept.clone(),
            ),
            false,
        ),
    ]));
    let shapes = shapes(
        r#"
        @prefix sh: <http://www.w3.org/ns/shacl#> .
        @prefix ex: <https://example.test/> .
        ex:shape a sh:NodeShape ; sh:targetNode ex:river-map ;
            sh:property [ sh:path ex:required ; sh:minCount 1 ; sh:message "Required property" ] .
    "#,
    );
    let selected = GraphSelector::Named(kept.into());
    let options = ValidationOptions {
        as_rdf: true,
        ..ValidationOptions::default()
    };
    let read = IndexedRead::asserted(dataset.clone(), View::Live);
    let live = validate_with(read, selected.clone(), &shapes, &options).unwrap();
    assert!(!live.conforms);
    let [finding] = live.findings.as_slice() else {
        panic!("Expected one finding")
    };
    assert_eq!(finding.focus_node, Term::from(subject));
    assert_eq!(
        finding.path.as_ref().and_then(PropertyPath::predicate),
        Some(&missing)
    );
    assert_eq!(finding.message.as_deref(), Some("Required property"));
    assert!(as_rdf(&live).iter().any(|quad| quad.predicate.as_str()
        == "http://www.w3.org/ns/shacl#conforms"
        && quad.object == Literal::from(false)));
    assert!(
        validate(dataset.clone(), View::History, selected, &shapes)
            .unwrap()
            .conforms
    );
    assert!(
        validate(dataset.clone(), View::Live, GraphSelector::Default, &shapes)
            .unwrap()
            .conforms
    );
    assert!(
        validate(dataset, View::Live, GraphSelector::Union, &shapes)
            .unwrap()
            .conforms
    );
}

#[test]
fn sparql_constraints_use_the_same_named_graph() {
    let kept = iri("kept");
    let subject = iri("river-map");
    let dataset = IndexedDataset::from_quads([
        (
            Quad::new(
                subject.clone(),
                iri("seen"),
                Literal::from("yes"),
                kept.clone(),
            ),
            true,
        ),
        (
            Quad::new(
                subject.clone(),
                iri("required"),
                Literal::from("yes"),
                iri("other"),
            ),
            true,
        ),
    ]);
    let shapes = shapes(
        r#"
        @prefix sh: <http://www.w3.org/ns/shacl#> .
        @prefix ex: <https://example.test/> .
        ex:shape a sh:NodeShape ; sh:targetNode ex:river-map ;
            sh:sparql [ sh:select "SELECT $this WHERE { FILTER NOT EXISTS { $this <https://example.test/required> ?value } }" ] .
    "#,
    );
    let report = validate(
        dataset,
        View::Live,
        GraphSelector::Named(kept.into()),
        &shapes,
    )
    .unwrap();
    assert!(!report.conforms);
    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].focus_node, Term::from(subject));
}

#[test]
fn sparql_binds_blank_nodes_and_keeps_shapes_out_of_the_data_union() {
    let subject = oxrdf::BlankNode::new("focus").unwrap();
    let data = Arc::new(IndexedDataset::from_quads([
        (
            Quad::new(subject.clone(), iri("seen"), iri("yes"), iri("kept")),
            true,
        ),
        (
            Quad::new(subject.clone(), iri("seen"), iri("yes"), iri("also-kept")),
            true,
        ),
    ]));
    let shapes = shapes(
        r#"
        @prefix sh: <http://www.w3.org/ns/shacl#> .
        @prefix ex: <https://example.test/> .
        [] a sh:NodeShape ; sh:targetSubjectsOf ex:seen ; ex:marker 42 ;
           sh:sparql ex:check .
        ex:check sh:select """SELECT $this WHERE {
            GRAPH $shapesGraph { $currentShape <https://example.test/marker> 42 }
            $this <https://example.test/seen> <https://example.test/yes>
            FILTER NOT EXISTS { ?s <https://example.test/marker> 42 }
            FILTER NOT EXISTS { GRAPH <https://example.test/kept> { ?s ?p ?o } }
        }""" .
    "#,
    );
    let report = validate_1_0(&data, GraphSelector::Union, &shapes);
    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].focus_node, Term::from(subject));
    assert!(as_rdf(&report).iter().any(|q| q.predicate.as_str()
        == "http://www.w3.org/ns/shacl#sourceConstraint"
        && q.object == iri("check")));
    assert!(validate_1_0(&data, GraphSelector::Default, &shapes).conforms);
    let newer = validate(data, View::Live, GraphSelector::Union, &shapes).unwrap();
    assert!(newer.conforms, "SHACL 1.2 does not show queries the shapes");
}

#[test]
fn only_disallowed_severities_keep_data_from_conforming() {
    let shapes = shapes(
        r#"
        @prefix sh: <http://www.w3.org/ns/shacl#> .
        @prefix ex: <https://example.test/> .
        ex:debug sh:targetNode ex:a ; sh:nodeKind sh:Literal ; sh:severity sh:Debug .
        ex:warning sh:targetNode ex:b ; sh:nodeKind sh:Literal ; sh:severity sh:Warning .
    "#,
    );
    let data = Arc::new(IndexedDataset::from_quads([]));
    let sh = |local: &str| NamedNode::new_unchecked(format!("http://www.w3.org/ns/shacl#{local}"));
    let run = |disallowed: &[&str]| {
        let options = ValidationOptions {
            conformance_disallows: Some(disallowed.iter().map(|name| sh(name)).collect()),
            as_rdf: true,
            ..ValidationOptions::default()
        };
        let data = IndexedRead::asserted(data.clone(), View::Live);
        validate_with(data, GraphSelector::Default, &shapes, &options).unwrap()
    };
    let default = validate(data.clone(), View::Live, GraphSelector::Default, &shapes).unwrap();
    assert!(!default.conforms, "the warning");
    assert_eq!(default.findings.len(), 2);
    let relaxed = run(&["Violation"]);
    assert!(relaxed.conforms);
    assert_eq!(relaxed.findings.len(), 2);
    assert!(as_rdf(&relaxed).iter().any(|quad| {
        quad.predicate == sh("conformanceDisallows") && quad.object == sh("Violation")
    }));
    assert!(!run(&["Violation", "Debug"]).conforms);
}

#[test]
fn sparql_path_substitution_preserves_literals_and_works_for_complex_paths() {
    let data = IndexedDataset::from_quads([
        (
            Quad::new(iri("a"), iri("p"), iri("b"), GraphName::DefaultGraph),
            true,
        ),
        (
            Quad::new(
                iri("b"),
                iri("q"),
                Literal::from("$PATH"),
                GraphName::DefaultGraph,
            ),
            true,
        ),
    ]);
    let shapes = shapes(
        r#"
        @prefix sh: <http://www.w3.org/ns/shacl#> .
        @prefix ex: <https://example.test/> .
        ex:s sh:targetNode ex:a ; sh:path (ex:p ex:q) ;
             sh:sparql [ sh:select """SELECT $this ?value WHERE {
                 $this ?PATH ?value . FILTER (?value = "$PATH")
             }""" ] .
    "#,
    );
    let report = validate(data, View::Live, GraphSelector::Default, &shapes).unwrap();
    assert_eq!(report.findings.len(), 1);
    assert_eq!(
        report.findings[0].value,
        Some(Literal::from("$PATH").into())
    );
}

#[test]
fn prohibited_operations_are_rejected_even_when_a_shape_has_no_targets() {
    for (query, expected) in [
        ("SELECT $this WHERE { MINUS { $this ?p ?o } }", "MINUS"),
        ("SELECT ?value WHERE { $this <urn:p> ?value }", "project"),
        ("SELECT $this WHERE { $this ?p $PATH }", "predicate"),
    ] {
        let graph = shapes(&format!(
            r#"
            @prefix sh: <http://www.w3.org/ns/shacl#> .
            <urn:unused> a sh:NodeShape ; sh:sparql [ sh:select "{query}" ] .
        "#
        ));
        let data = IndexedDataset::from_quads([]);
        let err = validate(data, View::Live, GraphSelector::Union, &graph).unwrap_err();
        assert!(err.to_string().contains(expected), "{query}: {err}");
    }
}

#[test]
fn otherwise_equal_findings_keep_each_constraint_and_its_message_language() {
    let shapes = shapes(
        r#"
        @prefix sh: <http://www.w3.org/ns/shacl#> .
        @prefix ex: <https://example.test/> .
        ex:s sh:targetNode ex:a ; sh:sparql ex:first, ex:second .
        ex:first sh:select """SELECT $this ("hola"@es AS ?message) WHERE {}""" .
        ex:second sh:select """SELECT $this ("hola"@es AS ?message) WHERE {}""" .
    "#,
    );
    let data = Arc::new(IndexedDataset::from_quads([]));
    let options = ValidationOptions {
        as_rdf: true,
        ..ValidationOptions::default()
    };
    let read = IndexedRead::asserted(data, View::Live);
    let report = validate_with(read, GraphSelector::Union, &shapes, &options).unwrap();
    let sources: Vec<_> = report
        .findings
        .iter()
        .map(|finding| finding.source_constraint.clone())
        .collect();
    assert_eq!(
        sources,
        [Some(iri("first").into()), Some(iri("second").into())]
    );
    let message = Literal::new_language_tagged("hola", "es").unwrap();
    assert_eq!(
        as_rdf(&report)
            .iter()
            .filter(
                |q| q.predicate.as_str() == "http://www.w3.org/ns/shacl#resultMessage"
                    && q.object == message
            )
            .count(),
        2
    );
}

#[test]
fn a_report_has_blank_nodes_of_its_own() {
    let shapes = shapes(
        r"
        @prefix sh: <http://www.w3.org/ns/shacl#> .
        @prefix ex: <https://example.test/> .
        ex:s sh:targetClass ex:Node ; sh:property [ sh:path ( ex:a ex:b ) ; sh:minCount 1 ] .
    ",
    );
    // `_:1`, `_:a` and `_:10` are among them.
    let nodes = (0..40_u8).map(|at| {
        let node = BlankNode::new_unchecked(format!("{at:x}"));
        let node = Quad::new(node, rdf::TYPE, iri("Node"), GraphName::DefaultGraph);
        (node, true)
    });
    let read = IndexedRead::asserted(IndexedDataset::from_quads(nodes), View::Live);
    let options = ValidationOptions {
        as_rdf: true,
        ..ValidationOptions::default()
    };
    let report = validate_with(read, GraphSelector::Default, &shapes, &options).unwrap();
    assert_eq!(report.findings.len(), 40);
    let subjects = as_rdf(&report).iter().map(|quad| Term::from(quad.subject));
    let subjects: std::collections::HashSet<_> = subjects.collect();
    // The report, its results, and two for each path.
    assert_eq!(subjects.len(), 1 + 40 + 40 * 2);
    let mut nodes = report.findings.iter().map(|it| &it.focus_node);
    assert!(nodes.all(|node| !subjects.contains(node)));
}

#[test]
fn custom_component_round_trips_through_the_compiled_schema() {
    let source = shapes(
        r#"
        @prefix sh: <http://www.w3.org/ns/shacl#> .
        @prefix ex: <https://example.test/> .
        ex:match a sh:ConstraintComponent ; sh:parameter [ sh:path ex:wanted ] ;
            sh:message "expected {?wanted}" ; sh:validator ex:ask .
        ex:ask a sh:SPARQLAskValidator ; sh:ask "ASK { FILTER($value = $wanted) }" .
        ex:s sh:targetNode "yes", "wrong" ; ex:wanted "yes" .
    "#,
    );
    let rebuilt: OxigraphInMemory = CompiledShapes::new(&source)
        .unwrap()
        .schema
        .build_graph()
        .unwrap();
    let rebuilt: Graph = rebuilt.quads().map(Triple::from).collect();
    for graph in [&source, &rebuilt] {
        let report = validate(
            IndexedDataset::from_quads([]),
            View::Live,
            GraphSelector::Default,
            graph,
        )
        .unwrap();
        let [finding] = report.findings.as_slice() else {
            panic!("expected one violation")
        };
        assert_eq!(finding.constraint_component, Term::from(iri("match")));
        assert_eq!(finding.focus_node, Term::from(Literal::from("wrong")));
        assert_eq!(finding.message.as_deref(), Some("expected yes"));
        assert_eq!(finding.source_constraint, None);
    }
}

#[test]
fn unused_custom_validator_cannot_rebind_a_parameter() {
    let source = shapes(
        r#"
        @prefix sh: <http://www.w3.org/ns/shacl#> .
        @prefix ex: <https://example.test/> .
        ex:c a sh:ConstraintComponent ; sh:parameter [ sh:path ex:wanted ] ;
            sh:validator [ a sh:SPARQLAskValidator ; sh:ask "ASK { BIND(1 AS ?wanted) }" ] .
    "#,
    );
    let err = validate(
        IndexedDataset::from_quads([]),
        View::Live,
        GraphSelector::Default,
        &source,
    )
    .unwrap_err();
    assert!(err.to_string().contains("pre-bound"), "{err}");
}

#[test]
fn from_clauses_restrict_the_selected_dataset() {
    let data = Arc::new(IndexedDataset::from_quads([
        (
            Quad::new(
                iri("node"),
                iri("marker"),
                Literal::from(true),
                GraphName::DefaultGraph,
            ),
            true,
        ),
        (
            Quad::new(
                iri("node"),
                iri("marker"),
                Literal::from(true),
                iri("off-scope"),
            ),
            true,
        ),
    ]));
    let run = |query: &str| {
        let source = shapes(&format!(
            r#"
            @prefix sh: <http://www.w3.org/ns/shacl#> .
            @prefix ex: <https://example.test/> .
            ex:s sh:targetNode ex:node ; ex:shapeMarker true ; sh:sparql [ sh:select """{query}""" ] .
        "#
        ));
        validate_1_0(&data, GraphSelector::Default, &source).conforms
    };
    let missing = "WHERE { FILTER NOT EXISTS { $this <https://example.test/marker> true } }";
    assert!(run(&format!("SELECT $this {missing}")));
    assert!(!run(&format!(
        "SELECT $this FROM <https://example.test/off-scope> {missing}"
    )));
    let named = "WHERE { GRAPH ?g { ?s <https://example.test/shapeMarker> true } }";
    assert!(!run(&format!("SELECT $this {named}")));
    assert!(run(&format!(
        "SELECT $this FROM NAMED <https://example.test/off-scope> {named}"
    )));
}

#[test]
fn a_blank_matcher_can_join_a_path_to_a_triple_with_a_blank_focus() {
    let focus = oxrdf::BlankNode::new("focus").unwrap();
    let data = IndexedDataset::from_quads([
        (
            Quad::new(focus.clone(), iri("p"), iri("b"), GraphName::DefaultGraph),
            true,
        ),
        (
            Quad::new(
                iri("b"),
                iri("q"),
                Literal::from(true),
                GraphName::DefaultGraph,
            ),
            true,
        ),
    ]);
    let source = shapes(
        r#"
        @prefix sh: <http://www.w3.org/ns/shacl#> .
        @prefix ex: <https://example.test/> .
        ex:s sh:targetSubjectsOf ex:p ;
            sh:sparql [ sh:select """SELECT $this WHERE {
                $this <https://example.test/p>+ _:v . _:v <https://example.test/q> true
            }""" ] .
    "#,
    );
    let report = validate(data, View::Live, GraphSelector::Default, &source).unwrap();
    let [finding] = report.findings.as_slice() else {
        panic!("expected one violation")
    };
    assert_eq!(finding.focus_node, Term::from(focus));
}

#[test]
fn recursive_people_in_both_engines_and_both_directions() {
    let person = shapes(
        r#"
        @prefix sh: <http://www.w3.org/ns/shacl#> .
        @prefix : <https://example.test/> .
        :Person sh:targetNode :alice ; sh:property [
            sh:path :knows ; sh:minCount 1 ; sh:node :Person
        ] ."#,
    );
    let compiled = CompiledShapes::new(&person).unwrap();
    for (tail, closed) in [("alice", true), ("nobody", false)] {
        let data = IndexedRead::asserted(
            IndexedDataset::from_quads(
                [
                    Quad::new(
                        iri("alice"),
                        iri("knows"),
                        iri("bob"),
                        GraphName::DefaultGraph,
                    ),
                    Quad::new(iri("bob"), iri("knows"), iri(tail), GraphName::DefaultGraph),
                ]
                .map(|q| (q, true)),
            ),
            View::Live,
        );
        for recursion in [Recursion::Least, Recursion::Greatest] {
            for quick in [true, false] {
                let options = ValidationOptions {
                    recursion,
                    as_rdf: true,
                    ..Default::default()
                };
                let report = compiled
                    .validate_by(data.clone(), GraphSelector::Default, &options, quick)
                    .unwrap();
                assert_eq!(report.recursion, recursion);
                assert_eq!(report.ended, Ended::Complete);
                assert_eq!(
                    report.conforms,
                    closed && recursion == Recursion::Greatest,
                    "{tail} {recursion:?} {quick}"
                );
                assert_eq!(report.conforms, report.findings.is_empty());
                assert!(report.dataset.is_some());
            }
        }
    }
    let negative = shapes("@prefix sh: <http://www.w3.org/ns/shacl#> . <urn:s> sh:not <urn:s> .");
    assert!(CompiledShapes::new(&negative).is_err());
}

mod validation_scope;

#[test]
fn preserves_the_report_details_even_without_an_rdf_copy() {
    let shapes = shapes(
        r#"
        @prefix sh: <http://www.w3.org/ns/shacl#> .
        @prefix ex: <https://example.test/> .
        ex:S sh:targetNode ex:a ; sh:node ex:Inner ;
             sh:message "outer"@en, "extérieur"@fr .
        ex:Inner sh:nodeKind sh:Literal ; sh:message "literal"@en, "littéral"@fr .
    "#,
    );
    let data = Arc::new(IndexedDataset::from_quads([]));
    let report = validate_with(
        IndexedRead::asserted(data, View::Live),
        GraphSelector::Default,
        &shapes,
        &ValidationOptions {
            as_rdf: false,
            ..ValidationOptions::default()
        },
    )
    .unwrap();
    assert!(report.dataset.is_none());
    assert_eq!(report.findings.len(), 1);
    let finding = &report.findings[0];
    assert_eq!(finding.message.as_deref(), Some("outer"));
    assert_eq!(
        finding.messages().collect::<Vec<_>>(),
        [(Some("en"), "outer"), (Some("fr"), "extérieur")]
    );
    assert_eq!(finding.details().len(), 1);
    let inner = &finding.details()[0];
    assert_eq!(inner.focus_node, Term::from(iri("a")));
    assert_eq!(inner.source_shape, Some(iri("Inner").into()));
    assert_eq!(
        inner.messages().collect::<Vec<_>>(),
        [(Some("en"), "literal"), (Some("fr"), "littéral")]
    );
    assert!(inner.details().is_empty());
}
