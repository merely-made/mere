// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use eidetic::schema::Hash;
use mere::dataset::{
    DerivedError, DerivedFact, DerivedKey, DerivedSupport, IndexedDataset, Refresh, View,
};
use mere::model::{
    AssertionWithdrawal, EdgePayload, PersistedResourceRecord, ResourceNode, ResourceStore,
    SemanticStatementSpec,
};
use mere::{
    ASSERTION_HISTORY_GRAPH_IRI, PROV_WAS_ATTRIBUTED_TO, ResourceGraph,
    reifier::statement_reifier_id, sorted_nquads, to_nquads, to_nquads_with_history,
};
use muniment::journal::Seq;
use oxrdf::{GraphName, NamedNode, Quad};

fn iri(local: &str) -> NamedNode {
    NamedNode::new(format!("urn:p6:{local}")).unwrap()
}

fn triple(predicate: &str) -> Quad {
    Quad::new(iri("a"), iri(predicate), iri("b"), GraphName::DefaultGraph)
}

fn key(cursor: u64) -> DerivedKey {
    DerivedKey {
        rule_digest: Hash::of(b"test rule pack"),
        cursor: Seq(cursor),
    }
}

fn conclusion(quad: &Quad, proof: &Quad) -> DerivedFact {
    DerivedFact {
        quad: quad.clone(),
        support: DerivedSupport {
            method: iri("rule"),
            premises: vec![proof.clone()],
        },
    }
}

fn claim(payload: &mut EdgePayload, predicate: &str, author: &str) -> String {
    payload
        .assert_semantic_statement(SemanticStatementSpec {
            predicate: iri(predicate).into_string(),
            provenance_iri: Some(iri(author).into_string()),
            ..Default::default()
        })
        .statement_id
}

fn attribution(statement: &str, author: &str) -> Quad {
    Quad::new(
        NamedNode::new(statement_reifier_id(statement)).unwrap(),
        NamedNode::new(PROV_WAS_ATTRIBUTED_TO).unwrap(),
        iri(author),
        GraphName::DefaultGraph,
    )
}

fn withdraw(payload: &mut EdgePayload, statement: &str) {
    assert!(payload.withdraw_semantic_statement(
        statement,
        AssertionWithdrawal {
            at_ms: Some(2),
            by: Some(iri("editor").into_string()),
        }
    ));
}

struct RecordedGraph {
    store: ResourceStore,
    a: ResourceNode,
    b: ResourceNode,
}

impl RecordedGraph {
    fn new() -> Self {
        let mut store = ResourceStore::new();
        let a = ResourceNode::from_canonical_iri(iri("a").as_str());
        let b = ResourceNode::from_canonical_iri(iri("b").as_str());
        for node in [&a, &b] {
            assert!(
                store
                    .put_record(
                        node.id(),
                        PersistedResourceRecord {
                            canonical_iri: node.canonical_iri().to_owned(),
                            facets: vec![],
                        }
                    )
                    .is_some()
            );
        }
        Self { store, a, b }
    }

    fn write(&mut self, edge: &EdgePayload) {
        assert!(
            self.store
                .replace_edges(self.a.id(), self.b.id(), vec![edge.clone()])
                .is_some()
        );
    }

    fn graph(&self) -> &ResourceGraph {
        &self.store
    }
}

