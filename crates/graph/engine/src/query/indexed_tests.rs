use eidetic::schema::Hash;
use muniment::journal::Seq;
use oxrdf::{Dataset, GraphName, Literal, NamedNode, Quad, Term};
use spareval::{QueryEvaluator, QueryResults, QueryableDataset};
use spargebra::SparqlParser;

use super::super::{Answer, Ended, QueryOptions};
use super::IndexedRead;
use crate::dataset::{DerivedFact, DerivedKey, DerivedSupport, IndexedDataset, View};

#[test]
fn named_graph_estimates_exclude_the_default_graph() {
    use spareval::Precision;
    let data=crate::parse_trig(
        "@prefix : <urn:> . :x :p :y . :a { :x :p :y, :z } :b { :x :p :y } :c { :x :p :y } :d { :x :p :y }", None,
    ).unwrap();
    let indexed = data.read(View::Live);
    assert_eq!(indexed.named_graph_count(), Precision::Inexact(4));
    let copy = super::super::working::WorkingCopy::new(std::sync::Arc::new(data));
    let working = super::super::working::WorkingRead(&copy);
    assert_eq!(working.named_graph_count(), Precision::Inexact(4));
    let empty = IndexedDataset::from_quads([]);
    assert_eq!(
        empty.read(View::Live).named_graph_count(),
        Precision::Absent
    );
}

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

#[test]
fn large_literal_keeps_the_unique_buffer() {
    let data = IndexedDataset::from_quads([]);
    let read = data.read(View::Live);
    let literal = Literal::from("界".repeat(100_000));
    let start = literal.value().as_ptr();
    let id = read.internalize_term(literal.into()).unwrap();
    let spareval::SolutionCell::Text(value) = read.externalize_solution_term(id).unwrap() else {
        panic!("large text should stay in its own block")
    };
    assert_eq!(value.as_ptr(), start);
    assert_eq!(value.as_str(), "界".repeat(100_000));
}

#[test]
fn large_literal_can_stop_while_copying_shared_utf8() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let data = IndexedDataset::from_quads([]);
    let checks = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&checks);
    let mut unique = data.read(View::Live);
    unique.set_cancellation_token(spareval::CancellationToken::with_check(move || {
        count.fetch_add(1, Ordering::Relaxed);
        false
    }));
    let text = "界".repeat(100_000);
    unique
        .internalize_term(Literal::from(text.clone()).into())
        .unwrap();
    // Permit the two dictionary lookups, then interrupt the extra work
    // needed only if the caller has retained a copy of the literal.
    let before = checks.swap(0, Ordering::Relaxed);
    let mut read = data.read(View::Live);
    read.limit_terms(Some(text.len() + 64));
    let term = Term::from(Literal::from(text.clone()));
    read.set_cancellation_token(spareval::CancellationToken::with_check(move || {
        checks.fetch_add(1, Ordering::Relaxed) > before
    }));
    let error = read.internalize_term(term.clone()).unwrap_err();
    assert!(matches!(error, super::TooManyTerms::Interrupted));
    assert!(error.to_string().contains("cancelled"));
    assert_eq!(read.transient.bytes.get(), 0);
    read.set_cancellation_token(spareval::CancellationToken::new());
    let id = read.internalize_term(term.clone()).unwrap();
    assert_eq!(read.internalize_term(term).unwrap(), id);
    let spareval::SolutionCell::Text(saved) = read.externalize_solution_term(id).unwrap() else {
        panic!("shared input should supply a complete block")
    };
    assert_eq!(saved.as_str(), text);
}
