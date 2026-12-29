// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::{dataset::View, parse_turtle, query::CancellationToken};
use std::collections::HashSet;

fn program(shapes: &str) -> Program {
    let body =
        format!("@prefix sh: <http://www.w3.org/ns/shacl#> . @prefix : <urn:ex:> . {shapes}");
    let graph = parse_turtle(&body, None)
        .unwrap()
        .quads(View::Live)
        .map(|q| oxrdf::Triple::new(q.subject, q.predicate, q.object))
        .collect();
    let program = compile(&graph, &[]).unwrap();
    assert!(program.lowered().is_none());
    program
}

const COMPUTED: &str = r#"
    :S sh:targetClass :Box ; sh:property :P ; sh:rule :derive, :leak .
    :P sh:path :copy ; sh:values [ <http://www.w3.org/ns/shacl-node-expr#pathValues> :width ] .
    :derive a sh:SPARQLRule ; sh:expectedPredicate :copy ;
        sh:construct "CONSTRUCT { $this <urn:ex:size> ?v } WHERE { $this <urn:ex:copy> ?v }" .
    :leak a sh:SPARQLRule ; sh:layer 1 ;
        sh:construct "CONSTRUCT { $this <urn:ex:leak> ?v } WHERE { $this <urn:ex:copy> ?v }" .
"#;

#[test]
fn computed_support_retracts_and_does_not_leak_to_next_layer() {
    let data = parse_turtle("<urn:x> a <urn:ex:Box> ; <urn:ex:width> 13 .", None).unwrap();
    let plan = program(COMPUTED);
    let opts = EvalOptions::default();
    let mut inference = plan
        .start(&data, &opts, RuleReplayContext::capture())
        .unwrap();
    let facts = inference.facts().to_vec();
    assert_eq!(facts.len(), 1);
    let fact = &facts[0];
    assert_eq!(fact.quad.predicate.as_str(), "urn:ex:size");
    assert_eq!(fact.support.method.as_str(), "urn:ex:derive");
    let held: HashSet<_> = data.quads(View::Live).collect();
    assert_eq!(
        fact.support
            .premises
            .iter()
            .cloned()
            .collect::<HashSet<_>>(),
        held
    );
    for removed in &held {
        let reduced = IndexedDataset::from_quads(
            held.iter()
                .filter(|q| *q != removed)
                .cloned()
                .map(|q| (q, true)),
        );
        let before = inference.context().clone();
        let stop = CancellationToken::new();
        stop.cancel();
        let cancelled = EvalOptions {
            cancellation: Some(stop),
            ..opts.clone()
        };
        assert!(matches!(
            inference.refresh(&reduced, &cancelled, RuleReplayContext::capture()),
            Err(RuleEvalError::Cancelled)
        ));
        assert_eq!(inference.context(), &before);
        assert_eq!(inference.facts(), facts);
        let delta = inference
            .refresh(&reduced, &opts, RuleReplayContext::capture())
            .unwrap();
        assert_eq!(delta.removed, [fact.quad.clone()]);
        assert!(delta.added.is_empty());
        let edited = inference.facts();
        assert!(edited.is_empty());
        assert_eq!(
            edited,
            program(COMPUTED)
                .replay(&reduced, &opts, inference.context())
                .unwrap()
        );
        let restored = inference.refresh(&data, &opts, before).unwrap();
        assert_eq!(restored.added, delta.removed);
        assert!(restored.removed.is_empty());
        assert_eq!(inference.facts(), facts);
    }
    assert_eq!(facts, plan.evaluate(&data).unwrap());
}

#[test]
fn once_precedes_repetition_even_at_higher_order_and_replays_exactly() {
    let shapes = r#"
        :late a sh:SPARQLRule ; sh:order 5 ; sh:runOnce true ; sh:expectedPredicate :p ;
            sh:construct "CONSTRUCT { <urn:x> <urn:p> ?n } WHERE { BIND(BNODE() AS ?n) }" .
        :early a sh:SPARQLRule ; sh:order 0 ;
            sh:construct "CONSTRUCT { <urn:x> <urn:bad> true } WHERE { FILTER NOT EXISTS { <urn:x> <urn:p> ?n } }" .
    "#;
    let data = IndexedDataset::from_quads([]);
    let clock = RuleReplayContext::capture();
    let opts = EvalOptions::default();
    let facts = program(shapes).replay(&data, &opts, &clock).unwrap();
    assert_eq!(facts.len(), 1);
    assert!(matches!(facts[0].quad.object, Term::BlankNode(_)));
    let saved = serde_json::to_vec(&clock).unwrap();
    let restored = serde_json::from_slice(&saved).unwrap();
    assert_eq!(
        facts,
        program(shapes).replay(&data, &opts, &restored).unwrap()
    );
}
#[test]
fn same_order_is_independent_of_rule_names() {
    let data = IndexedDataset::from_quads([]);
    let run = |p, q| {
        let shapes = format!(
            r#"
        :{p} a sh:SPARQLRule ; sh:construct "CONSTRUCT {{ <urn:x> <urn:p> true }} WHERE {{ FILTER NOT EXISTS {{ <urn:x> <urn:q> true }} }}" .
        :{q} a sh:SPARQLRule ; sh:construct "CONSTRUCT {{ <urn:x> <urn:q> true }} WHERE {{ FILTER NOT EXISTS {{ <urn:x> <urn:p> true }} }}" .
        "#
        );
        program(&shapes)
            .evaluate(&data)
            .unwrap()
            .into_iter()
            .map(|f| f.quad)
            .collect::<HashSet<_>>()
    };
    let forward = run("a", "z");
    assert_eq!(forward.len(), 2);
    assert_eq!(forward, run("z", "a"));
}
#[test]
fn cancellation_and_both_limits_discard_unfinished_graph() {
    let data = IndexedDataset::from_quads([]);
    let plan = program(
        r#":rule a sh:SPARQLRule ;
        sh:construct "CONSTRUCT { <urn:x> <urn:p> ?n } WHERE { BIND(BNODE() AS ?n) }" ."#,
    );
    let run = |options| plan.replay(&data, &options, &RuleReplayContext::capture());
    assert!(matches!(
        run(EvalOptions {
            max_passes_per_stratum: 3,
            ..EvalOptions::default()
        }),
        Err(RuleEvalError::FixedPointLimit { passes: 3, .. })
    ));
    assert!(matches!(
        run(EvalOptions {
            max_statements: Some(2),
            ..EvalOptions::default()
        }),
        Err(RuleEvalError::StatementLimit { max: 2 })
    ));
    let count = std::sync::atomic::AtomicUsize::new(0);
    let token = CancellationToken::with_check(move || {
        count.fetch_add(1, std::sync::atomic::Ordering::Relaxed) > 10
    });
    assert!(matches!(
        run(EvalOptions {
            cancellation: Some(token),
            ..EvalOptions::default()
        }),
        Err(RuleEvalError::Cancelled)
    ));
    assert_eq!(data.quads(View::Live).count(), 0);
}
