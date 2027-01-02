//! The evaluator against the one it replaced, on random graphs and on graphs made to be awkward.
#![cfg(feature = "query")]

mod rule_reference;

use std::collections::{BTreeMap, BTreeSet, HashSet};

use mere::dataset::{DerivedFact, DerivedSupport, IndexedDataset, View};
use mere::profile::load::Limits;
use mere::profile::load_local_rule_shape_selection;
use mere::rules::{
    Closure, EvalOptions, RuleGraphScope, RuleReplayContext, ValidatedRuleSet, admit,
};
use oxrdf::{GraphName, NamedNode, Quad, Term};
use proptest::prelude::*;

const LENS: &str = include_str!("fixtures/rdfs-lens.toml");
const EVERY_ROUTE: usize = usize::MAX;

/// A method and its held premises, in text so that order does not matter.
type Proof = (String, BTreeSet<String>);

fn proof(support: &DerivedSupport) -> Proof {
    (
        support.method.to_string(),
        support.premises.iter().map(ToString::to_string).collect(),
    )
}

fn by_fact(facts: &[DerivedFact]) -> BTreeMap<String, BTreeSet<Proof>> {
    let mut found = BTreeMap::<_, BTreeSet<_>>::new();
    for fact in facts {
        found
            .entry(fact.quad.to_string())
            .or_default()
            .insert(proof(&fact.support));
    }
    found
}

/// The facts are the same, the routes found on request are the reference's, and the kept proof
/// contains one of them.
fn agree(
    dataset: &IndexedDataset,
    rules: &ValidatedRuleSet,
    scope: &RuleGraphScope,
) -> Result<usize, String> {
    let options = EvalOptions::default();
    let context = RuleReplayContext::V1 {
        unix_seconds: 1_790_000_000,
        nanoseconds: 7,
        seed: uuid::Uuid::from_u128(11),
    };
    let expected = rule_reference::evaluate(dataset, rules, scope, &options, Some(&context))
        .map_err(|error| error.to_string())?;
    let closure = Closure::run(dataset, rules, scope, &options, Some(&context))
        .map_err(|error| error.to_string())?;
    let expected = by_fact(&expected);
    let kept: Vec<_> = closure.facts().collect();
    let names: BTreeSet<_> = kept.iter().map(|fact| fact.quad.to_string()).collect();
    if names.len() != kept.len() {
        return Err("a fact is listed twice".into());
    }
    if !names.iter().eq(expected.keys()) {
        let known: BTreeSet<_> = expected.keys().cloned().collect();
        return Err(format!(
            "missing {:?}\nextra {:?}",
            known.difference(&names).take(8).collect::<Vec<_>>(),
            names.difference(&known).take(8).collect::<Vec<_>>(),
        ));
    }
    for fact in &kept {
        let found = every_route(&closure, &fact.quad)?;
        let wanted = &expected[&fact.quad.to_string()];
        if &found != wanted {
            return Err(format!(
                "{}\nwanted {wanted:#?}\nfound {found:#?}",
                fact.quad
            ));
        }
        stands(fact, wanted)?;
    }
    let all = dataset.quads(View::Live);
    let given: HashSet<_> = all.filter(|quad| quad.graph_name == scope.target).collect();
    let facts = kept.iter().map(|fact| fact.quad.clone());
    let mut all = dataset.quads(View::Live).chain(facts);
    if let Some(quad) = all.find(|quad| closure.holds(quad) != given.contains(quad)) {
        return Err(format!("given or derived: {quad}"));
    }
    Ok(kept.len())
}

fn every_route(closure: &Closure, quad: &Quad) -> Result<BTreeSet<Proof>, String> {
    let routes = closure
        .routes(quad, EVERY_ROUTE)
        .map_err(|error| error.to_string())?;
    if !routes.complete {
        return Err("an unlimited search left routes out".into());
    }
    Ok(routes.supports.iter().map(proof).collect())
}

/// The kept proof holds all the premises of some route by the same rule.
fn stands(fact: &DerivedFact, routes: &BTreeSet<Proof>) -> Result<(), String> {
    let (method, premises) = proof(&fact.support);
    if routes
        .iter()
        .any(|(rule, route)| *rule == method && route.is_subset(&premises))
    {
        Ok(())
    } else {
        Err(format!("the kept proof of {} is no route", fact.quad))
    }
}

