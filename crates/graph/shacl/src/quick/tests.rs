//! The quick check must give the full report, including recursive details and repetitions.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use mere::dataset::{IndexedDataset, IndexedRead, View};
use oxrdf::{Dataset, Graph, NamedNode, Quad, Term, Triple};
use proptest::prelude::*;

use super::shapes::Shape;
use crate::run::{Found, Runner};
use crate::{CompiledShapes, Edition, GraphSelector, ValidationOptions, ValidationReport};

mod circles;
mod definition;
mod each;
mod random;
mod rare;
use random::{Case, case};

const PREFIXES: &str = "PREFIX : <https://e.example/>
    PREFIX sh: <http://www.w3.org/ns/shacl#>
    PREFIX shnex: <http://www.w3.org/ns/shacl-node-expr#>
    PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
    PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
    PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>
    ";

fn data(trig: &str) -> Arc<IndexedDataset> {
    let data = mere::parse_trig(&format!("{PREFIXES}{trig}"), None);
    Arc::new(data.unwrap_or_else(|error| panic!("{error}\n{trig}")))
}

fn graph(turtle: &str) -> Graph {
    let shapes = data(turtle);
    let quads = shapes.quads(View::Live);
    quads
        .map(|quad| Triple::new(quad.subject, quad.predicate, quad.object))
        .collect()
}

/// The report, if rudof can read the shapes and check the data.
fn compare(case: &Case) -> Option<ValidationReport> {
    compare_over(data(&case.data), case)
}

fn compare_over(data: Arc<IndexedDataset>, case: &Case) -> Option<ValidationReport> {
    let shapes = CompiledShapes::new(&graph(&case.shapes)).ok()?;
    let read = IndexedRead::asserted(data, View::Live);
    let run =
        |quick| shapes.validate_by(read.clone(), case.selector.clone(), &case.options(), quick);
    match (run(true), run(false)) {
        (Ok(quick), Ok(full)) => {
            assert_eq!(quick.findings, full.findings, "{case:?}");
            assert_eq!(quick.conforms, full.conforms, "{case:?}");
            assert_eq!(quick.ended, full.ended);
            let as_text = |report: &ValidationReport| report.dataset.as_ref().map(whole);
            assert_eq!(as_text(&quick), as_text(&full), "{case:?}");
            Some(quick)
        },
        (Err(_), Err(_)) => None,
        (quick, full) => panic!("{quick:?}\n{full:?}\n{case:?}"),
    }
}

fn whole(report: &Dataset) -> String {
    let mut quads = report.iter();
    let first = quads.find(|quad| quad.predicate.as_str().ends_with("#conforms"));
    from_node(report, first.unwrap().subject.into())
}

/// A node of a report with all that it leads to, which never leads back.
fn from_node(report: &Dataset, node: Term) -> String {
    let Term::BlankNode(ref blank) = node else {
        return node.to_string();
    };
    let quads = report.quads_for_subject(&blank.clone().into());
    let text = |quad: Quad| format!("{} {}", quad.predicate, from_node(report, quad.object));
    let mut texts: Vec<_> = quads.map(text).collect();
    texts.sort();
    match texts.is_empty() {
        true => node.to_string(),
        false => format!("[{}]", texts.join(" ; ")),
    }
}

