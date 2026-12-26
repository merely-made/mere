use std::collections::HashSet;
use std::fmt::Display;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use mere::dataset::{IndexedRead, View};
use mere::query::{CancellationToken, QueryLimits};

use super::*;
use crate::{CompiledShapes, ValidationOptions, ValidationReport};

/// More than there are in one part.
const NODES: usize = 1500;

/// Every third node has nothing but its type.
static DATA: LazyLock<IndexedRead> = LazyLock::new(|| {
    let node = |at| {
        let name = format!(" ; :name \"node {at}\" ; :knows :n{}", at / 2);
        let more = if at % 3 == 0 { "" } else { name.as_str() };
        format!(":n{at} a :Node{more} .\n")
    };
    read(&(0..NODES).map(node).collect::<String>())
});

fn read(turtle: &str) -> IndexedRead {
    let data = mere::parse_turtle(&format!("PREFIX : <https://e.example/>\n{turtle}"), None);
    IndexedRead::asserted(data.unwrap(), View::Live)
}

fn shapes(constraints: &str) -> CompiledShapes {
    let text = format!(
        "PREFIX : <https://e.example/>
        PREFIX sh: <http://www.w3.org/ns/shacl#>
        PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>
        PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
        :S sh:targetClass :Node ; {constraints} ."
    );
    let graph = mere::parse_turtle(&text, None).unwrap();
    let triples = graph.quads(View::Live).map(oxrdf::Triple::from);
    CompiledShapes::new(&triples.collect()).unwrap()
}

const NAMED: &str = "sh:property [ sh:path :name ; sh:minCount 1 ]";
/// Reads all rows of a node at once.
const CIRCULAR: &str =
    "sh:property [ sh:path :knows ; sh:node :S ], [ sh:path :name ; sh:minCount 1 ]";
const QUERIED: &str = "sh:sparql [ sh:select \"\"\"SELECT $this ?value {
    $this a ?value FILTER NOT EXISTS { $this <https://e.example/name> ?name }
}\"\"\" ]";
/// With a query for each node that sorts all of the data.
const SORTED: &str = "sh:sparql [ sh:select \"\"\"SELECT $this ?value {
    { SELECT ?value { ?s ?p ?value } ORDER BY DESC(STR(?value)) }
} LIMIT 1\"\"\" ]";

fn check(shapes: &CompiledShapes, options: &ValidationOptions, quick: bool) -> ValidationReport {
    let report = shapes.validate_by(DATA.clone(), GraphSelector::Default, options, quick);
    report.unwrap()
}

fn with(limits: QueryLimits) -> ValidationOptions {
    ValidationOptions {
        limits,
        ..ValidationOptions::default()
    }
}

/// So much memory is not enough, but 64 times as much is.
fn needs_more_than(memory: usize, shapes: &CompiledShapes, read: &IndexedRead, quick: bool) {
    for (memory, ended) in [
        (memory, Ended::Limited(Limit::Memory(memory))),
        (64 * memory, Ended::Complete),
    ] {
        let options = with(QueryLimits {
            memory: Some(memory),
            ..QueryLimits::default()
        });
        let report = shapes.validate_by(read.clone(), GraphSelector::Default, &options, quick);
        assert_eq!(report.unwrap().ended, ended);
    }
}

/// Cancelled when it has asked so many times.
fn stopped_after(looks: usize) -> ValidationOptions {
    let calls = AtomicUsize::new(0);
    let over = move || calls.fetch_add(1, Relaxed) >= looks;
    ValidationOptions {
        cancellation: Some(CancellationToken::with_check(over)),
        ..ValidationOptions::default()
    }
}

