//! A dataset that follows a changing graph carries its derived layer, and ends up where a new
//! dataset would.

use std::collections::BTreeSet;

use muniment::journal::Seq;
use proptest::prelude::*;
use spareval::CancellationToken;

use super::super::admit;
use super::{EvalOptions, RuleEvalError, RuleGraphScope, materialize_with_options};
use crate::ResourceGraph;
use crate::dataset::{IndexedDataset, View};
use crate::model::{
    EdgePayload, PersistedResourceRecord, ResourceNode, ResourceStore, SemanticStatementSpec,
};

const RULES: &str = "PREFIX : <urn:t:>
    RULE :far { ?x :to ?z } WHERE { ?x :to ?y . ?y :to ?z }
    RULE :back { ?y :from ?x } WHERE { ?x :to ?y }
    RULE :lone { ?x :lone true } WHERE { ?x :to ?y NOT { ?y :to ?x } }";
const NODES: usize = 4;

struct Recorded {
    store: ResourceStore,
    nodes: Vec<ResourceNode>,
}

impl Recorded {
    fn new() -> Self {
        let mut store = ResourceStore::new();
        let nodes: Vec<_> = (0..NODES)
            .map(|index| ResourceNode::from_canonical_iri(&format!("urn:t:n{index}")))
            .collect();
        for node in &nodes {
            let record = PersistedResourceRecord {
                canonical_iri: node.canonical_iri().to_owned(),
                facets: vec![],
            };
            assert!(store.put_record(node.id(), record).is_some());
        }
        Self { store, nodes }
    }

    fn graph(&self) -> &ResourceGraph {
        &self.store
    }

    fn write(&mut self, links: &BTreeSet<(usize, usize)>) {
        for from in 0..NODES {
            for to in 0..NODES {
                let mut edges = Vec::new();
                if links.contains(&(from, to)) {
                    let mut edge = EdgePayload::new();
                    edge.assert_semantic_statement(SemanticStatementSpec {
                        predicate: "urn:t:to".into(),
                        ..Default::default()
                    });
                    edges.push(edge);
                }
                let (from, to) = (self.nodes[from].id(), self.nodes[to].id());
                // `None` when nothing changed.
                let _ = self.store.replace_edges(from, to, edges);
            }
        }
    }
}

fn links() -> impl Strategy<Value = BTreeSet<(usize, usize)>> {
    prop::collection::btree_set((0..NODES, 0..NODES), 0..7)
}

#[test]
fn an_edit_that_is_stopped_halfway_is_done_from_the_start() {
    let rules = admit(RULES, Some("urn:t:rules")).unwrap();
    let key = |cursor| RuleGraphScope::default().key(&rules, cursor);
    let options = EvalOptions::default();
    let mut recorded = Recorded::new();
    recorded.write(&BTreeSet::from([(0, 1), (1, 2)]));
    let mut data = IndexedDataset::for_graph_at(recorded.graph(), Seq(0));
    materialize_with_options(&mut data, key(Seq(0)), &rules, &options).unwrap();
    recorded.write(&BTreeSet::from([(1, 2), (2, 3)]));
    data.refresh_at(recorded.graph(), Seq(1), &[]);

    let stop = CancellationToken::new();
    stop.cancel();
    let stopped = EvalOptions {
        cancellation: Some(stop),
        ..EvalOptions::default()
    };
    let answer = materialize_with_options(&mut data, key(Seq(1)), &rules, &stopped);
    assert!(
        matches!(answer, Err(RuleEvalError::Cancelled)),
        "{answer:?}"
    );
    assert!(data.derived_view(&key(Seq(1))).is_err());

    materialize_with_options(&mut data, key(Seq(1)), &rules, &options).unwrap();
    let mut fresh = IndexedDataset::for_graph_at(recorded.graph(), Seq(1));
    materialize_with_options(&mut fresh, key(Seq(1)), &rules, &options).unwrap();
    let quads = |data: &IndexedDataset| -> BTreeSet<String> {
        let view = data.derived_view(&key(Seq(1))).unwrap();
        view.quads().map(|quad| quad.to_string()).collect()
    };
    assert_eq!(quads(&data), quads(&fresh));
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn a_carried_layer_equals_a_new_one(steps in prop::collection::vec(links(), 2..6)) {
        let rules = admit(RULES, Some("urn:t:rules")).unwrap();
        let options = EvalOptions::default();
        let mut recorded = Recorded::new();
        recorded.write(&steps[0]);
        let mut data = IndexedDataset::for_graph_at(recorded.graph(), Seq(0));
        let key = |cursor| RuleGraphScope::default().key(&rules, cursor);
        materialize_with_options(&mut data, key(Seq(0)), &rules, &options).unwrap();
        for (step, links) in steps.iter().enumerate().skip(1) {
            let cursor = Seq(step as u64);
            recorded.write(links);
            data.refresh_at(recorded.graph(), cursor, &[]);
            prop_assert!(data.clone().take_earlier(&key(cursor)).is_some(), "nothing to carry");
            // Now and then two edits pass before the rules are asked for again.
            if step % 3 == 2 && step + 1 < steps.len() {
                continue;
            }
            materialize_with_options(&mut data, key(cursor), &rules, &options).unwrap();
            let mut fresh = IndexedDataset::for_graph_at(recorded.graph(), cursor);
            materialize_with_options(&mut fresh, key(cursor), &rules, &options).unwrap();

            let quads = |data: &IndexedDataset| -> BTreeSet<String> {
                let view = data.derived_view(&key(cursor)).unwrap();
                view.quads().map(|quad| quad.to_string()).collect()
            };
            prop_assert_eq!(quads(&data), quads(&fresh));
            let held = |data: &IndexedDataset| -> BTreeSet<String> {
                data.quads(View::Live).map(|quad| quad.to_string()).collect()
            };
            prop_assert_eq!(held(&data), held(&fresh));
            prop_assert_eq!(data.len(), fresh.len(), "leftover rows");
            data.verify_against_fresh(recorded.graph()).map_err(TestCaseError::fail)?;
            let (carried, new) = (data.derived_view(&key(cursor)).unwrap(), fresh.derived_view(&key(cursor)).unwrap());
            for quad in new.quads() {
                prop_assert_eq!(carried.supports(&quad).is_empty(), new.supports(&quad).is_empty(), "{}", quad);
                for support in carried.supports(&quad) {
                    prop_assert!(support.premises.iter().all(|premise| data.quads(View::Live).any(|held| held == *premise)));
                }
            }
        }
    }
}