#[test]
fn independent_statement_supports_withdraw_without_losing_asserted_overlap() {
    let mut recorded = RecordedGraph::new();
    let mut edge = EdgePayload::new();
    let alice = claim(&mut edge, "basis", "alice");
    let bob = claim(&mut edge, "basis", "bob");
    assert_ne!(alice, bob, "same asserted SPO with independent provenance");
    claim(&mut edge, "overlap", "author");
    recorded.write(&edge);

    let a = attribution(&alice, "alice");
    let b = attribution(&bob, "bob");
    let overlap = triple("overlap");
    let only_derived = triple("derived");
    let unrelated = triple("unrelated");
    let a_overlap = conclusion(&overlap, &a);
    let b_overlap = conclusion(&overlap, &b);
    let a_derived = conclusion(&only_derived, &a);
    let b_derived = conclusion(&only_derived, &b);
    let independent = conclusion(&unrelated, &overlap);
    let mut dataset = IndexedDataset::for_graph_at(recorded.graph(), key(1).cursor);
    let physical_before = dataset.len();
    let held_export = to_nquads(recorded.graph());
    let history_export = to_nquads_with_history(recorded.graph());
    let index_export = sorted_nquads(dataset.quads(View::Live)).unwrap();
    let eval = dataset.begin_derivation(key(1)).unwrap();
    let mut duplicate = a_derived.clone();
    duplicate.support.premises.push(a.clone());
    dataset
        .replace_derived(
            eval,
            [
                a_derived,
                b_derived.clone(),
                a_overlap,
                b_overlap.clone(),
                duplicate,
                independent.clone(),
            ],
        )
        .unwrap();

    assert_eq!(
        dataset.len(),
        physical_before + 2,
        "overlap shares a physical row"
    );
    let combined = dataset.derived_view(&key(1)).unwrap();
    assert_eq!(combined.quads().filter(|q| *q == overlap).count(), 1);
    assert_eq!(combined.quads().filter(|q| *q == only_derived).count(), 1);
    let supports = combined.supports(&only_derived);
    assert_eq!(supports.len(), 2);
    assert!(supports.contains(&conclusion(&only_derived, &a).support));
    assert!(supports.contains(&b_derived.support));
    assert_eq!(
        sorted_nquads(dataset.quads(View::Live)).unwrap(),
        index_export
    );
    assert_eq!(
        sorted_nquads(dataset.quads(View::History)).unwrap(),
        index_export
    );
    assert_eq!(to_nquads(recorded.graph()), held_export);
    assert_eq!(to_nquads_with_history(recorded.graph()), history_export);
    dataset.verify_against_fresh(recorded.graph()).unwrap();

    withdraw(&mut edge, &alice);
    recorded.write(&edge);
    assert_eq!(
        dataset.refresh_at(recorded.graph(), key(2).cursor, &[]),
        Refresh::Incremental
    );
    assert_eq!(
        dataset.derived_view(&key(1)).unwrap_err(),
        DerivedError::StaleRevision
    );
    assert_eq!(
        dataset.derived_view(&key(2)).unwrap_err(),
        DerivedError::Unavailable
    );
    assert!(dataset.quads(View::Live).any(|q| q == triple("basis")));
    let history = to_nquads_with_history(recorded.graph());
    assert!(history.contains(&format!("{} <{ASSERTION_HISTORY_GRAPH_IRI}> .", a)));
    assert!(!to_nquads(recorded.graph()).contains(&a.to_string()));
    let eval = dataset.begin_derivation(key(2)).unwrap();
    let control = dataset.replace_derived(eval.clone(), [conclusion(&only_derived, &a)]);
    assert_eq!(control, Err(DerivedError::MissingPremise(Box::new(a))));
    println!(
        "withdrawn exact statement control: {}",
        control.unwrap_err()
    );
    dataset
        .replace_derived(eval, [b_overlap, b_derived.clone(), independent.clone()])
        .unwrap();
    let combined = dataset.derived_view(&key(2)).unwrap();
    assert_eq!(combined.supports(&only_derived), [b_derived.support]);
    assert!(combined.quads().any(|q| q == only_derived));
    dataset.verify_against_fresh(recorded.graph()).unwrap();

    withdraw(&mut edge, &bob);
    recorded.write(&edge);
    assert_eq!(
        dataset.refresh_at(recorded.graph(), key(3).cursor, &[]),
        Refresh::Incremental
    );
    let eval = dataset.begin_derivation(key(3)).unwrap();
    dataset.replace_derived(eval, [independent]).unwrap();
    let combined = dataset.derived_view(&key(3)).unwrap();
    assert!(
        !combined
            .quads()
            .any(|q| q == only_derived || q == triple("basis"))
    );
    assert_eq!(combined.quads().filter(|q| *q == overlap).count(), 1);
    assert!(combined.quads().any(|q| q == unrelated));
    assert!(combined.supports(&overlap).is_empty());
    dataset.verify_against_fresh(recorded.graph()).unwrap();
    assert!(!to_nquads_with_history(recorded.graph()).contains("urn:p6:derived"));
}