#[test]
fn a_limit_on_findings_keeps_that_many() {
    let shapes = shapes(NAMED);
    let limited = |rows| ValidationOptions {
        limits: QueryLimits {
            rows: Some(rows),
            ..QueryLimits::default()
        },
        as_rdf: true,
        ..ValidationOptions::default()
    };
    let all = check(&shapes, &limited(NODES / 3), true);
    assert_eq!(
        (all.findings.len(), all.ended),
        (NODES / 3, Ended::Complete)
    );
    assert!(all.dataset.is_some() && !all.conforms);

    for quick in [true, false] {
        for rows in [0, 1, 300, NODES / 3 - 1] {
            let some = check(&shapes, &limited(rows), quick);
            assert_eq!(some.findings.len(), rows);
            assert_eq!(some.ended, Ended::Limited(Limit::Rows(rows)));
            assert!(some.dataset.is_none() && !some.conforms);
            assert!(
                some.findings
                    .iter()
                    .all(|finding| all.findings.contains(finding))
            );
        }
    }
}

#[test]
fn a_limit_on_findings_keeps_the_first_ones() {
    let shapes = shapes(NAMED);
    let findings = |rows| {
        let limits = QueryLimits {
            rows,
            ..QueryLimits::default()
        };
        check(&shapes, &with(limits), true).findings
    };
    // Every third node is wrong, and rudof gets so many at once.
    let in_first_piece = |it: &Finding| {
        let node = it.focus_node.to_string();
        let number = node.trim_matches(|it: char| !it.is_ascii_digit());
        number.parse::<usize>().unwrap() < 3 * PIECE
    };
    let first: Vec<_> = findings(None).into_iter().filter(in_first_piece).collect();
    for rows in [1, 7, 90] {
        assert_eq!(findings(Some(rows)), first[..rows]);
    }
}

#[test]
fn an_error_after_the_limit_does_not_matter() {
    let shapes = shapes(&format!("{NAMED} . :T sh:targetNode [ :unknown 1 ]"));
    let validate = |rows| {
        let options = with(QueryLimits {
            rows,
            ..QueryLimits::default()
        });
        shapes.validate(DATA.clone(), GraphSelector::Default, &options)
    };
    assert!(validate(None).is_err());
    // It is reached in the second part of `:S`, which is checked together with `:T`.
    let ended = validate(Some(NODES / 4)).unwrap().ended;
    assert_eq!(ended, Ended::Limited(Limit::Rows(NODES / 4)));
}

#[test]
fn what_is_found_before_the_end_is_right() {
    for (constraints, quick) in [
        (NAMED, true),
        (NAMED, false),
        (QUERIED, true),
        (CIRCULAR, true),
    ] {
        let shapes = shapes(constraints);
        let all = check(&shapes, &ValidationOptions::default(), quick);
        assert_eq!(all.ended, Ended::Complete);
        let all: HashSet<_> = all
            .findings
            .into_iter()
            .map(|it| format!("{it:?}"))
            .collect();
        assert!(all.len() == NODES / 3 || constraints == CIRCULAR);

        let mut cancelled = 0;
        for looks in (0..).map(|step: usize| step.pow(4)) {
            let some = check(&shapes, &stopped_after(looks), quick);
            assert!(
                some.findings
                    .iter()
                    .all(|it| all.contains(&format!("{it:?}")))
            );
            if some.ended == Ended::Complete {
                assert_eq!(some.findings.len(), all.len());
                break;
            }
            assert_eq!(some.ended, Ended::Cancelled);
            assert!(!some.conforms);
            cancelled += 1;
        }
        assert!(cancelled > 3, "{cancelled}");
    }
}

#[test]
fn a_report_as_rdf_can_be_stopped() {
    let shapes = shapes(NAMED);
    let report = |looks, as_rdf| {
        let options = ValidationOptions {
            as_rdf,
            ..stopped_after(looks)
        };
        check(&shapes, &options, true)
    };
    // The looks up to the end of the check, and those that writing the report takes.
    let ended = |looks: &usize, as_rdf| report(*looks, as_rdf).ended == Ended::Complete;
    let checked = (0..).find(|looks| ended(looks, false)).unwrap();
    let written = (checked..).find(|looks| ended(looks, true)).unwrap();
    assert!(written >= checked + NODES / 3 / 65, "{checked}, {written}");

    for looks in checked..written {
        let report = report(looks, true);
        assert_eq!(report.ended, Ended::Cancelled);
        assert!(report.dataset.is_none() && !report.conforms);
        assert_eq!(report.findings.len(), NODES / 3);
    }
    assert!(report(written, true).dataset.is_some());
}

