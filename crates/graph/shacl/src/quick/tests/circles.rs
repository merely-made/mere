//! Shapes that lead back to themselves, over data that goes in circles.

use proptest::collection::vec;
use proptest::sample::select;

use mere::query::{CancellationToken, Ended, Limit, QueryLimits};

use super::super::Worker;
use super::random::lines;
use super::*;

/// `?` stands for `:S` or `:T`, which can lead to each other. `:R` leads only to itself.
const RULES: &str = "
    sh:or ( [ sh:path :next ; sh:someValue ? ] [ sh:path :end ; sh:minCount 1 ] )
    sh:or ( [ sh:path :next ; sh:someValue ? ] [ sh:path :end ; sh:minCount 1 ] )
    sh:or ( [ sh:path :next ; sh:minCount 1 ; sh:node ? ] [ sh:path :end ; sh:minCount 1 ] )
    sh:or ( [ sh:path ( :next :next ) ; sh:someValue ? ] ? )
    sh:and ( [ sh:path :next ; sh:node ? ] ? )
    sh:property [ sh:path :next ; sh:node ? ]
    sh:property [ sh:path :next ; sh:qualifiedValueShape ? ; sh:qualifiedMinCount 1 ]
    sh:property :P
    sh:node :R
    sh:not :R
    sh:xone ( :R [ sh:path :end ; sh:minCount 1 ] )
    sh:property [ sh:path :next ; sh:minCount 2 ; sh:severity sh:Debug ]
    sh:property [ sh:path :end ; sh:minCount 1 ; sh:severity sh:Debug ]
";

const OF_R: &str = "
    sh:or ( [ sh:path :up ; sh:someValue :R ] [ sh:path :end ; sh:minCount 1 ] )
    sh:property [ sh:path :up ; sh:node :R ]
";

fn rules(most: usize) -> impl Strategy<Value = String> {
    let named = |(rule, name): (&str, &str)| rule.replace('?', name);
    let rule = (
        select(lines(RULES).collect::<Vec<_>>()),
        select(vec![":S", ":T"]),
    )
        .prop_map(named);
    vec(rule, 1..=most).prop_map(|rules| rules.join(" ; "))
}

fn case() -> impl Strategy<Value = Case> {
    let of_r = select(lines(OF_R).collect::<Vec<_>>());
    let shapes = (rules(3), rules(2), rules(1), of_r).prop_map(|(s, t, p, r)| {
        format!(
            ":S sh:targetSubjectsOf :next ; {s} .
            :T sh:targetObjectsOf :next ; {t} .
            :P sh:path :next ; {p} ; sh:minCount 1 ; sh:severity sh:Debug .
            :R {r} ."
        )
    });
    let steps = |name, most| {
        let step = move |(from, to)| format!(":n{from} :{name} :n{to} .\n");
        vec((0..7, 0..7).prop_map(step), 0..most)
    };
    let end = (0..7).prop_map(|at| format!(":n{at} :end 1 .\n"));
    let data = (steps("next", 14), steps("up", 5), vec(end, 0..3));
    let data = data.prop_map(|(next, up, ends)| [next, up, ends].concat().concat());
    (data, shapes).prop_map(|(data, shapes)| Case {
        data,
        shapes,
        selector: GraphSelector::Default,
        edition: Edition::V1_2,
        disallows: None,
        as_rdf: false,
    })
}

#[test]
fn shapes_in_circles_have_the_same_report() {
    static CASES: AtomicUsize = AtomicUsize::new(0);
    static CIRCULAR: AtomicUsize = AtomicUsize::new(0);
    proptest!(config(600), |(case in case())| {
        CASES.fetch_add(1, Relaxed);
        if compare(&case).is_some() {
            settled(&case);
            CIRCULAR.fetch_add(circular(&case).into(), Relaxed);
        }
    });
    let [cases, circular] = [&CASES, &CIRCULAR].map(|it| it.load(Relaxed));
    println!("{cases} cases, {circular} with a shape that refers to itself");
    assert!(circular > cases / 2);
}

fn over(data: &str, shapes: &str) -> ValidationReport {
    let case = Case {
        data: data.into(),
        shapes: shapes.into(),
        selector: GraphSelector::Default,
        edition: Edition::V1_2,
        disallows: None,
        as_rdf: false,
    };
    compare(&case).unwrap()
}

/// `:n2` and `:n3` are checked again when `:n1` turns out right, and only then what they say about `:m` matters. That
/// has to be settled first, and not to be read half done.
#[test]
fn a_negation_waits_for_the_other_circle() {
    let report = over(
        ":n1 :next :n2, :n3, :n4 . :n4 :end 1 .
            :n2 :next :n1 ; :p :m . :n3 :next :n1 ; :p :m .
            :m :up :m2 . :m2 :up :m3 . :m3 :up :m4 .",
        ":S sh:targetNode :n1 ;
                sh:or ( [ sh:path :next ; sh:someValue :S ] [ sh:path :end ; sh:minCount 1 ] ) ;
                sh:property [ sh:path :p ; sh:not :T ] .
            :R sh:targetSubjectsOf :next ; sh:node :S .
            :T sh:property [ sh:path :up ; sh:node :T ] .",
    );
    let wrong = report.findings.iter().map(|it| it.focus_node.to_string());
    let wrong: Vec<_> = wrong.collect();
    assert_eq!(wrong, ["<https://e.example/n2>", "<https://e.example/n3>"]);
}