fn has_shape(shapes: &CompiledShapes, is_it: impl Fn(&Shape) -> bool) -> bool {
    let read = IndexedRead::asserted(data(""), View::Live);
    let options = ValidationOptions::default();
    let run = shapes.run(read, GraphSelector::Default, &options, true);
    run.with(|runner: &Runner<'_>| runner.quick.shapes.iter().any(is_it))
}

fn place(runner: &Runner<'_>, name: &str) -> usize {
    let name = format!("https://e.example/{name}");
    let mut shapes = runner.shapes.iter();
    let place = shapes.position(|shape| shape.id().to_string() == name);
    place.unwrap()
}

/// Whether a shape refers to itself, so that a node can come back to where it began.
fn circular(case: &Case) -> bool {
    let shapes = CompiledShapes::new(&graph(&case.shapes)).unwrap();
    has_shape(&shapes, |shape| shape.circular)
}

/// How many nodes the quick check settles, and how many it leaves to rudof, which has to find something for each.
fn settled(case: &Case) -> Option<[usize; 2]> {
    let shapes = CompiledShapes::new(&graph(&case.shapes)).ok()?;
    let read = IndexedRead::asserted(data(&case.data), View::Live);
    let run = |quick| shapes.run(read.clone(), case.selector.clone(), &case.options(), quick);
    let (run, alone) = (run(true), run(false));
    run.with(|runner: &Runner<'_>| {
        let mut worker = super::Worker::new(runner.quick);
        let mut numbers = [0, 0];
        for (at, shape) in runner.shapes.iter().enumerate() {
            let Some(targets) = runner.quick.targets(shape) else {
                continue;
            };
            numbers[0] += targets.known.len();
            for (part, nodes) in worker.left(at, &targets.known) {
                numbers[1] += nodes.len();
                let checked = &runner.quick.shapes[part];
                if checked.own_unknown || (part != at && checked.unknown) {
                    continue;
                }
                for node in nodes {
                    let node = run.data.read.term(node).unwrap();
                    let found = alone.with(|rudof| found(rudof, part, at, &node));
                    let shape = shape.id();
                    assert!(!found.findings.is_empty(), "{node} in {shape}: {case:?}");
                }
            }
        }
        Some(numbers)
    })
}

/// What rudof finds for one node.
fn found(runner: &Runner<'_>, shape: usize, parent: usize, node: &Term) -> Found {
    let mut found = Found::default();
    let mut worker = super::Worker::new(runner.quick);
    let mut rudof = runner.rudof(&mut worker);
    let [shape, parent] = [shape, parent].map(|at| runner.shapes[at]);
    let nodes = Some([node.clone()].into_iter().collect());
    rudof.check(shape, parent, nodes, &mut found).unwrap();
    found
}

/// The number of cases, `usual` if the environment does not say.
fn config(usual: u32) -> ProptestConfig {
    let cases = std::env::var("PROPTEST_CASES").ok();
    let cases = cases.and_then(|cases| cases.parse().ok());
    ProptestConfig {
        cases: cases.unwrap_or(usual),
        failure_persistence: None,
        max_shrink_iters: 20_000,
        ..ProptestConfig::default()
    }
}

#[test]
fn random_shapes_have_the_same_report() {
    static CASES: AtomicUsize = AtomicUsize::new(0);
    static WITH_FINDINGS: AtomicUsize = AtomicUsize::new(0);
    static WITHOUT: AtomicUsize = AtomicUsize::new(0);
    static CIRCULAR: AtomicUsize = AtomicUsize::new(0);
    proptest!(config(600), |(case in case(true))| {
        CASES.fetch_add(1, Relaxed);
        if let Some(report) = compare(&case) {
            let count = if report.findings.is_empty() { &WITHOUT } else { &WITH_FINDINGS };
            count.fetch_add(1, Relaxed);
            CIRCULAR.fetch_add(circular(&case).into(), Relaxed);
        }
    });
    let counts = [&CASES, &WITH_FINDINGS, &WITHOUT, &CIRCULAR];
    let [cases, with, without, circular] = counts.map(|it| it.load(Relaxed));
    let counts = format!(
        "{cases} cases, {with} with findings, {without} without, {circular} with a shape that refers to itself"
    );
    println!("{counts}");
    assert!(with > cases / 4 && without > cases / 8, "{counts}");
}

#[test]
fn a_shape_knows_the_circles_that_it_leads_to() {
    let shapes = ":P sh:path :next ; sh:property :P .
        :A sh:targetNode :n ; sh:property :P .
        :B sh:targetNode :n ; sh:node :A .
        :C sh:targetNode :n ; sh:property [ sh:path :next ; sh:node :C ] .
        :D sh:targetNode :n ; sh:node :C .
        :E sh:targetNode :n ; sh:property [ sh:path :next ; sh:minCount 1 ] .";
    let shapes = CompiledShapes::new(&graph(shapes)).unwrap();
    let read = IndexedRead::asserted(data(""), View::Live);
    let options = ValidationOptions::default();
    let run = shapes.run(read, GraphSelector::Default, &options, true);
    let marks = run.with(|runner: &Runner<'_>| {
        ["P", "A", "B", "C", "D", "E"].map(|name| {
            let shape = &runner.quick.shapes[place(runner, name)];
            (shape.circular, shape.entangled)
        })
    });
    let [of_properties, other, none] = [(true, true), (true, false), (false, false)];
    assert_eq!(
        marks,
        [of_properties, of_properties, other, other, other, none]
    );
}

