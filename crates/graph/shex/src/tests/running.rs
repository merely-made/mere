//! Limits, stops, and data and schemas of some size.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use mere::dataset::IndexedRead;
use mere::query::{CancellationToken, Ended, Limit, QueryLimits};

use super::{BASE, read, schema};
use crate::{GraphSelector, ValidationOptions, ValidationReport};

/// More than there are in one part.
const NODES: usize = 1500;

/// Every third node has no name.
static DATA: LazyLock<IndexedRead> = LazyLock::new(|| {
    let node = |at| {
        let name = format!(" ; <name> \"node {at}\"");
        let name = if at % 3 == 0 { "" } else { name.as_str() };
        format!(
            "<n{at}> a <Node> ; <knows> <n{}>{name} .\n",
            (at + 3) % NODES
        )
    };
    turtle(&(0..NODES).map(node).collect::<String>())
});

fn turtle(text: &str) -> IndexedRead {
    read(mere::parse_turtle(text, Some(BASE)).unwrap())
}

const NAMED: &str = "<S> { <name> LITERAL }";
/// Those that lead to one without a name are in a circle of their own.
const CIRCULAR: &str = "<S> { <name> LITERAL ; <knows> @<S> }";
const EXTENDING: &str = "<T> { <name> LITERAL } <S> EXTENDS @<T> { <knows> . }";
/// rudof divides the names.
const DIVIDED: &str = "<T> { <name> LITERAL } <S> EXTENDS @<T> { <knows> . ; <name> IRI * }";
const ALL: [&str; 4] = [NAMED, CIRCULAR, EXTENDING, DIVIDED];

fn check(text: &str, data: &IndexedRead, options: &ValidationOptions) -> ValidationReport {
    let schema = schema(text).unwrap();
    let base = super::address();
    let map = schema
        .shape_map("{FOCUS a <Node>}@<S>", &[], Some(&base))
        .unwrap();
    schema
        .validate(data.clone(), GraphSelector::Default, &map, options)
        .unwrap()
}

fn with(limits: QueryLimits) -> ValidationOptions {
    ValidationOptions {
        limits,
        ..ValidationOptions::default()
    }
}