#[test]
fn a_long_way_from_one_node_can_be_stopped() {
    let next = |at| format!(":n{at} :next :n{} .\n", at + 1);
    let line: String = (0..20_000).map(next).collect();
    let read = read(&format!(":n0 a :Node .\n{line}"));
    let shapes = shapes("sh:property [ sh:path [ sh:zeroOrMorePath :next ] ; sh:nodeKind sh:IRI ]");
    let ended = |looks| {
        let report = shapes.validate(read.clone(), GraphSelector::Default, &stopped_after(looks));
        report.unwrap().ended
    };
    assert_eq!(ended(usize::MAX), Ended::Complete);
    assert_eq!(ended(100), Ended::Cancelled);
}

/// A caller who stops a check would wait for each pass over the values of a node that does not ask.
#[test]
fn each_pass_over_very_many_values_can_be_stopped() {
    const VALUES: usize = 5000;
    fn all<T: Display>(value: impl Fn(usize) -> T, between: &str) -> String {
        let values = (0..VALUES).map(|at| value(at).to_string());
        values.collect::<Vec<_>>().join(between)
    }
    let read = read(&format!(
        ":n a :Node ; :number {} ; :more {VALUES} ; :to {} ; :text {} ; :list ({}) .\n{}",
        all(|at| at, ", "),
        all(|at| format!(":v{at}"), ", "),
        all(|at| format!("\"text\"@en-a{at:04}"), ", "),
        all(|at| at, " "),
        all(|at| format!(":v{at} a :Value .\n"), ""),
    ));
    let looks = |constraint: &str| {
        let looks = Arc::new(AtomicUsize::new(0));
        let calls = looks.clone();
        let is_over = move || {
            calls.fetch_add(1, Relaxed);
            false
        };
        let options = ValidationOptions {
            cancellation: Some(CancellationToken::with_check(is_over)),
            ..ValidationOptions::default()
        };
        let shapes = shapes(&format!("sh:property [ {constraint} ]"));
        let report = shapes.validate(read.clone(), GraphSelector::Default, &options);
        assert!(report.unwrap().conforms, "{constraint}");
        looks.load(Relaxed)
    };
    let numbers = format!("sh:in ({})", all(|at| at, " "));
    for (path, constraints) in [
        (
            ":number",
            [
                "sh:datatype xsd:integer",
                "sh:nodeKind sh:Literal",
                "sh:minInclusive 0",
                "sh:minLength 1",
                "sh:pattern \"^[0-9]+$\"",
                "sh:singleLine true",
                "sh:lessThan :more",
                "sh:disjoint :to",
                "sh:subsetOf :number",
                &numbers,
            ]
            .as_slice(),
        ),
        (
            ":to",
            &[
                "sh:class :Value",
                "sh:node [ sh:nodeKind sh:IRI ]",
                "sh:not [ sh:nodeKind sh:Literal ]",
                "sh:or ( [ sh:nodeKind sh:IRI ] )",
                "sh:xone ( [ sh:nodeKind sh:IRI ] )",
                "sh:someValue [ sh:hasValue :v4999 ]",
                "sh:qualifiedValueShape [ sh:nodeKind sh:IRI ] ; sh:qualifiedMinCount 1",
                "sh:property [ sh:path :to ; sh:maxCount 0 ]",
            ],
        ),
        (":text", &["sh:uniqueLang true", "sh:languageIn ( \"en\" )"]),
        (
            "( :list [ sh:zeroOrMorePath rdf:rest ] rdf:first )",
            &["sh:nodeKind sh:Literal"],
        ),
    ] {
        let read_all = looks(&format!("sh:path {path} ; sh:minCount 1"));
        assert!(read_all >= VALUES / 65, "{path}: {read_all}");
        for constraint in constraints {
            let looks = looks(&format!("sh:path {path} ; {constraint}"));
            assert!(looks >= read_all + VALUES / 65, "{constraint}: {looks}");
        }
    }
    let list = |constraint| looks(&format!("sh:path :list ; {constraint}"));
    let read_all = list("sh:minListLength 1");
    for constraint in [
        "sh:uniqueMembers true",
        "sh:memberShape [ sh:nodeKind sh:Literal ]",
    ] {
        assert!(
            list(constraint) >= read_all + VALUES / 65,
            "{constraint}, {read_all}"
        );
    }
}