/// `:P` leads back to itself, and `:b` breaks a rule of it that does not keep a node from conforming.
#[test]
fn a_circular_shape_that_only_notes_something_is_reported() {
    let report = over(
        ":z :p 1 ; :next :a . :a :p 1 ; :next :b . :b :p 1 .",
        ":S sh:targetSubjectsOf :p ; sh:property :P .
            :T sh:targetSubjectsOf :p ; sh:property :P .
            :P sh:path :next ; sh:minCount 1 ; sh:severity sh:Debug ; sh:property :Q .
            :Q sh:path :next ; sh:node :P .",
    );
    assert!(report.conforms);
    let nodes = report.findings.iter().map(|it| it.focus_node.to_string());
    assert_eq!(nodes.collect::<Vec<_>>(), ["<https://e.example/b>"; 2]);
}

const TO_AN_END: &str =
    "sh:or ( [ sh:path :next ; sh:someValue :S ] [ sh:path :end ; sh:minCount 1 ] )";

/// `:y` conforms because `:x` does, though `:x` has a finding, and `:z` because `:y` does.
#[test]
fn what_is_only_noted_keeps_nobody_in_a_circle_from_conforming() {
    let note = "sh:property [ sh:path :never ; sh:minCount 1 ; sh:severity sh:Debug ]";
    let report = over(
        ":x :next :y ; :end 1 . :y :next :x . :z :next :y .",
        &format!(":S sh:targetSubjectsOf :next ; {TO_AN_END} ; {note} ."),
    );
    assert!(report.conforms);
    assert_eq!(report.findings.len(), 3);
}

/// `:a` is checked while `:b` is still open, and again when `:b` has turned out right.
#[test]
fn a_node_that_leads_to_itself_is_settled_once() {
    let report = over(
        ":c :next :b . :b :next :a, :d . :a :next :a, :b . :d :end 1 .",
        &format!(":S sh:targetNode :c ; {TO_AN_END} ."),
    );
    assert!(report.findings.is_empty());
}

/// `:n3` reads what is known of `:n2`, and then `:n1` comes to `:n2` too, before that turns out right.
#[test]
fn whoever_has_read_a_verdict_hears_of_a_better_one() {
    let report = over(
        ":n1 :next :n2, :n3 ; :end 1 . :n2 :next :n1, :n3 . :n3 :next :n2 . :n4 :next :n3 .",
        &format!(":S sh:targetSubjectsOf :next ; {TO_AN_END} ."),
    );
    assert!(report.findings.is_empty());
}

/// What ends the check of all nodes in one thread.
fn end_of(
    shapes: &CompiledShapes,
    data: &Arc<IndexedDataset>,
    options: &ValidationOptions,
) -> Option<Ended> {
    let read = IndexedRead::asserted(data.clone(), View::Live);
    let run = shapes.run(read, GraphSelector::Default, options, true);
    run.with(|runner: &Runner<'_>| {
        let mut worker = Worker::new(runner.quick);
        for (at, shape) in runner.shapes.iter().enumerate() {
            if let Some(targets) = runner.quick.targets(shape) {
                worker.left(at, &targets.known);
            }
        }
    });
    run.watch.ended()
}

/// It can come just before a circle is settled, when the rows of the node are read already.
#[test]
fn a_stop_ends_it_at_any_time() {
    let shapes = ":S sh:targetSubjectsOf :name ;
        sh:property [ sh:path :next ; sh:node :S ], [ sh:path :name ; sh:minCount 1 ] .";
    let shapes = CompiledShapes::new(&graph(shapes)).unwrap();
    let pair = |at: usize| {
        let ends = ", 1".repeat(at % 3);
        format!(":a{at} :name 1 ; :next :b{at} . :b{at} :name 1 ; :next :a{at}{ends} .\n")
    };
    let data = data(&(0..500).map(pair).collect::<String>());
    for looks in 0.. {
        let calls = AtomicUsize::new(0);
        let over = move || calls.fetch_add(1, Relaxed) >= looks;
        let options = ValidationOptions {
            cancellation: Some(CancellationToken::with_check(over)),
            ..ValidationOptions::default()
        };
        if end_of(&shapes, &data, &options).is_none() {
            assert!(looks > 50, "{looks}");
            break;
        }
    }
}

/// There is a place for each term and shape.
#[test]
fn the_known_verdicts_take_memory() {
    let shape =
        |at| format!(":S{at} sh:targetNode :n ; sh:property [ sh:path :next ; sh:node :S{at} ] .");
    let shapes: String = (0..100).map(shape).collect();
    let shapes = CompiledShapes::new(&graph(&shapes)).unwrap();
    let numbers: Vec<_> = (0..10_000).map(|it: u32| it.to_string()).collect();
    let data = data(&format!(":n :next :m . :o :p {} .", numbers.join(", ")));
    let ended = |memory| {
        let limits = QueryLimits {
            memory: Some(memory),
            ..QueryLimits::default()
        };
        let options = ValidationOptions {
            limits,
            ..ValidationOptions::default()
        };
        end_of(&shapes, &data, &options)
    };
    assert_eq!(ended(1 << 19), Some(Ended::Limited(Limit::Memory(1 << 19))));
    assert_eq!(ended(1 << 22), None);
}