/// Toggles statements a few at a time, and compares each result with a fresh run. With a named target graph some of
/// them are in the other graphs of the scope, and some outside of it.
fn edits_agree(
    start: &[(u8, u8, u8)],
    steps: &[Vec<(u8, u8, u8)>],
    names: &[&str],
    links: &[&str],
    rules: &ValidatedRuleSet,
    scope: &RuleGraphScope,
) -> Result<(), String> {
    let mut graphs = vec![scope.target.clone()];
    if scope.target != GraphName::DefaultGraph {
        graphs.extend(scope.schema.iter().cloned());
        graphs.push(GraphName::DefaultGraph);
    }
    let quads = |rows: &[(u8, u8, u8)]| {
        rows.iter()
            .map(|row| {
                let parsed = graph(&[*row], names, links);
                let mut quad = parsed.quads(View::Live).next().unwrap();
                quad.graph_name = graphs[usize::from(row.0 / 40) % graphs.len()].clone();
                quad
            })
            .collect::<HashSet<_>>()
    };
    let options = EvalOptions::default();
    let context = |step: usize| RuleReplayContext::V1 {
        unix_seconds: 1_790_000_000,
        nanoseconds: 7,
        // The clock moves at every third step only.
        seed: uuid::Uuid::from_u128(step as u128 / 3),
    };
    let run = |held: &HashSet<Quad>, step| {
        let data = IndexedDataset::from_quads(held.iter().cloned().map(|quad| (quad, true)));
        Closure::run(&data, rules, scope, &options, Some(&context(step)))
            .map_err(|error| error.to_string())
    };
    let mut held = quads(start);
    let mut closure = run(&held, 0)?;
    for (step, toggled) in (1..).zip(steps) {
        let toggled = quads(toggled);
        let removed: Vec<_> = toggled.intersection(&held).cloned().collect();
        let added: Vec<_> = toggled.difference(&held).cloned().collect();
        let mut expected: HashSet<_> = closure.quads().collect();
        let (next, changes) = closure
            .apply(&removed, &added, &options, Some(&context(step)))
            .map_err(|error| error.to_string())?;
        closure = next;
        held.retain(|quad| !removed.contains(quad));
        held.extend(added.iter().cloned());

        let fresh = run(&held, step)?;
        let told = format!("step {step}, removed {removed:?}, added {added:?}");
        for quad in &changes.removed {
            if !expected.remove(quad) {
                return Err(format!("{told}: {quad} was not there to remove"));
            }
        }
        for quad in &changes.added {
            if !expected.insert(quad.clone()) {
                return Err(format!("{told}: {quad} was there already"));
            }
        }
        let carried: HashSet<_> = closure.quads().collect();
        let wanted: HashSet<_> = fresh.quads().collect();
        if carried != wanted {
            return Err(format!(
                "{told}\nmissing {:?}\nextra {:?}",
                wanted.difference(&carried).collect::<Vec<_>>(),
                carried.difference(&wanted).collect::<Vec<_>>(),
            ));
        }
        if expected != carried {
            return Err(format!("{told}: the reported changes are not the changes"));
        }
        let given = |quad: &Quad| quad.graph_name == scope.target && held.contains(quad);
        let mut all = held.iter().chain(&carried);
        if let Some(quad) = all.find(|quad| closure.holds(quad) != given(quad)) {
            return Err(format!("{told}: given or derived: {quad}"));
        }
        // The RDFS pack derives hundreds of facts from nothing. All are compared above; the routes of
        // some of them are, a different set at each step.
        let every = if closure.quads().count() > 150 { 11 } else { 1 };
        for fact in closure.facts().skip(step % every).step_by(every) {
            let routes = every_route(&closure, &fact.quad)?;
            if routes != every_route(&fresh, &fact.quad)? {
                return Err(format!("{told}: the routes of {} differ", fact.quad));
            }
            stands(&fact, &routes).map_err(|error| format!("{told}: {error}"))?;
            if !fact.support.premises.iter().all(|quad| held.contains(quad)) {
                return Err(format!("{told}: {} rests on a withdrawn row", fact.quad));
            }
        }
    }
    Ok(())
}