#[test]
fn time_and_memory_end_it() {
    let time = Some(Duration::ZERO);
    let time = with(QueryLimits {
        time,
        ..QueryLimits::default()
    });
    let memory = Some(1000);
    let memory = with(QueryLimits {
        memory,
        ..QueryLimits::default()
    });
    for (constraints, quick) in [(NAMED, true), (NAMED, false), (QUERIED, true)] {
        let report = check(&shapes(constraints), &time, quick);
        assert_eq!(report.ended, Ended::Limited(Limit::Time(Duration::ZERO)));
        assert!(report.findings.is_empty() && !report.conforms);
    }
    for (constraints, quick) in [(NAMED, false), (SORTED, true)] {
        let report = check(&shapes(constraints), &memory, quick);
        assert_eq!(report.ended, Ended::Limited(Limit::Memory(1000)));
        assert!(!report.conforms);
    }
}

#[test]
fn what_rudof_reads_counts() {
    let shapes = shapes("sh:property [ sh:path :knows ; sh:nodeKind sh:IRI ]");
    needs_more_than(1 << 17, &shapes, &DATA, false);
}

/// It reads 300 numbers, and keeps a long text for each of them.
#[test]
fn what_a_query_keeps_counts() {
    let numbers: Vec<_> = (0..300).map(|it: u32| it.to_string()).collect();
    let read = read(&format!(":n a :Node . :o :p {} .", numbers.join(", ")));
    let query = format!(
        "SELECT $this (COUNT(DISTINCT CONCAT(STR(?number), '{}')) AS ?value) {{
            ?node <https://e.example/p> ?number
        }} GROUP BY $this HAVING (COUNT(*) > 300)",
        "x".repeat(10_000)
    );
    let shapes = shapes(&format!("sh:sparql [ sh:select \"\"\"{query}\"\"\" ]"));
    needs_more_than(1 << 20, &shapes, &read, true);
}

#[test]
fn what_waits_on_a_long_way_through_the_data_counts() {
    let node = |at| format!(":n{at} a :Node ; :knows :n{} .\n", at + 1);
    let read = read(&(0..20_000).map(node).collect::<String>());
    let shapes = shapes("sh:property [ sh:path :knows ; sh:node :S ]");
    needs_more_than(1 << 20, &shapes, &read, true);
}

#[test]
fn a_result_for_each_way_through_a_circle_is_too_much() {
    let nodes = |more: &str| {
        (0..18)
            .map(|at| format!(":n{at}{more}"))
            .collect::<Vec<_>>()
    };
    let known = format!(" a :Node ; :knows {} .\n", nodes("").join(", "));
    let read = read(&nodes(&known).concat());
    let shapes = shapes("sh:property :P . :P sh:path :knows ; sh:property :P");
    let memory = 1 << 20;
    let options = with(QueryLimits {
        memory: Some(memory),
        ..QueryLimits::default()
    });
    let report = shapes.validate(read, GraphSelector::Default, &options);
    assert_eq!(report.unwrap().ended, Ended::Limited(Limit::Memory(memory)));
}
