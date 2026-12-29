// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::dataset::{IndexedDataset, View};

fn rows(body: &str) -> Proof {
    crate::parse_turtle(
        &format!("@prefix : <urn:t:> . @prefix owl: <http://www.w3.org/2002/07/owl#> . {body}"),
        None,
    )
    .unwrap()
    .quads(View::Live)
    .collect()
}
fn read(rows: Proof) -> IndexedRead {
    IndexedRead::asserted(
        IndexedDataset::from_quads(rows.into_iter().map(|q| (q, true))),
        View::Live,
    )
}
#[test]
fn support_is_local_positive_and_removable() {
    let input =
        rows(":x :p :a . :y :p :b . :p a owl:FunctionalProperty . :b owl:differentFrom :a .");
    let goal = rows(":x owl:differentFrom :y .");
    let run = |qs| check(&read(qs), &goal, &Options::default());
    let Verdict::Proved { support } = run(input.clone()) else {
        panic!("difference")
    };
    assert_eq!(support.len(), 4);
    let mut reversed = input.clone();
    reversed.reverse();
    assert_eq!(run(reversed), Verdict::Proved { support });
    for i in 0..input.len() {
        let mut changed = input.clone();
        changed[i].graph_name = NamedNode::new_unchecked("urn:elsewhere").into();
        assert_eq!(run(changed), Verdict::Unknown);
    }
}
#[test]
fn joint_witness_and_extra_constraints() {
    let graph = read(rows(
        ":a :p :b . :c :q :d . :e :p :f ; :q :d . :p a owl:ObjectProperty .",
    ));
    let run = |s| check(&graph, &rows(s), &Options::default());
    assert!(matches!(run("_:x :p :f ; :q :d ."), Verdict::Proved { .. }));
    assert!(!matches!(
        run("_:x :p :b ; :q :d ."),
        Verdict::Proved { .. }
    ));
    assert_eq!(
        run("_:x a owl:Restriction ; owl:onProperty :p ; owl:minCardinality 1 ; :q :b ."),
        Verdict::Unsupported
    );
    assert_eq!(
        run(
            "_:x a owl:Class ; owl:unionOf _:l . _:l <http://www.w3.org/1999/02/22-rdf-syntax-ns#first> :v ; <http://www.w3.org/1999/02/22-rdf-syntax-ns#rest> _:l ."
        ),
        Verdict::Unsupported
    );
}
#[test]
fn bounded_and_read_only() {
    let graph = read(rows(":r a owl:ReflexiveProperty ."));
    let goal = rows(":a :r :a .");
    let run = |options| check(&graph, &goal, &options);
    assert_eq!(
        run(Options {
            max_steps: 1,
            ..Options::default()
        }),
        Verdict::Limit
    );
    let stop = CancellationToken::new();
    stop.cancel();
    assert_eq!(
        run(Options {
            cancellation: Some(stop),
            ..Options::default()
        }),
        Verdict::Cancelled
    );
    assert!(matches!(run(Options::default()), Verdict::Proved { .. }));
    assert_eq!(graph.quads_matching(None, None, None, None).count(), 1);
}
