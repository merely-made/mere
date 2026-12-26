use super::*;
use crate::ResourceGraph;
use crate::dataset::{DerivedFact, DerivedKey, DerivedSupport};
use crate::model::{
    AssertionWithdrawal, EdgePayload, NodeProperty, PersistedResourceFacet,
    PersistedResourceRecord, RESOURCE_PROPERTIES, ResourceNode, ResourceStore,
    SemanticStatementSpec,
};
use std::ops::Range;
use uuid::Uuid;

struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 33) as usize % limit
    }
}

fn named(at: usize) -> ResourceNode {
    ResourceNode::for_term(&format!("https://n.test/{at}"))
}

fn put(store: &mut ResourceStore, at: usize, positions: Range<usize>) {
    let position = |position: usize| {
        NodeProperty::new("https://schema.org/position".into(), position.to_string())
    };
    let facets = (!positions.is_empty()).then(|| PersistedResourceFacet {
        facet: RESOURCE_PROPERTIES.into(),
        value_json: serde_json::to_string(&positions.map(position).collect::<Vec<_>>()).unwrap(),
    });
    let record = PersistedResourceRecord {
        canonical_iri: named(at).canonical_iri().to_owned(),
        facets: facets.into_iter().collect(),
    };
    store.put_record(named(at).id(), record);
}

fn claim(predicate: usize) -> SemanticStatementSpec {
    SemanticStatementSpec {
        predicate: format!("https://v.test/p{predicate}"),
        provenance_iri: Some("urn:test:asserter".into()),
        ..Default::default()
    }
}

fn edit(store: &mut ResourceStore, random: &mut Random) {
    let (from, to) = (random.below(9), random.below(9));
    let keys = [from, to].map(|at| store.key_of(&named(at).id()));
    let edges: Vec<_> = store.inner().edge_indices().collect();
    match random.below(8) {
        0 => put(store, from, 0..0),
        1 | 2 => {
            let position = random.below(4);
            put(store, from, position..position + 1);
        },
        3 => {
            store.remove_record(named(from).id());
        },
        4 => {
            if let [Some(from), Some(to)] = keys {
                let mut payload = EdgePayload::new();
                payload.assert_semantic_statement(claim(random.below(3)));
                store.connect(from, to, payload);
            }
        },
        5 => {
            let mut payload = EdgePayload::new();
            payload.assert_semantic_statement(claim(random.below(3)));
            store.replace_edges(named(from).id(), named(to).id(), vec![payload]);
        },
        6 if !edges.is_empty() => {
            let edge = store.edge_mut(edges[random.below(edges.len())]).unwrap();
            edge.assert_semantic_statement(claim(random.below(3)));
            let first = edge.assertions()[0].statement_id.clone();
            let withdrawal = AssertionWithdrawal {
                at_ms: Some(1_000),
                by: None,
            };
            edge.withdraw_semantic_statement(&first, withdrawal);
        },
        7 if !edges.is_empty() => store.disconnect(edges[random.below(edges.len())]),
        _ => {},
    }
}

#[test]
fn a_refresh_follows_every_edit_of_the_resources_by_itself() {
    let (mut read, mut held) = (0, 0);
    for seed in 1..=12_u64 {
        let mut random = Random(0x9E37_79B9_7F4A_7C15 ^ seed.wrapping_mul(0xD1B5_4A32));
        let mut store = ResourceStore::new();
        let mut dataset = IndexedDataset::for_graph(&*store);
        for step in 0..80 {
            let version = store.version();
            for _ in 0..1 + random.below(3) {
                edit(&mut store, &mut random);
            }
            read += store.changed_since(version).unwrap().len();
            held += store.node_count();
            assert_ne!(dataset.refresh(&*store, &[]), Refresh::Rebuilt);
            if let Err(difference) = dataset.verify_against_fresh(&*store) {
                panic!("seed {seed} step {step}: {difference}");
            }
        }
    }
    assert!(read > 1_000 && read < held, "{read} read, {held} held");
}

