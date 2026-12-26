use std::collections::BTreeSet;

use muniment::journal::Seq;
use oxrdf::{GraphName, NamedNode, Quad, Term};

use super::super::{RuleReplayContext, evaluate_replay, materialize_replay, materialize_scoped};
use super::{Closure, EvalOptions, RuleGraphScope};
use crate::dataset::{IndexedDataset, View};
use crate::rules::admit;

const CURSOR: Seq = Seq(1);

fn node(name: &str) -> NamedNode {
    NamedNode::new_unchecked(format!("urn:t:{name}"))
}

fn quad([subject, predicate, object, graph]: [&str; 4]) -> Quad {
    Quad::new(node(subject), node(predicate), node(object), node(graph))
}

fn at_a_cursor(text: &str) -> IndexedDataset {
    let data = crate::parse_trig(&format!("PREFIX : <urn:t:> {text}"), None).unwrap();
    IndexedDataset::from_quads_at(data.quads(View::Live).map(|quad| (quad, true)), CURSOR)
}

#[test]
fn what_only_a_schema_graph_holds_is_derived_in_the_target_graph() {
    let rules = admit(
        "PREFIX : <urn:t:> RULE { ?x :q ?y } WHERE { ?x :p ?y }",
        None,
    )
    .unwrap();
    let scope = RuleGraphScope {
        target: node("target").into(),
        schema: vec![node("schema").into()],
    };
    let options = EvalOptions::default();
    let mut data = at_a_cursor(
        ":target { :a :p :b . :c :p :d . :c :q :d } :schema { :a :q :b . :e :p :f } :other { :g :p :h }",
    );
    let closure = Closure::run(&data, &rules, &scope, &options, None).unwrap();
    let given = quad(["c", "q", "d", "target"]);
    let new = [["a", "q", "b", "target"], ["e", "q", "f", "target"]].map(quad);
    let found: Vec<_> = closure.quads().map(|quad| quad.to_string()).collect();
    let wanted = [&new[0], &given, &new[1]].map(ToString::to_string);
    assert_eq!(found, wanted);
    assert!(closure.holds(&given));
    for quad in new.iter().chain(&[
        quad(["a", "q", "b", "schema"]),
        quad(["g", "p", "h", "other"]),
    ]) {
        assert!(!closure.holds(quad), "{quad}");
    }

    let held: BTreeSet<_> = data
        .quads(View::Live)
        .map(|quad| quad.to_string())
        .collect();
    let key = scope.key(&rules, CURSOR);
    materialize_scoped(&mut data, key, &rules, &scope, &options).unwrap();
    let after: BTreeSet<_> = data
        .quads(View::Live)
        .map(|quad| quad.to_string())
        .collect();
    assert_eq!(after, held);
    let view = data.derived_view(&key).unwrap();
    let mut wanted = held;
    wanted.extend(new.iter().map(ToString::to_string));
    let laid: Vec<_> = view.quads().map(|quad| quad.to_string()).collect();
    assert_eq!(laid.len(), wanted.len());
    assert_eq!(laid.into_iter().collect::<BTreeSet<_>>(), wanted);
    assert_eq!(
        view.supports(&new[0])[0].premises,
        [quad(["a", "p", "b", "target"])]
    );
}