#[test]
fn a_long_way_through_the_data_is_no_circle() {
    let shapes = ":S sh:targetNode :n0 ; sh:property [ sh:path :next ; sh:node :S ; sh:maxCount 1 ] .
        :T sh:targetNode :n0, :n7 ; sh:or ( [ sh:path :next ; sh:someValue :T ] [ sh:path :end ; sh:minCount 1 ] ) .";
    let shapes = CompiledShapes::new(&graph(shapes)).unwrap();
    let left = |trig: String| {
        let read = IndexedRead::asserted(data(&trig), View::Live);
        let options = ValidationOptions::default();
        let run = shapes.run(read, GraphSelector::Default, &options, true);
        run.with(|runner: &Runner<'_>| {
            let mut worker = super::Worker::new(runner.quick);
            let mut left = |name: &str| {
                let at = place(runner, name);
                let targets = runner.quick.targets(runner.shapes[at]).unwrap();
                let left = worker.left(at, &targets.known);
                left.iter().map(|(_, nodes)| nodes.len()).sum::<usize>()
            };
            [left("S"), left("T")]
        })
    };
    let next = |from: usize, to: usize| format!(":n{from} :next :n{to} .\n");
    let line: String = (0..50_000).map(|at| next(at, at + 1)).collect();
    assert_eq!(left(format!("{line} :n50000 :end 1 .")), [0, 0]);
    // The last one is wrong, and so all are.
    assert_eq!(left(format!("{line} :n50000 :next 1, 2 .")), [1, 2]);
    let circle = format!("{line} :n50000 :next :n0 .");
    assert_eq!(left(circle), [1, 2]);
    // Out of the circle, there is an end for one of them, and so for all.
    assert_eq!(
        left(format!("{line} :n50000 :next :n0 . :n0 :end 1 .")),
        [1, 0]
    );
}

/// A rule that is too strict costs time without changing a report.
#[test]
fn only_what_is_wrong_is_left() {
    static SETTLED: AtomicUsize = AtomicUsize::new(0);
    static LEFT: AtomicUsize = AtomicUsize::new(0);
    proptest!(config(600), |(case in case(false))| {
        if let Some([all, left]) = settled(&case) {
            SETTLED.fetch_add(all, Relaxed);
            LEFT.fetch_add(left, Relaxed);
        }
    });
    println!("{SETTLED:?} nodes, {LEFT:?} left");
}

#[test]
fn a_verdict_is_not_a_property_report() {
    let case = Case {
        data: ":a :p :a . :b sh:shape :S0 . :c :p :a .".into(),
        shapes: r#"
        :S0 sh:targetNode :a, :b, 1, "one"@en, :nowhere ;
            sh:node :S0 ;
            sh:property [ sh:path ( :p [ sh:inversePath :p ] ) ;
                sh:closed sh:ByTypes ;
                sh:property [ sh:path [ sh:alternativePath ( :p :r ) ] ; sh:class :C ] ] .
        "#
        .into(),
        selector: GraphSelector::Default,
        edition: Edition::V1_0,
        disallows: None,
        as_rdf: false,
    };
    let report = compare(&case).unwrap();
    assert!(report.findings.iter().any(|it| {
        it.constraint_component
            .to_string()
            .ends_with("#ClassConstraintComponent>")
    }));
}

#[test]
fn data_targets_are_in_addition_to_the_declared_targets() {
    let case = Case {
        data: ":b sh:shape :S0, :Absent . :c sh:shape :S0 .".into(),
        shapes: ":S0 sh:targetNode :c ; sh:class :C .".into(),
        selector: GraphSelector::Default,
        edition: Edition::V1_0,
        disallows: None,
        as_rdf: true,
    };
    let report = compare(&case).unwrap();
    assert_eq!(report.findings.len(), 2);
}

#[test]
fn a_list_with_a_malformed_end_must_report_a_violation() {
    let case = Case {
        data: "rdf:nil rdf:first :a .".into(),
        shapes: ":S0 sh:targetNode () ; sh:maxListLength 1 .".into(),
        selector: GraphSelector::Union,
        edition: Edition::V1_0,
        disallows: None,
        as_rdf: false,
    };
    assert_eq!(compare(&case).unwrap().findings.len(), 1);
    assert_eq!(settled(&case), Some([1, 1]));
}

