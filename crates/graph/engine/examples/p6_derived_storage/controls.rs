// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use std::collections::HashSet;

use quadstore::{Dictionary, Quad, TermId, View};
use spareval::{QueryEvaluator, QueryResults};
use spargebra::SparqlParser;

use super::store::{LayerKey, LiveRead, Pattern, QueryRead, TwoIndexes, one_asserted, one_index};
use super::{RULE, Rule, iri};

pub fn exact<'a>(expected: &HashSet<Quad>, mut rows: impl Iterator<Item = &'a Quad>) -> bool {
    let mut unseen = expected.clone();
    rows.all(|quad| unseen.remove(quad)) && unseen.is_empty()
}

struct Example {
    rule: Rule,
    overlap: Quad,
    overlap_basis: Quad,
    same_spo_other_graph: Quad,
    redundant: Quad,
    redundant_basis: [Quad; 2],
    unrelated: Quad,
    unrelated_basis: Quad,
    history_only: Quad,
}

fn example() -> Example {
    let id = |raw| TermId::from_u32(raw).expect("positive fixture id");
    let rule = Rule {
        link: id(1),
        basis: [id(2), id(3)],
    };
    let overlap = Quad::in_default_graph(id(5), rule.link, id(6));
    let overlap_basis = Quad {
        predicate: rule.basis[0],
        ..overlap
    };
    let same_spo_other_graph = Quad {
        graph: id(12),
        ..overlap
    };
    let redundant = Quad {
        subject: id(9),
        object: id(4),
        graph: id(12),
        ..overlap
    };
    let redundant_basis = rule.basis.map(|predicate| Quad {
        predicate,
        ..redundant
    });
    let unrelated = Quad {
        subject: id(4),
        object: id(11),
        graph: id(13),
        ..overlap
    };
    let unrelated_basis = Quad {
        predicate: rule.basis[0],
        ..unrelated
    };
    let history_only = Quad {
        graph: id(14),
        ..overlap
    };
    Example {
        rule,
        overlap,
        overlap_basis,
        same_spo_other_graph,
        redundant,
        redundant_basis,
        unrelated,
        unrelated_basis,
        history_only,
    }
}

fn graph_constraint(graph: TermId) -> Option<TermId> {
    (!graph.is_default_graph()).then_some(graph)
}

fn assert_patterns<'a>(store: impl LiveRead<'a>, expected: &HashSet<Quad>) {
    for probe in expected {
        for mask in 0..16 {
            let pattern = Pattern {
                subject: (mask & 1 != 0).then_some(probe.subject),
                predicate: (mask & 2 != 0).then_some(probe.predicate),
                object: (mask & 4 != 0).then_some(probe.object),
                graph: (mask & 8 != 0).then_some(graph_constraint(probe.graph)),
            };
            let matching = expected
                .iter()
                .copied()
                .filter(|quad| {
                    pattern.subject.is_none_or(|id| id == quad.subject)
                        && pattern.predicate.is_none_or(|id| id == quad.predicate)
                        && pattern.object.is_none_or(|id| id == quad.object)
                        && pattern
                            .graph
                            .is_none_or(|id| id == graph_constraint(quad.graph))
                })
                .collect();
            assert!(
                exact(&matching, store.rows(pattern)),
                "pattern mask {mask:04b}"
            );
        }
    }
    let graph_names: HashSet<_> = expected
        .iter()
        .filter_map(|quad| graph_constraint(quad.graph))
        .collect();
    let actual: Vec<_> = store.graph_names().collect();
    assert_eq!(actual.len(), graph_names.len());
    assert_eq!(actual.into_iter().collect::<HashSet<_>>(), graph_names);
    for raw in 1..16 {
        let id = TermId::from_u32(raw).expect("positive fixture id");
        assert_eq!(store.contains_graph(id), graph_names.contains(&id));
    }
}

fn assert_snapshot(
    key: LayerKey,
    held: &[Quad],
    history: &[Quad],
    actual_derived: &HashSet<Quad>,
    expected_derived: &[Quad],
) {
    assert_eq!(
        actual_derived,
        &expected_derived.iter().copied().collect::<HashSet<_>>()
    );
    let one = one_index(held, history, actual_derived);
    let two = TwoIndexes::build(key, held, history, actual_derived);
    assert!(two.open((key.0, key.1 + 1)).is_none());
    assert!(two.open(([0; 32], key.1)).is_none());
    let pair = two.open(key).expect("matching digest and cursor");
    let pattern = Pattern::default();
    let expected_live = held.iter().copied().collect();
    let expected_history = held.iter().chain(history).copied().collect();
    for (view, expected) in [
        (View::Live, &expected_live),
        (View::History, &expected_history),
    ] {
        assert!(exact(expected, one_asserted(&one, pattern, view)));
        assert!(exact(
            expected,
            pattern.rows(pair.asserted, view).map(|(quad, _)| quad)
        ));
    }
    let expected_union = held.iter().chain(expected_derived).copied().collect();
    assert_patterns(&one, &expected_union);
    assert_patterns(pair, &expected_union);
}

fn withdraw(held: &mut Vec<Quad>, history: &mut Vec<Quad>, quad: Quad) {
    let position = held
        .iter()
        .position(|row| *row == quad)
        .expect("held fixture row");
    history.push(held.swap_remove(position));
}

