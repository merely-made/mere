//! Both parts against the reference, over small random graphs that use the words of RDF Schema in odd ways.

use std::cell::Cell;
use std::fmt;

use oxrdf::{BlankNode, GraphName, NamedOrBlankNode, Term, Triple};
use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::{Index, select};
use proptest::test_runner::{RngAlgorithm, TestRng, TestRunner};

use super::super::{Entailment, EntailmentOptions, Regime};
use super::reference::{Reference, terms, words};
use crate::dataset::{IndexedDataset, View};
use crate::query::Ended;
use crate::values::{Datatype, Datatypes};

const IRIS: &str = "
:a :b :c :p :q :r :C :D rdf:type rdf:Property rdf:reifies rdf:_1 rdf:_5 rdf:nil rdf:List rdf:first
rdfs:subClassOf rdfs:subPropertyOf rdfs:domain rdfs:range rdfs:member rdfs:label rdfs:seeAlso rdfs:Resource rdfs:Class
rdfs:Datatype rdfs:Literal rdfs:Proposition rdfs:ContainerMembershipProperty
";
const SCHEMA: &str = "rdf:type rdfs:subClassOf rdfs:subPropertyOf rdfs:domain rdfs:range";
const PREDICATES: &str = "rdf:type rdf:_1 rdf:_5 rdfs:member rdf:reifies rdfs:label :p :q";
const DATATYPES: &str = "
xsd:string xsd:integer xsd:decimal xsd:byte xsd:unsignedByte xsd:boolean xsd:double rdf:langString rdf:dirLangString
";
const LITERALS: &str = r#"
"a", "a"@en, "a"@EN, "a"@en--ltr, 1, "01"^^xsd:integer, "1"^^xsd:byte, 1.0, 300, 0.5, true, "1"^^xsd:boolean,
"1"^^:unknown, "1000000000000000000000000000000000000000000"^^xsd:integer, "x"^^xsd:integer, "300"^^xsd:byte
"#;

#[derive(Clone)]
struct Graph(Vec<Triple>);

impl fmt::Debug for Graph {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut statements = self.0.iter();
        statements.try_for_each(|triple| write!(f, "\n    {triple} ."))
    }
}

fn state((subject, predicate, object): (Term, Term, Term)) -> Triple {
    let subject = match subject {
        Term::NamedNode(iri) => NamedOrBlankNode::from(iri),
        Term::BlankNode(node) => node.into(),
        _ => unreachable!("not made as a subject"),
    };
    let Term::NamedNode(predicate) = predicate else {
        unreachable!("not made as a predicate");
    };
    Triple::new(subject, predicate, object)
}

fn blank(name: &str) -> Term {
    BlankNode::new_unchecked(name.to_owned()).into()
}

#[derive(Clone, Debug)]
struct Case {
    graph: Graph,
    claim: Graph,
    /// Statements that follow, with or without their subject and their object.
    picks: Vec<(Index, bool, bool)>,
}

/// The statements are about a few things, so that they have something to do with each other.
fn cases() -> impl Strategy<Value = Case> {
    let iris = vec(select(words(IRIS)), 2..5);
    let datatypes = vec(select(words(DATATYPES)), 2..4);
    let things = vec(select(terms(LITERALS)), 0..4);
    (iris, datatypes, things).prop_flat_map(|(iris, datatypes, mut things)| {
        things.push(blank("x"));
        let iri = prop_oneof![4 => select(iris), 1 => select(datatypes.clone())];
        let node = prop_oneof![6 => iri.clone(), 1 => select(vec![blank("x"), blank("y")])];
        let word = select(words(SCHEMA));
        let predicate = prop_oneof![1 => select(words(PREDICATES)), 2 => iri.clone()];
        let plain = prop_oneof![3 => iri.clone(), 2 => select(things)];
        let triple = (node.clone(), predicate.clone(), plain.clone()).prop_map(state);
        let object = prop_oneof![9 => plain, 1 => triple.prop_map(Term::from)];
        let statement = prop_oneof![
            3 => (node.clone(), predicate, object),
            2 => (node.clone(), word.clone(), iri),
            3 => (node, word, select(datatypes)),
        ];
        let statement = statement.prop_map(state);
        let picks = vec((any::<Index>(), any::<bool>(), any::<bool>()), 1..4);
        (vec(statement.clone(), 1..15), vec(statement, 1..4), picks).prop_map(
            |(graph, claim, picks)| Case {
                graph: Graph(graph),
                claim: Graph(claim),
                picks,
            },
        )
    })
}