#[test]
fn recursive_details_match_even_if_only_one_target_fails() {
    let case = Case {
        data: ":a :p :a . :a :p (1) .".into(),
        shapes: r#":S0 sh:targetNode :a, :b, 1, "one"@en, :nowhere ;
              sh:or ( [ sh:path [ sh:oneOrMorePath :p ] ; sh:class :C ] :S0 ) ;
              sh:disjoint :q ."#
            .into(),
        selector: GraphSelector::Default,
        edition: Edition::V1_0,
        disallows: None,
        as_rdf: false,
    };
    let shapes = CompiledShapes::new(&graph(&case.shapes)).unwrap();
    let read = IndexedRead::asserted(data(&case.data), View::Live);
    let run = |quick| {
        shapes
            .validate_by(read.clone(), case.selector.clone(), &case.options(), quick)
            .unwrap()
            .findings
    };
    let expected = run(false);
    assert!(!expected.is_empty());
    for _ in 0..8 {
        assert_eq!(run(false), expected, "full validation changed");
        assert_eq!(run(true), expected, "shortcut changed the results");
    }
}

#[test]
fn recursive_details_on_overlapping_targets() {
    let shapes = CompiledShapes::new(&graph(r#":S sh:targetSubjectsOf :next ; sh:property [ sh:path :next ; sh:node :T ] .
            :T sh:targetObjectsOf :next ; sh:and ( [ sh:path :next ; sh:node :S ] :S ) ; sh:node :R .
            :P sh:path :next ; sh:or ( [ sh:path :next ; sh:minCount 1 ; sh:node :S ] [ sh:path :end ; sh:minCount 1 ] ) ; sh:minCount 1 ; sh:severity sh:Debug .
            :R sh:or ( [ sh:path :up ; sh:someValue :R ] [ sh:path :end ; sh:minCount 1 ] ) ."#)).unwrap();
    let input = r#":n6 :next :n4 .
:n3 :next :n1 .
:n5 :next :n5 .
:n1 :next :n2 .
:n2 :next :n6 .
:n5 :next :n2 .
:n0 :next :n4 .
:n2 :next :n3 .
:n3 :next :n6 .
:n5 :next :n6 .
:n3 :next :n2 .
:n3 :next :n5 .
:n3 :up :n1 .
:n4 :up :n5 .
:n5 :up :n3 ."#;
    let reversed = input.lines().rev().collect::<Vec<_>>().join("\n");
    for recursion in [crate::Recursion::Least, crate::Recursion::Greatest] {
        let options = ValidationOptions {
            recursion,
            ..ValidationOptions::default()
        };
        let mut baseline = None;
        for source in [input, reversed.as_str()] {
            let read = IndexedRead::asserted(data(source), View::Live);
            let run = |quick| {
                shapes
                    .validate_by(read.clone(), GraphSelector::Default, &options, quick)
                    .unwrap()
                    .findings
            };
            let expected = baseline.get_or_insert_with(|| run(false));
            assert!(!expected.is_empty());

            for _ in 0..24 {
                assert_eq!(run(false), *expected, "full validation changed");
            }
            for _ in 0..24 {
                assert_eq!(run(true), *expected, "shortcut changed the results");
            }
        }
    }
}
#[test]
fn a_member_failure_keeps_order_and_multiplicity() {
    let shapes = CompiledShapes::new(&graph(":S sh:targetNode :a ; sh:property [ sh:path :items ; sh:memberShape [ sh:nodeKind sh:IRI ] ] .")).unwrap();
    let read = IndexedRead::asserted(data(":a :items (1 :b :b :c 2 1 1) ."), View::Live);
    for quick in [true, false] {
        let report = shapes
            .validate_by(
                read.clone(),
                GraphSelector::Default,
                &ValidationOptions::default(),
                quick,
            )
            .unwrap();
        let [parent] = report.findings.as_slice() else {
            panic!("expected one list violation")
        };
        let nodes: Vec<_> = parent
            .details()
            .iter()
            .map(|f| f.focus_node.clone())
            .collect();
        assert_eq!(
            nodes,
            [1, 2, 1, 1].map(|n| Term::from(oxrdf::Literal::from(n)))
        );
    }
}