pub fn run() {
    controls();
    introduced_term();
    println!(
        "controls: 5 revisions; 16 pattern masks; graph isolation, asserted/history visibility, rule digest and cursor checks passed"
    );
    println!(
        "negative controls rejected: concatenation, deleting a still-supported fact, stale orphan, asserted-view leak"
    );
    println!("derived-only term control: existing IDs preserved, join and result decode match");
}

fn introduced_term() {
    let mut terms = Dictionary::new();
    let a = iri(&mut terms, "urn:p6:a");
    let b = iri(&mut terms, "urn:p6:b");
    let link = iri(&mut terms, "urn:p6:link");
    let witness = iri(&mut terms, "urn:p6:witness");
    let held = [
        Quad::in_default_graph(a, link, b),
        Quad::in_default_graph(b, witness, a),
    ];
    let asserted_prefix = terms.len();
    let new = iri(&mut terms, "urn:p6:introduced");
    assert_eq!(new.as_u32() as usize, asserted_prefix + 1);
    assert_eq!(iri(&mut terms, "urn:p6:b"), b);
    // A fixture rule witnessing b introduces a constant absent from the asserted terms.
    let derived = HashSet::from([Quad::in_default_graph(held[1].subject, link, new)]);
    let one = one_index(&held, &[], &derived);
    let key = (RULE, 1);
    let two = TwoIndexes::build(key, &held, &[], &derived);
    let pair = two.open(key).expect("matching digest and cursor");
    let query = SparqlParser::new()
        .parse_query(
            "SELECT ?end WHERE { <urn:p6:a> <urn:p6:link> ?mid . ?mid <urn:p6:link> ?end . }",
        )
        .expect("fixture query parses");
    let check = |result: QueryResults<'_>| {
        let QueryResults::Solutions(mut rows) = result else {
            panic!("expected SELECT")
        };
        let row = rows
            .next()
            .expect("join yields one result")
            .expect("result decodes");
        assert_eq!(row.get("end"), Some(terms.resolve(new)));
        assert!(rows.next().is_none());
    };
    let evaluator = QueryEvaluator::new();
    check(
        evaluator
            .prepare(&query)
            .execute(QueryRead {
                store: &one,
                terms: &terms,
                transient: Default::default(),
            })
            .expect("one-index query evaluates"),
    );
    check(
        evaluator
            .prepare(&query)
            .execute(QueryRead {
                store: pair,
                terms: &terms,
                transient: Default::default(),
            })
            .expect("two-index query evaluates"),
    );
}

fn controls() {
    let x = example();
    let mut held = vec![
        x.overlap,
        x.overlap_basis,
        x.same_spo_other_graph,
        x.redundant_basis[0],
        x.redundant_basis[1],
        x.unrelated_basis,
    ];
    let mut history = vec![x.history_only];
    let initial = x.rule.infer(&held);
    let pattern = Pattern::default();
    let key = (RULE, 1);
    let two = TwoIndexes::build(key, &held, &history, &initial);
    let pair = two.open(key).expect("matching digest and cursor");
    let initial_union = held.iter().chain(&initial).copied().collect();
    assert!(!exact(
        &initial_union,
        pair.asserted
            .rows(pattern)
            .chain(pair.derived.rows(pattern))
    ));
    assert_snapshot(
        key,
        &held,
        &history,
        &initial,
        &[x.overlap, x.redundant, x.unrelated],
    );

    withdraw(&mut held, &mut history, x.redundant_basis[0]);
    let after_first = x.rule.infer(&held);
    assert_snapshot(
        (RULE, 2),
        &held,
        &history,
        &after_first,
        &[x.overlap, x.redundant, x.unrelated],
    );
    let mut dropped_early = after_first.clone();
    dropped_early.remove(&x.redundant);
    let expected = held.iter().chain(&after_first).copied().collect();
    assert!(!exact(
        &expected,
        (&one_index(&held, &history, &dropped_early)).rows(pattern)
    ));

    withdraw(&mut held, &mut history, x.redundant_basis[1]);
    let after_last = x.rule.infer(&held);
    assert_snapshot(
        (RULE, 3),
        &held,
        &history,
        &after_last,
        &[x.overlap, x.unrelated],
    );
    let expected = held.iter().chain(&after_last).copied().collect();
    assert!(!exact(
        &expected,
        (&one_index(&held, &history, &initial)).rows(pattern)
    ));

    withdraw(&mut held, &mut history, x.overlap);
    let after_assertion = x.rule.infer(&held);
    assert_snapshot(
        (RULE, 4),
        &held,
        &history,
        &after_assertion,
        &[x.overlap, x.unrelated],
    );
    let expected_asserted = held.iter().copied().collect();
    assert!(!exact(
        &expected_asserted,
        (&one_index(&held, &history, &after_assertion)).rows(pattern)
    ));

    withdraw(&mut held, &mut history, x.overlap_basis);
    let after_overlap_basis = x.rule.infer(&held);
    assert_snapshot(
        (RULE, 5),
        &held,
        &history,
        &after_overlap_basis,
        &[x.unrelated],
    );
}
