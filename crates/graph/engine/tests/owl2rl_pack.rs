#![cfg(feature = "query")]

use std::collections::BTreeSet;

use mere::dataset::{DerivedFact, IndexedDataset, View};
use mere::profile::load::Limits;
use mere::profile::load_local_rule_shape_selection;
use mere::profile::owl2rl::{OWL2_RL_PACK_ID, OWL2_RL_RULE_SET, VIOLATES};
use mere::rules::{Closure, EvalOptions, RuleGraphScope, ValidatedRuleSet, WORKING};

mod owl2rl_cases;

const LENS: &str = include_str!("fixtures/rdfs-lens.toml");
const RULES: &str = include_str!("../src/profile/owl2rl/rules.srl");
pub const PREFIXES: &str = r#"
    @prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
    @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
    @prefix owl: <http://www.w3.org/2002/07/owl#> .
    @prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
    @prefix o: <https://mere.computer/packs/owl2-rl#> .
    @prefix : <urn:t:> .
"#;

fn owl_rules() -> ValidatedRuleSet {
    let source = LENS
        .replace("rdfs = true", "rdfs = false")
        .replace("owl2-rl = false", "owl2-rl = true");
    let bytes = eidetic::pack::compile_authored(&source).unwrap().1;
    let mut selected = load_local_rule_shape_selection(&bytes, &Limits::default()).unwrap();
    assert_eq!(selected.rules.len(), 1);
    assert_eq!(selected.rules[0].iri, OWL2_RL_RULE_SET);
    assert_eq!(selected.rules[0].declaring_pin.id, OWL2_RL_PACK_ID);
    selected.rules.pop().unwrap().set
}

fn read(text: &str) -> IndexedDataset {
    mere::parse_turtle(&format!("{PREFIXES}{text}"), None)
        .unwrap_or_else(|error| panic!("{error}: {text}"))
}

fn closure(text: &str, rules: &ValidatedRuleSet) -> Vec<DerivedFact> {
    mere::rules::evaluate(&read(text), rules).unwrap()
}

#[test]
fn the_embedded_digest_matches_the_authored_rules() {
    let set = mere::rules::admit(RULES, Some(OWL2_RL_RULE_SET)).unwrap();
    println!("{:02x?}", set.digest().0.to_multihash_bytes());
    assert_eq!(set, owl_rules());
}

#[test]
fn each_rule_draws_its_conclusion_and_not_without_its_premise() {
    let rules = owl_rules();
    let mut exercised = BTreeSet::new();
    let mut failures = Vec::new();
    for case in owl2rl_cases::CASES {
        let method = format!("{OWL2_RL_PACK_ID}#{}", case.rule);
        let input = read(&format!("{} {}", case.given, case.trigger));
        let scope = RuleGraphScope::default();
        let ways = Closure::run(&input, &rules, &scope, &EvalOptions::default(), None).unwrap();
        let facts: Vec<_> = ways.facts().collect();
        let control = closure(case.given, &rules);
        let wanted: Vec<_> = read(case.concludes).quads(View::Live).collect();
        assert!(!wanted.is_empty(), "{}", case.rule);
        for quad in wanted {
            let routes = ways.routes(&quad, usize::MAX).unwrap().supports;
            let by_rule = routes.iter().any(|way| way.method.as_str() == method);
            if !by_rule {
                failures.push(format!("{} missed {quad}", case.rule));
            }
            if control.iter().any(|fact| fact.quad == quad) {
                failures.push(format!("{} control held {quad}", case.rule));
            }
        }
        for fact in &facts {
            if fact.quad.to_string().contains(WORKING) {
                failures.push(format!("{} leaked {}", case.rule, fact.quad));
            }
        }
        exercised.insert(case.rule);
    }
    let authored: BTreeSet<_> = RULES
        .lines()
        .filter_map(|line| line.strip_prefix("RULE o:"))
        .map(|line| line.split(' ').next().unwrap())
        .filter(|name| !name.starts_with("list-"))
        .filter(|name| !name.ends_with("-last") && !name.ends_with("-step"))
        .collect();
    let missing: Vec<_> = authored.difference(&exercised).collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(missing.is_empty(), "rules without a case: {missing:?}");
}

#[test]
fn consistent_data_reports_no_violation() {
    let facts = closure(
        r#"
        :Person a owl:Class ; owl:disjointWith :Rock ; rdfs:subClassOf [
            a owl:Restriction ; owl:onProperty :age ;
            owl:maxCardinality "1"^^xsd:nonNegativeInteger ] .
        :ann a :Person ; :age 41 , "41"^^xsd:integer , "41.0"^^xsd:decimal ;
            :big "99999999999999999999999999"^^xsd:integer ;
            :max "18446744073709551615"^^xsd:unsignedLong ;
            :when "2026-12-21T10:00:00Z"^^xsd:dateTimeStamp ;
            :small "-128"^^xsd:byte ; :flag true ; :ratio "1.5E3"^^xsd:double ;
            :unknown "whatever"^^<urn:t:datatype> .
        :all a owl:AllDifferent ; owl:distinctMembers ( :ann :bob :cat ) .
        "#,
        &owl_rules(),
    );
    let found: Vec<_> = facts
        .iter()
        .filter(|fact| fact.quad.predicate.as_str() == VIOLATES)
        .collect();
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn held_working_triples_cannot_feed_the_list_rules() {
    let forged = format!(
        ":C owl:intersectionOf :list . :list rdf:first :A ; rdf:rest rdf:nil . \
         :list <{WORKING}all> :intruder ."
    );
    let facts = closure(&forged, &owl_rules());
    assert!(
        !facts
            .iter()
            .any(|fact| fact.quad.subject.to_string() == "<urn:t:intruder>")
    );
}

#[test]
#[ignore = "a timing probe"]
fn closure_cost_grows_with_the_instance_count() {
    let rules = owl_rules();
    for count in [100, 200, 400, 800] {
        let mut text = String::from(
            ":Dog rdfs:subClassOf :Mammal . :Mammal rdfs:subClassOf :Animal . \
             :owns rdfs:domain :Person ; rdfs:range :Dog . :ownedBy owl:inverseOf :owns . \
             :chip a owl:InverseFunctionalProperty . \
             :uncle owl:propertyChainAxiom ( :parent :brother ) .",
        );
        for i in 0..count {
            text.push_str(&format!(
                ":p{i} :owns :d{i} . :d{i} :chip \"{i}\" . :p{i} :parent :p{} .",
                i / 2
            ));
            if i % 50 == 0 {
                text.push_str(&format!(":p{i} :brother :b{i} . :e{i} :chip \"{i}\" ."));
            }
        }
        let started = std::time::Instant::now();
        let facts = closure(&text, &rules);
        println!(
            "{count} instances: {} supports, {:?}",
            facts.len(),
            started.elapsed()
        );
    }
}
#[test]
fn rule_filters_compare_literals_by_value() {
    let set = mere::rules::admit(
        "RULE { ?x <urn:t:same> ?a } WHERE { ?x <urn:t:p> ?a . ?x <urn:t:q> ?b . FILTER(?a = ?b) }",
        None,
    )
    .unwrap();
    for (left, right, equal) in [
        ("41", "\"41.0\"^^xsd:decimal", true),
        ("41", "42", false),
        ("\"a\"", "\"a\"@en", false),
        (":i", ":i", true),
        (":i", ":j", false),
        (":i", "41", false),
    ] {
        let facts = closure(&format!(":x :p {left} ; :q {right} ."), &set);
        assert_eq!(facts.len(), usize::from(equal), "{left} = {right}");
    }
}
