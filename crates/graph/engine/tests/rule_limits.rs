//! A run of rules stops when it derives more than it may, and when it is told to.
#![cfg(feature = "query")]

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use mere::dataset::{DerivedError, IndexedDataset, View};
use mere::query::CancellationToken;
use mere::rules::{
    Closure, EvalOptions, RuleEvalError, RuleGraphScope, admit, materialize_with_options,
};
use muniment::journal::Seq;

/// A chain of `count` links.
fn chain(count: usize) -> IndexedDataset {
    let links =
        (0..count).map(|link| format!("<urn:n:{link}> <urn:t:to> <urn:n:{}> .\n", link + 1));
    let links = mere::parse_turtle(&String::from_iter(links), None).unwrap();
    IndexedDataset::from_quads_at(links.quads(View::Live).map(|quad| (quad, true)), Seq(1))
}

/// Many ways of two links from the first thing to the last ones. Whichever is taken next, it can lead somewhere new
/// after it has led somewhere known.
fn branches() -> IndexedDataset {
    let mut links = String::from("@prefix : <urn:t:> .");
    for one in 0..4 {
        links += &format!(":a :to :b{one} . :b{one} ");
        let to = (0..=one).map(|other| format!(":c{other}"));
        let to = to.chain((0..4 - one).map(|other| format!(":d{other}")));
        links += &format!(":to {} .", to.collect::<Vec<_>>().join(" , "));
    }
    mere::parse_turtle(&links, None).unwrap()
}

/// Rules that are evaluated in different ways, each with how much it derives from a chain of 30.
const RULES: [(&str, usize); 7] = [
    ("RULE { ?x :to ?z } WHERE { ?x :to ?y . ?y :to ?z }", 435),
    (
        "RULE { ?x :says <<( ?x :to ?z )>> } WHERE { ?x :to ?y . ?y :to ?z }",
        29,
    ),
    ("RULE { ?x :says <<( :a :b :c )>> } WHERE { ?x :to ?y }", 30),
    ("RULE { ?x :to ?y . ?y :from ?x } WHERE { ?x :to ?y }", 60),
    (
        "RULE { ?x :lone true } WHERE { ?x :to ?y NOT { ?z :to ?x } }",
        1,
    ),
    (
        "RULE { ?y :ends [] } WHERE { ?x :to ?y NOT { ?y :to ?z } }",
        1,
    ),
    (
        "RULE { ?y :far ?x } WHERE { ?x :to ?y } RULE { ?x :far ?z } WHERE { ?x :far ?y . ?y :far ?z }",
        465,
    ),
];

fn run(
    data: &IndexedDataset,
    rules: &str,
    options: &EvalOptions,
) -> Result<BTreeSet<String>, RuleEvalError> {
    let rules = admit(&format!("PREFIX : <urn:t:> {rules}"), None).unwrap();
    let closure = Closure::run(data, &rules, &RuleGraphScope::default(), options, None)?;
    Ok(closure.quads().map(|quad| quad.to_string()).collect())
}

/// Tries limits up to what a run needs, and tells how much it derives without one.
fn try_limits(data: &IndexedDataset, rules: &str, step: usize) -> usize {
    let all = run(data, rules, &EvalOptions::default()).unwrap();
    let held = data.quads(View::Live).map(|quad| quad.to_string());
    let needed = BTreeSet::from_iter(held.chain(all.iter().cloned())).len();
    for max in (0..needed).step_by(step).chain([needed - 1, needed]) {
        let options = EvalOptions {
            max_statements: Some(max),
            ..EvalOptions::default()
        };
        match run(data, rules, &options) {
            Ok(found) if max == needed => assert_eq!(found, all, "{rules}"),
            Err(RuleEvalError::StatementLimit { max: told }) if max < needed => {
                assert_eq!(told, max)
            },
            answer => panic!("{rules} with {max} of {needed}: {answer:?}"),
        }
    }
    all.len()
}