/// Pins of a journal rest on this: a run over a dataset that has conclusions already makes the same names.
#[test]
fn conclusions_that_were_laid_down_change_no_new_name() {
    let rules = "PREFIX : <urn:t:> DATA { _:x :q :c }
        RULE { [] :about ?x } WHERE { ?x :p ?y }
        RULE { ?x :ticket ?id ; :mark ?b } WHERE { ?x :p ?y SET(?id := UUID()) SET(?b := BNODE(\"n\")) }";
    let rules = admit(rules, None).unwrap();
    let context = RuleReplayContext::V1 {
        unix_seconds: 1_790_000_000,
        nanoseconds: 7,
        seed: uuid::Uuid::from_u128(11),
    };
    let mut data = at_a_cursor(":a :p :b . :c :p _:d .");
    let first = evaluate_replay(&data, &rules, &context).unwrap();
    let names = first
        .iter()
        .flat_map(|fact| [fact.quad.subject.to_string(), fact.quad.object.to_string()]);
    let new = names.filter(|name| name.starts_with("_:") && name != "_:d");
    assert_eq!(new.count(), 5);
    let key = RuleGraphScope::default().key(&rules, CURSOR);
    for _ in 0..2 {
        materialize_replay(&mut data, key, &rules, &context).unwrap();
        assert_eq!(evaluate_replay(&data, &rules, &context).unwrap(), first);
        let view = data.derived_view(&key).unwrap();
        assert_eq!(view.quads().count(), 2 + first.len());
    }
    // A name that is taken is not made again, also when the statement that has it is gone.
    let taken = first.iter().find_map(|fact| match &fact.quad.subject {
        oxrdf::NamedOrBlankNode::BlankNode(name) if fact.quad.predicate == node("about") => {
            Some(name)
        },
        _ => None,
    });
    let taken = Quad::new(
        taken.unwrap().clone(),
        node("p"),
        node("x"),
        GraphName::DefaultGraph,
    );
    let rows = data.quads(View::Live).map(|quad| (quad, true));
    let again = IndexedDataset::from_quads(rows.chain([(taken.clone(), false)]));
    let again = evaluate_replay(&again, &rules, &context).unwrap();
    assert_eq!(again.len(), first.len());
    assert!(again.iter().all(|fact| fact.quad.subject != taken.subject));
}

/// Whether the data has it from the start or an edit brings it.
#[test]
fn a_new_blank_node_is_none_of_the_data() {
    let context = RuleReplayContext::V1 {
        unix_seconds: 0,
        nanoseconds: 0,
        seed: uuid::Uuid::from_u128(5),
    };
    let options = EvalOptions::default();
    let from = Quad::new(node("a"), node("p"), node("b"), GraphName::DefaultGraph);
    for rules in [
        "DATA { :a :q _:x }",
        "RULE { ?x :q [] } WHERE { ?x :p ?y }",
        "RULE { ?x :q ?z } WHERE { ?x :p ?y SET(?z := BNODE()) }",
    ] {
        let set = admit(&format!("PREFIX : <urn:t:> {rules}"), None).unwrap();
        let start = |quads: &[&Quad], schema: &[GraphName]| {
            let data = IndexedDataset::from_quads(quads.iter().map(|&quad| (quad.clone(), true)));
            let scope = RuleGraphScope {
                target: GraphName::DefaultGraph,
                schema: schema.to_vec(),
            };
            Closure::run(&data, &set, &scope, &options, Some(&context)).unwrap()
        };
        let made = |closure: &Closure| closure.quads().next().unwrap().object;
        let first = made(&start(&[&from], &[]));
        let Term::BlankNode(name) = &first else {
            panic!("{first}")
        };
        let has_it = [
            Quad::new(name.clone(), node("r"), node("b"), GraphName::DefaultGraph),
            Quad::new(node("c"), node("r"), name.clone(), GraphName::DefaultGraph),
            Quad::new(node("c"), node("r"), node("b"), name.clone()),
        ];
        for has_it in &has_it {
            let schema = [name.clone().into()];
            let all = [&from, has_it];
            assert_ne!(made(&start(&all, &schema)), first, "{rules} {has_it}");
            if rules.starts_with("RULE") {
                let edited = start(&[], &schema).apply([], all, &options, Some(&context));
                assert_ne!(made(&edited.unwrap().0), first, "{rules} {has_it}, edited");
            }
        }
    }
}

#[test]
fn what_was_withdrawn_before_is_not_reported_again() {
    let rules = "PREFIX : <urn:t:> RULE { ?x :q ?y } WHERE { ?x :p ?y NOT { ?x :r ?y } }";
    let rules = admit(rules, None).unwrap();
    let options = EvalOptions::default();
    let [from, held, block] = ["p", "q", "r"]
        .map(|name| Quad::new(node("a"), node(name), node("b"), GraphName::DefaultGraph));
    let data = at_a_cursor(":a :p :b ; :q :b .");
    let scope = RuleGraphScope::default();
    let mut closure = Closure::run(&data, &rules, &scope, &options, None).unwrap();
    for (gone, come, removed) in [
        (Some(&held), None, None),
        (None, Some(&block), Some(&held)),
        (Some(&from), None, None),
    ] {
        let (next, changes) = closure.apply(gone, come, &options, None).unwrap();
        closure = next;
        assert_eq!(changes.added, []);
        assert_eq!(changes.removed, Vec::from_iter(removed.cloned()));
    }
}

/// So many rows are withdrawn here that the others get new numbers.
#[test]
fn after_a_large_edit_each_fact_keeps_its_proof() {
    let rules = "PREFIX : <urn:t:>
        RULE { ?x :q ?y } WHERE { ?x :p ?y } RULE { ?y :r ?x } WHERE { ?x :q ?y }";
    let rules = admit(rules, None).unwrap();
    let options = EvalOptions::default();
    let start = |quads: &[Quad]| {
        let rows = quads.iter().map(|quad| (quad.clone(), true));
        let data = IndexedDataset::from_quads_at(rows, CURSOR);
        Closure::run(&data, &rules, &RuleGraphScope::default(), &options, None).unwrap()
    };
    let all: Vec<_> = (0..1_500)
        .map(|n| {
            let (from, to) = (node(&format!("a{n}")), node(&format!("b{n}")));
            Quad::new(from, node("p"), to, GraphName::DefaultGraph)
        })
        .collect();
    let (closure, _) = start(&all)
        .apply(&all[..1_200], [], &options, None)
        .unwrap();
    let (closure, _) = closure
        .apply(&all[1_200..1_210], &all[..10], &options, None)
        .unwrap();
    let sorted = |closure: &Closure| {
        let mut facts: Vec<_> = closure.facts().collect();
        facts.sort_by_cached_key(|fact| fact.quad.to_string());
        facts
    };
    let now = [&all[..10], &all[1_210..]].concat();
    assert_eq!(sorted(&closure), sorted(&start(&now)));
}

/// Also from a rule whose conclusions have any predicate.
#[test]
fn what_loses_its_proof_takes_another_one() {
    let options = EvalOptions::default();
    let fact = Quad::new(node("a"), node("r"), node("b"), GraphName::DefaultGraph);
    for rules in [
        "RULE { ?x :r ?y } WHERE { ?p :sub :r . ?x ?p ?y }",
        "RULE { ?x ?q ?y } WHERE { ?p :sub ?q . ?x ?p ?y }",
    ] {
        let rules = admit(&format!("PREFIX : <urn:t:> {rules}"), None).unwrap();
        let data = at_a_cursor(":p :sub :r . :q :sub :r . :a :p :b ; :q :b .");
        let scope = RuleGraphScope::default();
        let mut closure = Closure::run(&data, &rules, &scope, &options, None).unwrap();
        for removed in [vec![], vec![fact.clone()]] {
            let premises = closure.facts().next().unwrap().support.premises;
            let (next, changes) = closure.apply([&premises[0]], [], &options, None).unwrap();
            closure = next;
            assert_eq!(changes.added, []);
            assert_eq!(changes.removed, removed);
        }
    }
}

/// It reads the whole IRI, and of a literal the text alone.
/// The first proof is the one that is kept, so this decides which one a person is shown.
#[test]
fn the_rarest_pattern_is_looked_up_first() {
    let data = at_a_cursor(":a1 :p :x9 . :a2 :p :x1 . :a3 :p :x5 . :b1 :q :x1 . :b2 :q :x9 .");
    for patterns in ["?a :p ?x . ?b :q ?x", "?b :q ?x . ?a :p ?x"] {
        let rules = format!("PREFIX : <urn:t:> RULE {{ :c :is :true }} WHERE {{ {patterns} }}");
        let rules = admit(&rules, None).unwrap();
        let (scope, options) = (RuleGraphScope::default(), EvalOptions::default());
        let closure = Closure::run(&data, &rules, &scope, &options, None).unwrap();
        let mut premises = closure.facts().next().unwrap().support.premises;
        premises.sort_by_key(ToString::to_string);
        let wanted = [["a2", "p", "x1"], ["b1", "q", "x1"]];
        assert!(
            premises.iter().map(|quad| quad.to_string()).eq(wanted
                .map(|[s, p, o]| Quad::new(node(s), node(p), node(o), GraphName::DefaultGraph))
                .map(|quad| quad.to_string()))
        );
    }
}

#[test]
fn a_regular_expression_reads_what_str_gives() {
    let rules = r#"PREFIX : <urn:t:>
        RULE { ?x :is :a } WHERE { ?x :p ?y FILTER(REGEX(STR(?y), "^urn:t:a$")) }"#;
    let data = at_a_cursor(
        r#":iri :p :a, :b . :text :p "urn:t:a" . :typed :p "a"^^<urn:t:>, "urn:t:"^^<a:a> ."#,
    );
    let options = EvalOptions::default();
    let scope = RuleGraphScope::default();
    let closure = Closure::run(&data, &admit(rules, None).unwrap(), &scope, &options, None);
    let mut found: Vec<_> = closure.unwrap().facts().map(|fact| fact.quad).collect();
    found.sort_by_key(ToString::to_string);
    let expected = ["iri", "text"]
        .map(|name| Quad::new(node(name), node("is"), node("a"), GraphName::DefaultGraph));
    assert_eq!(found, expected);
}

#[test]
fn a_statement_can_be_given_in_two_graphs() {
    let rules = "PREFIX : <urn:t:> RULE { ?x :q ?y } WHERE { ?x :p ?y }";
    let rules = admit(rules, None).unwrap();
    let data = at_a_cursor(":g { :a :p :b . :a :q :b } :h { :a :p :b . :a :q :b }");
    for (target, schema) in [("g", "h"), ("h", "g")] {
        let scope = RuleGraphScope {
            target: node(target).into(),
            schema: vec![node(schema).into()],
        };
        let closure = Closure::run(&data, &rules, &scope, &EvalOptions::default(), None).unwrap();
        for predicate in ["p", "q"] {
            assert!(closure.holds(&quad(["a", predicate, "b", target])));
        }
        let facts: Vec<_> = closure.facts().collect();
        assert_eq!(facts.len(), 1);
        assert_eq!(facts[0].quad, quad(["a", "q", "b", target]));
        // The first of the graphs is named
        assert_eq!(facts[0].support.premises, [quad(["a", "p", "b", "g"])]);
    }
}

#[test]
fn a_statement_stays_until_its_last_graph_withdraws_it() {
    let rules = "PREFIX : <urn:t:> RULE { ?x :q ?y } WHERE { ?x :p ?y }";
    let rules = admit(rules, None).unwrap();
    let options = EvalOptions::default();
    let [target, schema] = ["g", "h"].map(|graph| quad(["a", "p", "b", graph]));
    let scope = RuleGraphScope {
        target: target.graph_name.clone(),
        schema: vec![schema.graph_name.clone()],
    };
    let fact = quad(["a", "q", "b", "g"]);
    let data = at_a_cursor(":g { :a :p :b } :h { :a :p :b }");
    let mut closure = Closure::run(&data, &rules, &scope, &options, None).unwrap();
    for (gone, come, left) in [
        (Some(&target), None, vec![&schema]),
        (Some(&schema), None, vec![]),
        (None, Some(&schema), vec![&schema]),
        (None, Some(&target), vec![&schema, &target]),
        // What is there comes only once, and what isn't can't go.
        (None, Some(&target), vec![&schema, &target]),
        (Some(&schema), None, vec![&target]),
        (Some(&schema), None, vec![&target]),
        (None, Some(&target), vec![&target]),
        (Some(&target), None, vec![]),
    ] {
        let was_there = closure.quads().next().is_some();
        let (next, changes) = closure.apply(gone, come, &options, None).unwrap();
        closure = next;
        let kept: Vec<_> = closure
            .facts()
            .flat_map(|fact| fact.support.premises)
            .collect();
        assert!(kept.iter().eq(left.first().copied()));
        let routes = closure.routes(&fact, 9).unwrap().supports;
        assert!(
            routes
                .iter()
                .flat_map(|route| &route.premises)
                .eq(left.iter().copied())
        );
        assert_eq!(closure.holds(&target), left.contains(&&target));
        let told = |is_told: bool| Vec::from_iter(is_told.then(|| fact.clone()));
        assert_eq!(changes.added, told(!was_there && !left.is_empty()));
        assert_eq!(changes.removed, told(was_there && left.is_empty()));
    }
}