/// So much memory is not enough, but 64 times as much is.
fn needs_more_than(memory: usize, text: &str, data: &IndexedRead) {
    for (memory, ended) in [
        (memory, Ended::Limited(Limit::Memory(memory))),
        (64 * memory, Ended::Complete),
    ] {
        let options = with(QueryLimits {
            memory: Some(memory),
            ..QueryLimits::default()
        });
        assert_eq!(check(text, data, &options).ended, ended);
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

fn nodes(report: &ValidationReport) -> BTreeSet<String> {
    let nodes = report.findings.iter().map(|it| it.node.to_string());
    nodes.collect()
}

#[test]
fn a_limit_on_findings_keeps_the_first_ones() {
    for text in ALL {
        for rows in [0, 1, 300, NODES / 3 - 1, NODES / 3] {
            let options = with(QueryLimits {
                rows: Some(rows),
                ..QueryLimits::default()
            });
            let report = check(text, &DATA, &options);
            let first: BTreeSet<_> = (0..rows).map(|it| format!("<{BASE}n{}>", 3 * it)).collect();
            assert_eq!(nodes(&report), first);
            assert!(!report.conforms);
            if rows <= 300 {
                // It ends with the first one that is too many.
                assert!(report.checked <= 3 * rows + 1);
            }
            let ended = match rows == NODES / 3 {
                true => Ended::Complete,
                false => Ended::Limited(Limit::Rows(rows)),
            };
            assert_eq!(report.ended, ended);
        }
    }
}

#[test]
fn what_is_found_before_the_end_is_right() {
    for text in ALL {
        let all = check(text, &DATA, &ValidationOptions::default());
        assert_eq!((all.findings.len(), all.checked), (NODES / 3, NODES));
        assert!(
            all.findings
                .is_sorted_by_key(|it| it.node.to_string().replace('>', ""))
        );
        let mut cancelled = 0;
        for looks in (0..).map(|step| (1 << step) - 1) {
            let some = check(text, &DATA, &stopped_after(looks));
            assert!(some.findings.iter().all(|it| all.findings.contains(it)));
            if some.ended == Ended::Complete {
                assert_eq!(some.findings, all.findings);
                break;
            }
            assert_eq!(some.ended, Ended::Cancelled);
            assert!(!some.conforms && some.checked < NODES);
            cancelled += 1;
        }
        assert!(cancelled > 3, "{cancelled}");
    }
}

#[test]
fn time_ends_it() {
    let options = with(QueryLimits {
        time: Some(Duration::ZERO),
        ..QueryLimits::default()
    });
    for text in ALL {
        let report = check(text, &DATA, &options);
        assert_eq!(report.ended, Ended::Limited(Limit::Time(Duration::ZERO)));
        assert!(report.findings.is_empty() && !report.conforms);
    }
}

#[test]
fn what_waits_on_a_long_way_through_the_data_counts() {
    let node = |at| format!("<n{at}> a <Node> ; <knows> <n{}> .\n", at + 1);
    let data = turtle(&(0..20_000).map(node).collect::<String>());
    needs_more_than(1 << 20, "<S> { <knows> @<S>? }", &data);
}

#[test]
fn the_nodes_themselves_count() {
    needs_more_than(1 << 12, "<S> .", &DATA);
}

#[test]
fn what_rudof_reads_counts() {
    needs_more_than(1 << 17, DIVIDED, &DATA);
}

/// Three constraints for the same 900 values, any number of times.
#[test]
fn one_node_can_be_stopped() {
    let values: Vec<_> = (0..900).map(|it: usize| it.to_string()).collect();
    let data = turtle(&format!("<n> a <Node> ; <p> {} .", values.join(" , ")));
    let text = "<S> { ( <p> . {2} ; <p> . {3} ; <p> . {4} )* }";
    assert!(check(text, &data, &ValidationOptions::default()).conforms);
    let report = check(text, &data, &stopped_after(1000));
    assert_eq!((report.ended, report.checked), (Ended::Cancelled, 0));
}

/// How often a check asks whether to go on.
fn looks(text: &str, data: &IndexedRead, conforms: bool) -> usize {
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
    assert_eq!(check(text, data, &options).conforms, conforms, "{text}");
    looks.load(Relaxed)
}

/// A caller who stops a check would wait for each pass over the values of a node that does not ask.
#[test]
fn each_pass_over_very_many_values_can_be_stopped() {
    const VALUES: usize = 5000;
    let all = |value: &dyn Fn(usize) -> String| {
        let values: Vec<_> = (0..VALUES).map(value).collect();
        values.join(" , ")
    };
    let data = turtle(&format!(
        "<n> a <Node> ; <number> {} ; <to> {} .",
        all(&|at| at.to_string()),
        all(&|at| format!("<v{at}>"))
    ));
    let once = VALUES / 65;
    let read_all = looks("<S> { <number> . * }", &data, true);
    assert!(read_all >= once, "{read_all}");
    for (text, conforms, passes) in [
        ("<S> { <number> LITERAL * }", true, 1),
        ("<S> { <to> @<T> * } <T> IRI", true, 1),
        // Then all values are read again, and looked through for what is wrong.
        ("<S> { <number> . {0} }", false, 2),
        ("<S> EXTRA <to> { <to> LITERAL }", false, 3),
    ] {
        let looks = looks(text, &data, conforms);
        assert!(looks >= read_all + passes * once, "{text}: {looks}");
    }
}

/// Such a shape gets all statements of a node at once.
#[test]
fn very_many_small_nodes_can_be_stopped() {
    let looks = looks("<S> { <name> . ? } OR { <knows> . }", &DATA, true);
    // Once for the nodes themselves, and once for their check.
    assert!(looks >= 2 * (NODES / 65), "{looks}");
}

#[test]
fn neither_data_nor_schemas_have_to_be_shallow() {
    const LONG: usize = 10_000;
    // Each of these four asks for a shape of its own at every node after it.
    let node = |at| {
        let kind = if at % (LONG / 4) == 0 {
            "a <Node> ; "
        } else {
            ""
        };
        format!("<n{at}> {kind}<p> <n{}> .\n", at + 1)
    };
    let data = turtle(&(0..LONG).map(node).collect::<String>());
    let shapes = |one: &dyn Fn(usize) -> String| (0..LONG).map(one).collect::<String>();
    let options = ValidationOptions::default();

    let last = |end: &str| {
        let chain = shapes(&|at| format!("<S{at}> {{ <p> @<S{}> }}\n", at + 1));
        format!("<S> @<S0>\n{chain}<S{LONG}> {{ <p> . {end} }}")
    };
    // Only the first node has as many after it as there are shapes, and the last one has nothing.
    assert_eq!(nodes(&check(&last("{0}"), &data, &options)).len(), 3);
    assert_eq!(nodes(&check(&last("{1}"), &data, &options)).len(), 4);

    let same = shapes(&|at| format!("<S{at}> @<S{}>\n", at + 1));
    let same = |last: &str| format!("<S> @<S0>\n{same}<S{LONG}> {last}");
    assert!(check(&same("IRI"), &data, &options).conforms);
    assert_eq!(nodes(&check(&same("LITERAL"), &data, &options)).len(), 4);
}

/// The nodes of a large circle wait on each other in all threads.
#[test]
fn threads_agree_on_circles() {
    const LARGE: usize = 20_000;
    // Always the same numbers, without a pattern in them.
    let mut last = 1_u64;
    let mut random = || {
        last = last.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        usize::try_from(last >> 40).unwrap()
    };
    let known: Vec<Vec<_>> = (0..LARGE)
        .map(|_| (0..random() % 4).map(|_| random() % LARGE).collect())
        .collect();
    let named: Vec<_> = (0..LARGE).map(|_| random() % 400 > 0).collect();
    let mut text = String::new();
    for at in 0..LARGE {
        text += &format!("<n{at}> a <Node>");
        known[at]
            .iter()
            .for_each(|it| text += &format!(" ; <knows> <n{it}>"));
        text += if named[at] { " ; <name> 1 .\n" } else { " .\n" };
    }
    let data = turtle(&text);

    let mut conforms = named;
    loop {
        let wrong = |at: &usize| conforms[*at] && known[*at].iter().any(|it| !conforms[*it]);
        let wrong: Vec<_> = (0..LARGE).filter(wrong).collect();
        if wrong.is_empty() {
            break;
        }
        wrong.into_iter().for_each(|at| conforms[at] = false);
    }
    let expected = (0..LARGE).filter(|at| !conforms[*at]);
    let expected: BTreeSet<_> = expected.map(|at| format!("<{BASE}n{at}>")).collect();
    assert!(
        (1000..LARGE - 1000).contains(&expected.len()),
        "{}",
        expected.len()
    );
    for text in [
        "<S> { <name> . ; <knows> @<S>* }",
        "<S> { <name> . ; <knows> @<T>* } <T> { <name> . ; <knows> @<S>* }",
        "<S> { <name> . ; <knows> NOT ( NOT @<S> OR LITERAL )* }",
        "<T> { <name> . } <S> EXTENDS @<T> { <knows> @<S>* }",
        "<T> { <name> . ; <knows> @<S>? } <S> EXTENDS @<T> { <knows> @<S>* }",
    ] {
        assert_eq!(
            nodes(&check(text, &data, &ValidationOptions::default())),
            expected,
            "{text}"
        );
    }
}