#[test]
fn a_run_ends_at_its_limit() {
    for (rules, derived) in RULES {
        assert_eq!(try_limits(&chain(30), rules, 15), derived, "{rules}");
        try_limits(&branches(), rules, 1);
    }
}

/// Here one pass over 9,900 links would lead to 98 million statements, and there is room for 100.
#[test]
fn one_pass_does_not_go_far_over_the_limit() {
    let data = chain(9_900);
    let count = Arc::new(AtomicUsize::new(0));
    let asked = Arc::clone(&count);
    let options = EvalOptions {
        max_statements: Some(10_000),
        cancellation: Some(CancellationToken::with_check(move || {
            asked.fetch_add(1, Ordering::Relaxed);
            false
        })),
        ..EvalOptions::default()
    };
    let answer = run(
        &data,
        "RULE { ?x :with ?y } WHERE { ?x :to ?a . ?y :to ?b }",
        &options,
    );
    assert!(
        matches!(answer, Err(RuleEvalError::StatementLimit { max: 10_000 })),
        "{answer:?}"
    );
    assert!(count.load(Ordering::Relaxed) < 100, "{count:?}");
}

/// Here 90,000 pairs are looked at and none is right.
#[test]
fn a_search_that_finds_nothing_asks_often_whether_to_stop() {
    let count = Arc::new(AtomicUsize::new(0));
    let asked = Arc::clone(&count);
    let options = EvalOptions {
        cancellation: Some(CancellationToken::with_check(move || {
            asked.fetch_add(1, Ordering::Relaxed);
            false
        })),
        ..EvalOptions::default()
    };
    let rule = r#"RULE { ?x :with ?y } WHERE { ?x :to ?a . ?y :to ?b FILTER(STR(?a) = CONCAT(STR(?b), "x")) }"#;
    assert_eq!(run(&chain(300), rule, &options).unwrap(), BTreeSet::new());
    assert!(count.load(Ordering::Relaxed) > 90_000 / 32, "{count:?}");
}

/// Stopped at each question, it always says so and asks nothing more.
#[test]
fn a_run_stops_when_it_is_told_to() {
    let data = chain(12);
    for (rules, _) in RULES {
        let stop_at = |stop: usize| {
            let count = Arc::new(AtomicUsize::new(0));
            let asked = Arc::clone(&count);
            let token = CancellationToken::with_check(move || {
                asked.fetch_add(1, Ordering::Relaxed) >= stop
            });
            let options = EvalOptions {
                cancellation: Some(token),
                ..EvalOptions::default()
            };
            (run(&data, rules, &options), count.load(Ordering::Relaxed))
        };
        let (all, questions) = stop_at(usize::MAX);
        assert_eq!(
            all.unwrap(),
            run(&data, rules, &EvalOptions::default()).unwrap()
        );
        assert!(questions > 0, "{rules}");
        for stop in 0..questions {
            let (answer, asked) = stop_at(stop);
            assert!(
                matches!(answer, Err(RuleEvalError::Cancelled)),
                "{rules}: {answer:?}"
            );
            assert_eq!(asked, stop + 1, "{rules}");
        }
    }
}

#[test]
fn a_run_that_ends_early_leaves_no_facts() {
    let rules = admit(&format!("PREFIX : <urn:t:> {}", RULES[0].0), None).unwrap();
    let key = RuleGraphScope::default().key(&rules, Seq(1));
    let mut data = chain(30);
    let small = EvalOptions {
        max_statements: Some(100),
        ..EvalOptions::default()
    };
    let answer = materialize_with_options(&mut data, key, &rules, &small);
    assert!(matches!(
        answer,
        Err(RuleEvalError::StatementLimit { max: 100 })
    ));
    assert_eq!(
        data.derived_view(&key).err(),
        Some(DerivedError::Unavailable)
    );
    materialize_with_options(&mut data, key, &rules, &EvalOptions::default()).unwrap();
    let all = data.derived_view(&key).unwrap().quads().count();
    assert_eq!(all, 30 + RULES[0].1);
}