#[derive(Debug, Default)]
struct Counts {
    consistent: Cell<usize>,
    /// By the number of statements that each needs.
    contradictions: [Cell<usize>; 15],
    follow: Cell<usize>,
    do_not: Cell<usize>,
}

fn count(cell: &Cell<usize>, more: usize) {
    cell.set(cell.get() + more);
}

fn agree(
    regime: Regime,
    datatypes: Datatypes,
    case: &Case,
    counts: &Counts,
) -> Result<(), TestCaseError> {
    let graph = &case.graph.0;
    let quads = graph.iter().cloned();
    let quads = quads.map(|triple| (triple.in_graph(GraphName::DefaultGraph), true));
    let dataset = IndexedDataset::from_quads(quads);
    let read = dataset.read(View::Live);
    let options = EntailmentOptions {
        regime,
        datatypes,
        ..EntailmentOptions::default()
    };
    let reference = Reference::new(regime, datatypes, graph, &[]);
    let found = read.contradictions(&options).expect("no limit");
    prop_assert_eq!(found.ended, Ended::Complete);
    for contradiction in &found.found {
        count(&counts.contradictions[contradiction.statements.len()], 1);
        let statements = contradiction.statements.iter().cloned().map(Triple::from);
        let statements: Vec<_> = statements.collect();
        prop_assert!(statements.iter().all(|triple| graph.contains(triple)));
        let alone = Reference::new(regime, datatypes, &statements, &[]);
        prop_assert!(
            !alone.is_consistent(),
            "not on their own: {contradiction:?}"
        );
    }
    let is_consistent = reference.is_consistent();
    prop_assert_eq!(found.found.is_empty(), is_consistent, "{:?}", found.found);
    if !is_consistent {
        let answer = read.entails(&case.claim.0, &options).expect("no limit");
        prop_assert!(matches!(answer, Entailment::Contradiction(_)));
        return Ok(());
    }
    count(&counts.consistent, 1);
    let statements = reference.statements();
    let picked = case.picks.iter().map(|(at, subject, object)| {
        let mut picked = statements.get(at.index(statements.len().max(1))).cloned();
        if let Some(triple) = &mut picked {
            if *subject {
                triple.subject = BlankNode::new_unchecked("one").into();
            }
            if *object {
                triple.object = blank("other");
            }
        }
        picked
    });
    let picked: Vec<Vec<_>> = picked.map(Vec::from_iter).collect();
    for claim in picked.iter().chain([&case.claim.0]) {
        let expected = Reference::new(regime, datatypes, graph, claim).follows(claim);
        let answer = read.entails(claim, &options).expect("no limit");
        let expected = if expected {
            count(&counts.follow, 1);
            Entailment::Follows
        } else {
            count(&counts.do_not, 1);
            Entailment::NotDerived
        };
        prop_assert_eq!(answer, expected, "{:?}", Graph(claim.clone()));
    }
    Ok(())
}

/// The same cases in each run, and `PROPTEST_CASES` asks for more. Among them are contradictions between up to
/// `steps` statements.
fn compare(regime: Regime, datatypes: Datatypes, steps: usize) {
    let config = ProptestConfig {
        cases: ProptestConfig::default().cases / 4,
        failure_persistence: None,
        ..ProptestConfig::default()
    };
    let rng = TestRng::deterministic_rng(RngAlgorithm::ChaCha);
    let counts = Counts::default();
    let mut runner = TestRunner::new_with_rng(config, rng);
    let result = runner.run(&cases(), |case| agree(regime, datatypes, &case, &counts));
    if let Err(error) = result {
        panic!("{error}");
    }
    println!("{counts:?}");
    let kinds = [&counts.consistent, &counts.follow, &counts.do_not];
    for count in kinds.into_iter().chain(&counts.contradictions[1..=steps]) {
        assert!(count.get() > 0, "{counts:?}");
    }
}

#[test]
fn literals_alone() {
    compare(Regime::Simple, Datatypes::ALL, 1);
}

#[test]
fn rdf() {
    compare(Regime::Rdf, Datatypes::ALL, 1);
}

#[test]
fn rdf_schema() {
    compare(Regime::Rdfs, Datatypes::ALL, 3);
}

#[test]
fn rdf_schema_with_few_datatypes() {
    let few = [Datatype::Byte, Datatype::Decimal];
    compare(Regime::Rdfs, few.into_iter().collect(), 2);
}