fn pack(lens: &str) -> ValidatedRuleSet {
    let bytes = eidetic::pack::compile_authored(lens).unwrap().1;
    let mut selected = load_local_rule_shape_selection(&bytes, &Limits::default()).unwrap();
    selected.rules.pop().unwrap().set
}

fn rdfs() -> ValidatedRuleSet {
    pack(LENS)
}

fn owl() -> ValidatedRuleSet {
    pack(
        &LENS
            .replace("rdfs = true", "rdfs = false")
            .replace("owl2-rl = false", "owl2-rl = true"),
    )
}

const PREFIXES: &str = r#"
    @prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
    @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
    @prefix owl: <http://www.w3.org/2002/07/owl#> .
    @prefix : <urn:t:> .
"#;

/// Rules that between them use every construct the evaluator reads.
const CONSTRUCTS: &str = r#"
    PREFIX : <urn:t:>
    PREFIX w: <urn:mere:sparql-rl:working:>
    PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
    DATA { :a :p :b . _:x :q :c }
    RULE :closure { ?x :r ?z } WHERE { ?x :r ?y . ?y :r ?z }
    RULE :start { ?x :r ?y } WHERE { ?x :p ?y }
    RULE :path { ?x :via ?y } WHERE { ?x :p/^:q ?y }
    RULE :anonymous { ?x :near ?y } WHERE { ?x :p [ :q ?y ] }
    RULE :differ { ?x :apart ?y } WHERE { ?x :r ?y . FILTER(!sameTerm(?x, ?y)) ?y ?any ?x }
    RULE :text { ?x :named ?y } WHERE { ?x ?y ?z FILTER(STRENDS(STR(?z), "a") || isLiteral(?z)) }
    RULE :like { ?x :like ?y } WHERE { ?x :p ?y FILTER(isIRI(?y) && REGEX(STR(?y), "t:[ab]$")) }
    RULE :alike { ?x :alike ?y } WHERE { ?x :q ?y FILTER(REGEX(STR(?y), "[a-c]$")) }
    RULE :held { ?x :held ?y } WHERE GROUND { ?x :r ?y }
    RULE :mark { ?x w:mark ?y } WHERE { ?x :q ?y }
    RULE :unmark { ?x :marked ?y } WHERE { ?x w:mark ?y . ?y :r ?x }
    RULE :quote { ?x :says <<( ?x :q ?y )>> } WHERE { ?x :q ?y }
    RULE :unquote { ?y :said ?x } WHERE { ?z :says <<( ?x :q ?y )>> }
    RULE :absent { ?x :lonely ?y } WHERE { ?x :p ?y NOT { ?y :r ?z . ?z :r ?x } }
    RULE :after { ?x :alone true } WHERE { ?x :lonely ?y NOT { ?w :lonely ?x } }
    RULE :assign { ?x :label ?name . ?x :kept ?y }
    WHERE { ?x :r ?y SET(?name := CONCAT("n", STR(?y))) ?y :r ?w }
    RULE :blank { [] :about ?x } WHERE { ?x :lonely ?y }
"#;

const COUNTS: &str = r#"
    PREFIX : <urn:t:>
    RULE { ?x :r ?y } WHERE { ?x :p ?y }
    RULE { ?x :r ?z } WHERE { ?x :r ?y . ?y :p ?z }
    RULE { ?x :many ?n } WHERE { ?x :p ?w GROUP BY ?x { ?x :r ?y } [ ?n := COUNT(*) ] }
    RULE { :all :total ?n } WHERE { GROUP { ?x :many ?y } [ ?n := SUM(?y) ] }
"#;

const VOLATILE: &str = r#"
    PREFIX : <urn:t:>
    RULE { ?x :r ?z } WHERE { ?x :r ?y . ?y :r ?z FILTER(isIRI(UUID())) }
    RULE { ?x :r ?y } WHERE { ?x :p ?y }
    RULE { ?x :ticket ?id } WHERE { ?x :p/:q ?y SET(?id := UUID()) }
    RULE { ?x :when ?now ; :node ?b } WHERE { ?x :q ?y SET(?now := NOW()) SET(?b := BNODE("n")) }