#[test]
fn stale_and_unsupported_results_cannot_publish_or_alias_another_revision() {
    let mut recorded = RecordedGraph::new();
    let mut edge = EdgePayload::new();
    claim(&mut edge, "basis", "author");
    recorded.write(&edge);
    let held = triple("basis");
    let inferred = triple("inferred");
    let mut dataset = IndexedDataset::for_graph_at(recorded.graph(), key(1).cursor);
    let mut same_source = IndexedDataset::for_graph_at(recorded.graph(), key(1).cursor);
    let eval = dataset.begin_derivation(key(1)).unwrap();
    assert_eq!(
        same_source.replace_derived(eval.clone(), []),
        Err(DerivedError::StaleRevision)
    );
    dataset
        .replace_derived(eval.clone(), [conclusion(&inferred, &held)])
        .unwrap();
    let other_pack = DerivedKey {
        rule_digest: Hash::of(b"other pack"),
        ..key(1)
    };
    assert_eq!(
        dataset.derived_view(&other_pack).unwrap_err(),
        DerivedError::Unavailable
    );

    let footprint = (dataset.len(), dataset.term_count());
    let new_fact = triple("must-not-intern");
    let control = dataset.replace_derived(
        eval.clone(),
        [
            conclusion(&new_fact, &held),
            conclusion(&inferred, &inferred),
        ],
    );
    assert_eq!(
        control,
        Err(DerivedError::MissingPremise(Box::new(inferred.clone())))
    );
    println!("derived-only premise control: {}", control.unwrap_err());
    assert_eq!((dataset.len(), dataset.term_count()), footprint);
    assert_eq!(
        dataset.derived_view(&key(1)).unwrap().supports(&inferred),
        [conclusion(&inferred, &held).support]
    );

    assert_eq!(
        dataset.refresh_at(recorded.graph(), key(2).cursor, &[]),
        Refresh::Current
    );
    let control = dataset.replace_derived(eval, []);
    assert_eq!(control, Err(DerivedError::StaleRevision));
    println!("cursor-only change control: {}", control.unwrap_err());
    assert_eq!(
        dataset.derived_view(&key(1)).unwrap_err(),
        DerivedError::StaleRevision
    );
    assert_eq!(
        dataset.derived_view(&key(2)).unwrap_err(),
        DerivedError::Unavailable
    );

    let eval = dataset.begin_derivation(key(2)).unwrap();
    claim(&mut edge, "edit", "editor");
    recorded.write(&edge);
    assert_eq!(
        dataset.refresh_at(recorded.graph(), key(2).cursor, &[]),
        Refresh::Incremental
    );
    assert_eq!(
        dataset.replace_derived(eval, []),
        Err(DerivedError::StaleRevision)
    );
    assert_eq!(
        dataset.derived_view(&key(2)).unwrap_err(),
        DerivedError::Unavailable
    );
    let eval = dataset.begin_derivation(key(2)).unwrap();
    dataset
        .replace_derived(eval, [conclusion(&inferred, &held)])
        .unwrap();
    dataset.refresh(recorded.graph(), &[]);
    assert_eq!(
        dataset.derived_view(&key(2)).unwrap_err(),
        DerivedError::Unbound
    );
    assert!(!dataset.quads(View::History).any(|q| q == inferred));
    dataset.verify_against_fresh(recorded.graph()).unwrap();
}

#[cfg(feature = "query")]
#[test]
fn indexed_sparql_and_graph_names_obey_markers_and_share_term_ids() {
    use mere::RdfSource;
    use mere::query::{sparql_derived_on, sparql_on};
    use spareval::QueryableDataset;

    let mut recorded = RecordedGraph::new();
    let mut edge = EdgePayload::new();
    claim(&mut edge, "basis", "author");
    recorded.write(&edge);
    let held = triple("basis");
    let named = Quad::new(iri("b"), iri("next"), iri("c"), iri("derived-graph"));
    let coverage = recorded.graph().coverage_note();
    let mut dataset = IndexedDataset::for_graph_at(recorded.graph(), key(1).cursor);
    let old_b = dataset
        .read(View::Live)
        .internalize_term(iri("b").into())
        .unwrap();
    let eval = dataset.begin_derivation(key(1)).unwrap();
    dataset
        .replace_derived(eval, [conclusion(&held, &held), conclusion(&named, &held)])
        .unwrap();
    let combined = dataset.derived_view(&key(1)).unwrap();
    assert_eq!(
        combined.read().internalize_term(iri("b").into()).unwrap(),
        old_b
    );
    assert_eq!(
        combined
            .quads_matching(
                None,
                Some(&iri("next")),
                None,
                Some(&iri("derived-graph").into())
            )
            .collect::<Vec<_>>(),
        [named.clone()]
    );

    let join = "SELECT ?g ?end WHERE { <urn:p6:a> <urn:p6:basis> ?m . GRAPH ?g { ?m <urn:p6:next> ?end } }";
    let named_graph = "ASK { GRAPH <urn:p6:derived-graph> {} }";
    let list_graphs = "SELECT ?g WHERE { GRAPH ?g {} }";
    for view in [View::Live, View::History] {
        assert!(
            sparql_on(&dataset, join, view, coverage.clone())
                .unwrap()
                .rows
                .is_empty()
        );
        assert!(
            sparql_on(&dataset, list_graphs, view, coverage.clone())
                .unwrap()
                .rows
                .is_empty()
        );
        assert_eq!(
            sparql_on(&dataset, named_graph, view, coverage.clone())
                .unwrap()
                .rows,
            [[Some("false".into())]]
        );
    }
    assert_eq!(
        sparql_derived_on(combined, join, coverage.clone())
            .unwrap()
            .rows,
        [[Some("urn:p6:derived-graph".into()), Some("urn:p6:c".into())]]
    );
    assert_eq!(
        sparql_derived_on(combined, list_graphs, coverage.clone())
            .unwrap()
            .rows,
        [[Some("urn:p6:derived-graph".into())]]
    );
    assert_eq!(
        sparql_derived_on(combined, named_graph, coverage)
            .unwrap()
            .rows,
        [[Some("true".into())]]
    );

    claim(&mut edge, "edit", "editor");
    recorded.write(&edge);
    assert_eq!(
        dataset.refresh_at(recorded.graph(), key(2).cursor, &[]),
        Refresh::Incremental
    );
    let eval = dataset.begin_derivation(key(2)).unwrap();
    dataset
        .replace_derived(eval, [conclusion(&named, &held)])
        .unwrap();
    let combined = dataset.derived_view(&key(2)).unwrap();
    assert_eq!(
        combined.read().internalize_term(iri("b").into()).unwrap(),
        old_b
    );
}

