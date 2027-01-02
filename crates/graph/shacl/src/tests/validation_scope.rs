use super::*;

#[test]
fn reject_a_service_before_discarding_an_unused_property() {
    for (property, text) in [
        (
            "select",
            "SELECT * WHERE { SERVICE <urn:forbidden> { ?s ?p ?o } }",
        ),
        ("ask", "ASK { SERVICE SILENT <urn:forbidden> { ?s ?p ?o } }"),
        (
            "construct",
            "CONSTRUCT { ?s ?p ?o } WHERE { SERVICE ?endpoint { ?s ?p ?o } }",
        ),
        (
            "update",
            "DELETE { ?s ?p ?o } WHERE { SERVICE <urn:forbidden> { ?s ?p ?o } }",
        ),
        (
            "sparqlExpr",
            "EXISTS { SERVICE <urn:forbidden> { ?s ?p ?o } }",
        ),
    ] {
        let make = |value| {
            shapes(&format!(
                r#"<urn:unused> <http://www.w3.org/ns/shacl#{property}> "{value}" ."#
            ))
        };
        let error = CompiledShapes::new(&make(text)).unwrap_err();
        assert!(
            error.to_string().to_ascii_uppercase().contains("SERVICE"),
            "{text}: {error}"
        );
        CompiledShapes::new(&make("ASK { <urn:SERVICE> ?p ?o }")).unwrap();
    }
}

#[test]
fn a_reverse_path_binds_the_source_in_both_editions() {
    let data = Arc::new(IndexedDataset::from_quads([
        (
            Quad::new(iri("b"), iri("p"), iri("a"), GraphName::DefaultGraph),
            true,
        ),
        (
            Quad::new(iri("a"), iri("p"), iri("c"), GraphName::DefaultGraph),
            true,
        ),
    ]));
    let graph = |pattern| {
        shapes(&format!(
            r#"@prefix sh: <http://www.w3.org/ns/shacl#> .
               @prefix ex: <https://example.test/> .
               ex:s sh:targetNode ex:a ; sh:path ex:p ;
                    sh:sparql [ sh:select "SELECT $this ?value WHERE {{ {pattern} }}" ] ."#
        ))
    };
    let reverse = graph("?value $PATH $this");
    let invalid = graph("$this ^$PATH ?value");
    let with_service = graph("$this ^$PATH ?value . SERVICE <urn:no> { ?s ?p ?o }");
    for edition in [Edition::V1_0, Edition::V1_2] {
        let options = ValidationOptions {
            edition,
            ..ValidationOptions::default()
        };
        let run = |shapes| {
            let read = IndexedRead::asserted(data.clone(), View::Live);
            validate_with(read, GraphSelector::Default, shapes, &options)
        };
        let report = run(&reverse).unwrap();
        assert_eq!(report.findings.len(), 1);
        assert_eq!(report.findings[0].value, Some(iri("b").into()));
        assert!(run(&invalid).unwrap_err().to_string().contains("predicate"));
        let refusal = run(&with_service).unwrap_err().to_string();
        assert!(
            refusal.to_ascii_uppercase().contains("SERVICE"),
            "{refusal}"
        );
    }
}

#[test]
fn exhausting_a_shared_run_never_reports_conformance() {
    let schema = CompiledShapes::new(&shapes(
        r#"
        @prefix sh: <http://www.w3.org/ns/shacl#> .
        <urn:shape> a sh:NodeShape ; sh:targetNode <urn:node> ; sh:nodeKind sh:IRI .
    "#,
    ))
    .unwrap();
    let read = IndexedRead::asserted(Arc::new(IndexedDataset::from_quads([])), View::Live);
    let check = |run| {
        schema.validate(
            read.clone(),
            GraphSelector::Default,
            &ValidationOptions {
                run: Some(run),
                ..ValidationOptions::default()
            },
        )
    };
    let fresh = |max| {
        ValidationRun::new(ValidationLimits {
            max_validation_steps: Some(max),
            ..ValidationLimits::default()
        })
    };
    let measured = fresh(usize::MAX);
    assert!(check(measured.clone()).unwrap().conforms);
    let steps = measured.steps().unwrap();
    assert!(steps > 0);
    let shared = fresh(steps);
    assert!(check(shared.clone()).unwrap().conforms);
    assert!(
        matches!(check(shared),Err(ValidationError::Incomplete(ValidationLimit::ValidationSteps(max))) if max==steps)
    );
    assert!(check(fresh(steps)).unwrap().conforms);
}

const FUNCTIONS: &str = r#"
    @prefix : <https://example.test/> .
    @prefix sh: <http://www.w3.org/ns/shacl#> .
    @prefix shnex: <http://www.w3.org/ns/shacl-node-expr#> .
    : a sh:ShapesGraph ; sh:declare [ sh:prefix "" ; sh:namespace "https://example.test/" ] .
    :clock a sh:ListParameterExpressionFunction ; sh:bodyExpression [ sh:sparqlExpr "NOW()" ] .
    :greet a sh:ListParameterExpressionFunction ;
        sh:parameter [ sh:path shnex:arg0 ] , [ sh:path shnex:arg1 ; sh:optional true ] ;
        sh:bodyExpression [ sh:sparqlExpr "CONCAT(COALESCE($arg1, 'Hello'), ' ', $arg0)" ] .
    :count a sh:ListParameterExpressionFunction ;
        sh:bodyExpression [ sh:select "SELECT (COUNT(?f) AS ?n) { $arg0 :knows ?f }" ] .
"#;

fn compiled(condition: &str) -> CompiledShapes {
    let graph = shapes(&format!(
        r#"{FUNCTIONS}
        :S sh:targetNode :a ; sh:sparql [ sh:select "SELECT $this WHERE {{ {condition} }}" ] .
    "#
    ));
    CompiledShapes::new(&graph).unwrap()
}

#[test]
fn nested_functions_share_the_validation_clock_and_preserve_missing_arguments() {
    let read = IndexedRead::asserted(IndexedDataset::from_quads([]), View::Live);
    let schema = compiled(
        "FILTER(NOW() = :clock() && STR(:clock()) = '2001-02-03T04:05:06Z' && :greet('Ada', ?missing) = 'Hello Ada')",
    );
    for year in [2001, 2002] {
        let time = format!("{year}-02-03T04:05:06Z").parse().unwrap();
        let options = ValidationOptions {
            run: Some(ValidationRun::at(ValidationLimits::default(), time)),
            ..ValidationOptions::default()
        };
        for _ in 0..2 {
            let report = schema
                .validate(read.clone(), GraphSelector::Default, &options)
                .unwrap();
            assert_eq!(report.findings.len(), usize::from(year == 2001));
        }
    }
}

#[test]
fn nested_queries_read_only_the_selected_graph() {
    let data = [("g", "b"), ("h", "c"), ("h", "d")]
        .map(|(g, o)| (Quad::new(iri("a"), iri("knows"), iri(o), iri(g)), true));
    let read = IndexedRead::asserted(IndexedDataset::from_quads(data), View::Live);
    let schema = compiled("FILTER(:count($this) = 1)");
    for (name, count) in [("g", 1), ("h", 0)] {
        let report = schema
            .validate(
                read.clone(),
                GraphSelector::Named(iri(name).into()),
                &ValidationOptions::default(),
            )
            .unwrap();
        assert_eq!(report.findings.len(), count);
    }
}