#[test]
fn an_edit_without_a_name_has_every_resource_read_again() {
    let mut graph = ResourceGraph::new();
    for at in 0..4 {
        graph.insert(named(at).into());
    }
    let mut dataset = IndexedDataset::for_graph(&graph);
    let version = graph.version();
    let [from, to] = [0, 1].map(|at| graph.key_of(&named(at).id()).unwrap());
    let mut payload = EdgePayload::new();
    payload.assert_semantic_statement(claim(0));
    graph.connect(from, to, payload.into());
    assert_eq!(graph.changed_since(version), None);
    assert_eq!(dataset.refresh(&graph, &[]), Refresh::Incremental);
    dataset.verify_against_fresh(&graph).unwrap();
    assert!(dataset.len() > 0);
}

#[test]
fn an_index_full_of_old_terms_is_built_anew() {
    const EACH: usize = MANY_TERMS / 8;
    let mut store = ResourceStore::new();
    put(&mut store, 0, 0..1);
    let mut dataset = IndexedDataset::for_graph(&*store);
    let mut rebuilt = 0;
    for edit in 1..=12 {
        put(&mut store, 0, edit * EACH..(edit + 1) * EACH);
        rebuilt += usize::from(dataset.refresh(&*store, &[]) == Refresh::Rebuilt);
        assert!(dataset.terms.len() < 2 * MANY_TERMS);
    }
    assert!((1..6).contains(&rebuilt), "{rebuilt} times");
    dataset.verify_against_fresh(&*store).unwrap();
}

#[test]
fn a_derived_layer_goes_with_its_rows() {
    let mut store = ResourceStore::new();
    put(&mut store, 0, 0..2);
    let key = DerivedKey {
        rule_digest: eidetic::schema::Hash::of(b"rules"),
        cursor: Seq(1),
    };
    let mut dataset = IndexedDataset::for_graph_at(&*store, key.cursor);
    let premise = dataset.quads(View::Live).next().unwrap();
    let predicate = oxrdf::NamedNode::new_unchecked("https://v.test/derived");
    let fact = DerivedFact {
        quad: oxrdf::Quad {
            predicate: predicate.clone(),
            ..premise.clone()
        },
        support: DerivedSupport {
            method: predicate,
            premises: vec![premise],
        },
    };
    let rows = |dataset: &IndexedDataset| dataset.index.count(None, None, None, Graphs::All);
    let held = rows(&dataset);
    let derivation = dataset.begin_derivation(key).unwrap();
    dataset.replace_derived(derivation, [fact]).unwrap();
    assert_eq!(rows(&dataset), held + 1);
    assert_eq!(dataset.refresh(&*store, &[]), Refresh::Current);
    assert_eq!(rows(&dataset), held);
}

#[test]
fn a_store_names_what_each_write_touched() {
    let mut store = ResourceStore::new();
    let ids: [Uuid; 3] = [0, 1, 2].map(|at| named(at).id());
    let touched = |store: &ResourceStore, version: u64| {
        let mut touched = store.changed_since(version).unwrap();
        touched.sort_unstable();
        touched.dedup();
        touched
    };
    let mut both = vec![ids[0], ids[1]];
    both.sort_unstable();

    let start = store.version();
    for at in 0..3 {
        put(&mut store, at, at..at + 1);
    }
    assert_eq!(touched(&store, start).len(), 3);
    let version = store.version();
    assert!(touched(&store, version).is_empty());

    let keys = ids.map(|id| store.key_of(&id).unwrap());
    let edge = store.connect(keys[0], keys[1], EdgePayload::new());
    assert_eq!(touched(&store, version), both);
    let version = store.version();
    store.edge_mut(edge).unwrap();
    assert_eq!(touched(&store, version), both);
    let version = store.version();
    store.disconnect(edge);
    assert_eq!(touched(&store, version), both);
    let version = store.version();
    store.remove_record(ids[2]).unwrap();
    assert_eq!(touched(&store, version), [ids[2]]);
}
