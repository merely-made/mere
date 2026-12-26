use eidetic::schema::Hash;
use muniment::journal::Seq;
use oxrdf::{Dataset, GraphName, Literal, NamedNode, Quad, Term};
use spareval::{QueryEvaluator, QueryResults, QueryableDataset};
use spargebra::SparqlParser;

use super::super::{Answer, Ended, QueryOptions};
use super::IndexedRead;
use crate::dataset::{DerivedFact, DerivedKey, DerivedSupport, IndexedDataset, View};

/// Numbers of quads answer these.
const QUERIES: [&str; 12] = [
    "SELECT (COUNT(*) AS ?n) { ?s ?p ?o }",
    "SELECT (COUNT(*) AS ?n) { ?s :p0 ?o }",
    "SELECT (COUNT(*) AS ?n) { ?s :none ?o }",
    "SELECT (COUNT(*) AS ?n) (COUNT(DISTINCT ?g) AS ?m) { GRAPH ?g { ?s ?p ?o } }",
    "SELECT (COUNT(DISTINCT ?s) AS ?a) (COUNT(DISTINCT ?p) AS ?b) (COUNT(DISTINCT ?o) AS ?c) { ?s ?p ?o }",
    "SELECT ?p (COUNT(*) AS ?n) { ?s ?p ?o } GROUP BY ?p",
    "SELECT ?g (COUNT(*) AS ?n) { GRAPH ?g { ?s ?p ?o } } GROUP BY ?g",
    "SELECT ?o (COUNT(DISTINCT ?s) AS ?n) { ?s :p1 ?o } GROUP BY ?o ORDER BY DESC(?n) ?o LIMIT 3",
    "SELECT DISTINCT ?p { ?s ?p ?o }",
    "SELECT DISTINCT ?g { GRAPH ?g { ?s ?p ?o } }",
    "SELECT DISTINCT ?s { GRAPH :g1 { ?s :p0 ?o } }",
    "SELECT * { ?s :p0 ?t LATERAL { SELECT ?s (COUNT(*) AS ?n) { ?s ?p ?o } GROUP BY ?s } }",
];

fn node(name: String) -> NamedNode {
    NamedNode::new(format!("http://e/{name}")).unwrap()
}

/// Some of them are withdrawn, and some of these are held as well.
fn rows() -> impl Iterator<Item = (Quad, bool)> {
    (0..700_u32).map(|i| {
        let object: Term = match i % 7 {
            0 => Literal::from(i % 3).into(),
            _ => node(format!("n{}", i % 23)).into(),
        };
        let graph = match i % 4 {
            0 => node(format!("g{}", i % 3)).into(),
            _ => GraphName::DefaultGraph,
        };
        let (subject, predicate) = (
            node(format!("n{}", i % 31)),
            node(format!("p{}", i % 11 % 3)),
        );
        (Quad::new(subject, predicate, object, graph), i % 5 != 0)
    })
}

/// The same rows with a layer of derived ones, a few of which are asserted too.
fn derived() -> (IndexedDataset, DerivedKey) {
    let key = DerivedKey {
        rule_digest: Hash::of(b"test rule pack"),
        cursor: Seq(1),
    };
    let mut dataset = IndexedDataset::from_quads_at(rows(), key.cursor);
    let (premise, _) = rows().find(|(_, held)| *held).unwrap();
    let facts = (0..200).map(|i| {
        let ends = [i % 40, i % 9].map(|i| node(format!("n{i}")));
        let [subject, object] = ends;
        let predicate = node(format!("p{}", i % 4));
        DerivedFact {
            quad: Quad::new(subject, predicate, object, GraphName::DefaultGraph),
            support: DerivedSupport {
                method: node("rule".into()),
                premises: vec![premise.clone()],
            },
        }
    });
    let derivation = dataset.begin_derivation(key.clone()).unwrap();
    dataset.replace_derived(derivation, facts).unwrap();
    (dataset, key)
}

fn sorted(rows: impl IntoIterator<Item = Vec<Option<Term>>>) -> Vec<String> {
    let mut rows: Vec<_> = rows.into_iter().map(|row| format!("{row:?}")).collect();
    rows.sort_unstable();
    rows
}

/// The rows of a query over a plain set of quads, which are read one after the other.
fn without_index(quads: &Dataset, query: &str) -> Vec<String> {
    let query = SparqlParser::new().parse_query(query).unwrap();
    let evaluator = QueryEvaluator::new().without_optimizations();
    let Ok(QueryResults::Solutions(rows)) = evaluator.prepare(&query).execute(quads) else {
        panic!("not a SELECT")
    };
    sorted(rows.map(|row| row.unwrap().values().to_vec()))
}

fn compare<'a>(read: impl Fn() -> IndexedRead<'a>, quads: impl Iterator<Item = Quad>) {
    let quads: Dataset = quads.collect();
    let all = read().count_internal_quads(None, None, None, Some(None));
    assert!(all.is_some());
    for query in QUERIES {
        let query = format!("PREFIX : <http://e/> {query}");
        let answering = read().query(&query, QueryOptions::default()).unwrap();
        let answered = answering.finish().unwrap();
        assert_eq!(answered.ended, Ended::Complete);
        let Answer::Rows(found) = answered.answer else {
            panic!("not a SELECT")
        };
        assert_eq!(sorted(found.rows), without_index(&quads, &query), "{query}");
    }
}

#[test]
fn counts_from_the_index_change_no_answer() {
    let data = IndexedDataset::from_quads(rows());
    let (combined, key) = derived();
    for view in [View::Live, View::History] {
        compare(|| data.read(view), data.quads(view));
        // The index has the derived quads too.
        compare(|| combined.read(view), combined.quads(view));
        assert!(combined.quads(view).eq(data.quads(view)));
    }
    let layer = || combined.derived_view(&key).unwrap();
    compare(|| layer().read(), layer().quads());
    let derived = layer().quads().count() - data.quads(View::Live).count();
    assert!((1..200).contains(&derived));
}