"#;

fn graph(rows: &[(u8, u8, u8)], names: &[&str], links: &[&str]) -> IndexedDataset {
    let mut text = PREFIXES.to_owned();
    for &(subject, predicate, object) in rows {
        let name = |index: u8| names[usize::from(index) % names.len()];
        let link = links[usize::from(predicate) % links.len()];
        text.push_str(&format!("{} {link} {} .\n", name(subject), name(object)));
    }
    mere::parse_turtle(&text, None).unwrap_or_else(|error| panic!("{error}: {text}"))
}

fn check(dataset: &IndexedDataset, rules: &ValidatedRuleSet) -> Result<(), TestCaseError> {
    agree(dataset, rules, &RuleGraphScope::default())
        .map(|_| ())
        .map_err(TestCaseError::fail)
}

#[test]
fn path_intermediates_are_anonymous_in_the_replay_key() {
    let data = graph(&[(0, 0, 1), (1, 1, 2)], &THINGS, &LINKS);
    for source in [
        VOLATILE,
        "RULE { ?__mere_blank0 <urn:ticket> ?id } WHERE {
            ?__mere_blank0 <urn:t:p>/<urn:t:q> ?y SET(?id := UUID())
        }",
    ] {
        check(&data, &admit(source, None).unwrap()).unwrap();
    }
}

fn rows(most: usize) -> impl Strategy<Value = Vec<(u8, u8, u8)>> {
    prop::collection::vec((any::<u8>(), any::<u8>(), any::<u8>()), 0..most)
}

const THINGS: [&str; 5] = [":a", ":b", ":c", ":d", "_:e"];
const LINKS: [&str; 3] = [":p", ":q", ":r"];
const RDFS_THINGS: [&str; 6] = [":a", ":b", ":p", ":q", "rdfs:Class", "_:e"];
const RDFS_LINKS: [&str; 8] = [
    "rdf:type",
    "rdfs:subClassOf",
    "rdfs:subPropertyOf",
    "rdfs:domain",
    "rdfs:range",
    ":p",
    ":q",
    "rdf:_1",
];
const OWL_THINGS: [&str; 10] = [
    ":a",
    ":b",
    ":p",
    ":q",
    "owl:TransitiveProperty",
    "owl:SymmetricProperty",
    "owl:FunctionalProperty",
    "_:e",
    "_:f",
    "rdf:nil",
];
const OWL_LINKS: [&str; 14] = [
    "rdf:type",
    "rdfs:subClassOf",
    "rdfs:subPropertyOf",
    "owl:sameAs",
    "owl:inverseOf",
    "owl:equivalentClass",
    "owl:differentFrom",
    "rdfs:domain",
    ":p",
    ":q",
    "owl:intersectionOf",
    "rdf:first",
    "rdf:rest",
    "owl:disjointWith",
];