#[test]
fn assertion_marker_changes_and_the_history_row_stay_independent() {
    let mut recorded = RecordedGraph::new();
    let mut edge = EdgePayload::new();
    claim(&mut edge, "basis", "author");
    recorded.write(&edge);
    let proof = triple("basis");
    let promoted = triple("promoted");
    let derived = conclusion(&promoted, &proof);
    let mut dataset = IndexedDataset::for_graph_at(recorded.graph(), key(1).cursor);
    let eval = dataset.begin_derivation(key(1)).unwrap();
    dataset.replace_derived(eval, [derived.clone()]).unwrap();
    assert!(!dataset.quads(View::Live).any(|q| q == promoted));

    let statement = claim(&mut edge, "promoted", "editor");
    recorded.write(&edge);
    assert_eq!(
        dataset.refresh_at(recorded.graph(), key(2).cursor, &[]),
        Refresh::Incremental
    );
    assert!(dataset.quads(View::Live).any(|q| q == promoted));
    let eval = dataset.begin_derivation(key(2)).unwrap();
    dataset.replace_derived(eval, [derived.clone()]).unwrap();
    assert_eq!(
        dataset
            .derived_view(&key(2))
            .unwrap()
            .quads()
            .filter(|q| *q == promoted)
            .count(),
        1
    );
    dataset.verify_against_fresh(recorded.graph()).unwrap();

    withdraw(&mut edge, &statement);
    recorded.write(&edge);
    assert_eq!(
        dataset.refresh_at(recorded.graph(), key(3).cursor, &[]),
        Refresh::Incremental
    );
    let mut history = attribution(&statement, "editor");
    history.graph_name = NamedNode::new(ASSERTION_HISTORY_GRAPH_IRI).unwrap().into();
    let eval = dataset.begin_derivation(key(3)).unwrap();
    dataset
        .replace_derived(eval.clone(), [derived, conclusion(&history, &proof)])
        .unwrap();
    assert!(
        !dataset
            .quads(View::Live)
            .any(|q| q == promoted || q == history)
    );
    assert!(!dataset.quads(View::History).any(|q| q == promoted));
    assert_eq!(
        dataset
            .quads(View::History)
            .filter(|q| *q == history)
            .count(),
        1
    );
    let combined = dataset.derived_view(&key(3)).unwrap();
    assert!(combined.quads().any(|q| q == promoted));
    assert!(combined.quads().any(|q| q == history));
    dataset.verify_against_fresh(recorded.graph()).unwrap();

    dataset.replace_derived(eval, []).unwrap();
    assert_eq!(
        dataset
            .quads(View::History)
            .filter(|q| *q == history)
            .count(),
        1
    );
    assert!(
        !dataset
            .derived_view(&key(3))
            .unwrap()
            .quads()
            .any(|q| q == promoted || q == history)
    );
    dataset.verify_against_fresh(recorded.graph()).unwrap();
}