fn steps() -> impl Strategy<Value = Vec<Vec<(u8, u8, u8)>>> {
    prop::collection::vec(rows(4), 1..7)
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 96, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn every_construct_agrees(rows in rows(10)) {
        let rules = admit(CONSTRUCTS, None).unwrap();
        check(&graph(&rows, &THINGS, &LINKS), &rules)?;
    }

    #[test]
    fn counts_agree(rows in rows(8)) {
        let rules = admit(COUNTS, None).unwrap();
        check(&graph(&rows, &THINGS, &LINKS), &rules)?;
    }

    #[test]
    fn generated_values_agree(rows in rows(8)) {
        let rules = admit(VOLATILE, None).unwrap();
        check(&graph(&rows, &THINGS, &LINKS), &rules)?;
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 8, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn the_rdfs_pack_agrees(rows in rows(7)) {
        check(&graph(&rows, &RDFS_THINGS, &RDFS_LINKS), &rdfs())?;
    }

    #[test]
    fn the_owl_pack_agrees(rows in rows(8)) {
        check(&graph(&rows, &OWL_THINGS, &OWL_LINKS), &owl())?;
    }

    #[test]
    fn edits_to_the_rdfs_pack_agree(start in rows(7), steps in steps()) {
        edits_agree(&start, &steps, &RDFS_THINGS, &RDFS_LINKS, &rdfs(), &RuleGraphScope::default())
            .map_err(TestCaseError::fail)?;
    }

    #[test]
    fn edits_to_the_owl_pack_agree(start in rows(8), steps in steps()) {
        edits_agree(&start, &steps, &OWL_THINGS, &OWL_LINKS, &owl(), &RuleGraphScope::default())
            .map_err(TestCaseError::fail)?;
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 96, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn edits_to_every_construct_agree(start in rows(10), steps in steps()) {
        for source in [CONSTRUCTS, COUNTS, VOLATILE] {
            let rules = admit(source, None).unwrap();
            edits_agree(&start, &steps, &THINGS, &LINKS, &rules, &RuleGraphScope::default())
                .map_err(TestCaseError::fail)?;
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 12, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn edits_to_several_graphs_agree(start in rows(14), steps in steps()) {
        let named = |name| GraphName::NamedNode(NamedNode::new(name).unwrap());
        let scope = RuleGraphScope {
            target: named("urn:t:target"),
            schema: vec![named("urn:t:schema"), named("urn:t:more")],
        };
        for source in [CONSTRUCTS, COUNTS, VOLATILE] {
            let rules = admit(source, None).unwrap();
            edits_agree(&start, &steps, &THINGS, &LINKS, &rules, &scope)
                .map_err(TestCaseError::fail)?;
        }
    }
}

#[test]
fn several_graphs_give_a_premise_a_route_each() {
    let input = mere::parse_trig(
        r#"
        PREFIX : <urn:t:>
        :target { :a :p :b . :b :p :c }
        :schema { :a :p :b . :b :q :c }
        :other { :c :p :a }
    "#,
        None,
    )
    .unwrap();
    let named = |name| GraphName::NamedNode(NamedNode::new(name).unwrap());
    let scope = RuleGraphScope {
        target: named("urn:t:target"),
        schema: vec![named("urn:t:schema")],
    };
    let rules = admit(CONSTRUCTS, None).unwrap();
    let found = agree(&input, &rules, &scope).unwrap();
    assert!(found > 5, "{found} facts");
}

#[test]
fn a_ladder_with_many_routes_is_quick_and_says_when_it_stops_short() {
    let mut text = PREFIXES.to_owned();
    for level in 0..40 {
        for side in ["x", "y"] {
            text.push_str(&format!(
                ":n{level} :p :{side}{level} . :{side}{level} :p :n{} .\n",
                level + 1
            ));
        }
    }
    let data = mere::parse_turtle(&text, None).unwrap();
    let rules = admit(
        "PREFIX : <urn:t:> RULE { ?x :r ?y } WHERE { ?x :p ?y }
         RULE { ?x :r ?z } WHERE { ?x :r ?y . ?y :p ?z }",
        None,
    )
    .unwrap();
    let scope = RuleGraphScope::default();
    let closure = Closure::run(&data, &rules, &scope, &EvalOptions::default(), None).unwrap();
    let iri = |name: &str| NamedNode::new(format!("urn:t:{name}")).unwrap();
    let goal = |end: &str| {
        let object: Term = iri(end).into();
        Quad::new(iri("n0"), iri("r"), object, GraphName::DefaultGraph)
    };
    let kept = closure.kept(&goal("n40")).unwrap();
    assert_eq!(kept.premises.len(), 80);
    let short = closure.routes(&goal("n3"), 100).unwrap();
    assert!(short.complete);
    assert_eq!(short.supports.len(), 8);
    let long = closure.routes(&goal("n40"), 16).unwrap();
    assert!(!long.complete);
    assert!((2..=16).contains(&long.supports.len()));
    for support in &long.supports {
        assert_eq!(support.premises.len(), 80);
        assert!(
            support
                .premises
                .iter()
                .all(|premise| data.quads(View::Live).any(|held| held == *premise))
        );
    }
    assert!(closure.kept(&goal("nowhere")).is_none());
}
