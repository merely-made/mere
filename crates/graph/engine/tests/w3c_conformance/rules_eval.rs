use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use mere::dataset::DerivedFact;
use mere::dataset::{DerivedKey, IndexedDataset, View};
use mere::rules::{
    Closure, EvalOptions, RuleEvalError, RuleGraphScope, ValidatedRuleSet, admit, evaluate,
    materialize, materialize_with_options,
};
use muniment::journal::Seq;
use oxrdf::Quad;

use super::manifest::{Entry, file_url, walk};
use super::rdf::isomorphic;

const PIN: &str = "e79670afeeff120e9b3671f3be0913f2055f1f74";
const SUITE: &str = "shacl12-test-suite/tests/sparql-rl";

#[test]
#[ignore = "requires the pinned Data Shapes checkout (MERE_DATA_SHAPES_DIR)"]
fn sparql_rl_evaluation() {
    let checkout = std::env::var_os("MERE_DATA_SHAPES_DIR").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../../crates/data-shapes"),
        PathBuf::from,
    );
    let suite = checkout.join(SUITE);
    let pinned = Command::new("git")
        .current_dir(&checkout)
        .args(["diff", "--quiet", PIN, "--", SUITE])
        .status()
        .unwrap();
    assert!(pinned.success(), "the suite files must match {PIN}");

    let mut total_failed = 0;
    for (group, expected_count) in [("eval", 66), ("eval2", 4), ("examples", 5)] {
        let mut entries = Vec::new();
        let manifest = suite.join(group).join("manifest.ttl");
        walk(&manifest, &mut entries).unwrap();
        assert_eq!(entries.len(), expected_count, "{group} manifest coverage");
        let mut passed = 0;
        for entry in entries {
            match run_case(&entry) {
                Ok(()) => passed += 1,
                Err(error) => println!("FAIL {group} {}\n{error}", entry.id),
            }
        }
        println!("SPARQL-RL {group} {passed}/{expected_count} (suite pin {PIN})");
        total_failed += expected_count - passed;
    }
    assert_eq!(total_failed, 0, "evaluation cases failed");
}

fn run_case(entry: &Entry) -> Result<(), String> {
    if entry.kinds != ["RulesEvalTest"] || entry.rejected {
        return Err(format!(
            "unexpected manifest type or approval in {}",
            entry.manifest.display()
        ));
    }
    let rules_path = match entry.parts.get("ruleset").map(Vec::as_slice) {
        Some([file]) => file,
        _ => return Err("expected one ruleset file".into()),
    };
    let source = std::fs::read_to_string(rules_path).map_err(|error| error.to_string())?;
    let rules = admit(&source, Some(&file_url(rules_path))).map_err(|error| error.to_string())?;
    let input = match entry.parts.get("data").map(Vec::as_slice) {
        Some([data]) => read_turtle(data)?,
        None => IndexedDataset::from_quads([]),
        _ => return Err("expected at most one data file".into()),
    };
    let expected: Vec<_> = read_turtle(entry.result.as_deref().ok_or("expected a result file")?)?
        .quads(View::Live)
        .collect();
    let results = evaluate(&input, &rules).map_err(|error| error.to_string())?;
    let held: HashSet<_> = input.quads(View::Live).collect();
    let actual: Vec<_> = results
        .into_iter()
        .map(|fact| fact.quad)
        .filter(|quad| !held.contains(quad))
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    if !isomorphic(
        actual.iter().cloned().collect(),
        expected.iter().cloned().collect(),
    ) {
        let patterns: Vec<_> = rules.rules().iter().map(|rule| rule.body()).collect();
        return Err(format!("{}\nRules: {patterns:?}", diff(&expected, &actual)));
    }
    Ok(())
}

fn read_turtle(path: &Path) -> Result<IndexedDataset, String> {
    let text =
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    mere::parse_turtle(&text, Some(&file_url(path)))
        .map_err(|error| format!("{}: {error}", path.display()))
}

fn diff(expected: &[Quad], actual: &[Quad]) -> String {
    let expected: BTreeSet<_> = expected.iter().map(ToString::to_string).collect();
    let actual: BTreeSet<_> = actual.iter().map(ToString::to_string).collect();
    expected
        .difference(&actual)
        .map(|quad| format!("- {quad}"))
        .chain(actual.difference(&expected).map(|quad| format!("+ {quad}")))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Every derived fact, once for each way to derive it.
fn every_route(data: &IndexedDataset, rules: &ValidatedRuleSet) -> Vec<DerivedFact> {
    let scope = RuleGraphScope::default();
    let closure = Closure::run(data, rules, &scope, &EvalOptions::default(), None).unwrap();
    closure
        .quads()
        .flat_map(|quad| {
            let routes = closure.routes(&quad, usize::MAX).unwrap();
            assert!(routes.complete);
            routes.supports.into_iter().map(move |support| DerivedFact {
                quad: quad.clone(),
                support,
            })
        })
        .collect()
}

#[test]
fn rule_supports_are_independent_and_only_read_held_default_rows() {
    let asserted = "<urn:a> <urn:link> <urn:b>, <urn:c> . <urn:b> <urn:end> <urn:z> . <urn:c> <urn:end> <urn:z> .";
    let excluded = "<urn:a> <urn:link> <urn:d> . <urn:d> <urn:end> <urn:z> .";
    let named = "<urn:g> { <urn:a> <urn:link> <urn:e> . <urn:e> <urn:end> <urn:z> . }";
    let held = mere::parse_turtle(asserted, None).unwrap();
    let withdrawn = mere::parse_turtle(excluded, None).unwrap();
    let named = mere::parse_trig(named, None).unwrap();
    let dataset = IndexedDataset::from_quads(
        held.quads(View::Live)
            .map(|q| (q, true))
            .chain(withdrawn.quads(View::Live).map(|q| (q, false)))
            .chain(named.quads(View::Live).map(|q| (q, true))),
    );
    let rules = admit(
        "RULE { ?s <urn:reaches> ?end } WHERE { ?s <urn:link> ?mid . ?mid <urn:end> ?end }",
        None,
    )
    .unwrap();
    assert_eq!(
        evaluate(&dataset, &rules).unwrap().len(),
        1,
        "one fact, with one proof kept"
    );
    let facts = every_route(&dataset, &rules);
    assert_eq!(facts.len(), 2);
    let evidence: BTreeSet<_> = facts
        .iter()
        .map(|fact| {
            assert_eq!(fact.quad.to_string(), "<urn:a> <urn:reaches> <urn:z>");
            assert_eq!(fact.support.premises.len(), 2);
            fact.support
                .premises
                .iter()
                .find(|q| q.predicate.as_str() == "urn:link")
                .unwrap()
                .object
                .to_string()
        })
        .collect();
    assert_eq!(evidence, ["<urn:b>".into(), "<urn:c>".into()].into());
    assert!(
        !evaluate(&withdrawn, &rules).unwrap().is_empty(),
        "negative control: the withdrawn rows would support the fact if held"
    );
}

#[test]
fn rule_head_blank_nodes_recompute_from_the_same_admitted_text() {
    let source = "RULE { [] <urn:result> ?item } WHERE { [] <urn:source> ?item }";
    let dataset = mere::parse_turtle(
        "<urn:a> <urn:source> <urn:b> . <urn:c> <urn:source> <urn:b> .",
        None,
    )
    .unwrap();
    let run = || {
        let rules = admit(source, None).unwrap();
        let facts = evaluate(&dataset, &rules).unwrap();
        let mut rows: Vec<_> = facts
            .into_iter()
            .map(|fact| {
                assert_eq!(fact.support.premises.len(), 1);
                (fact.quad.to_string(), fact.support.premises[0].to_string())
            })
            .collect();
        rows.sort_unstable();
        rows
    };
    let first = run();
    assert_eq!(first.len(), 2);
    assert_ne!(first[0].0, first[1].0);
    assert_eq!(first, run());
}

#[test]
fn rules_can_keep_overlapping_reifier_evidence_separate() {
    let input = mere::parse_turtle(
        r#"
        PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
        <urn:r1> rdf:reifies <<( <urn:x> <urn:held> <urn:y> )>> ; <urn:author> <urn:a> .
        <urn:r2> rdf:reifies <<( <urn:x> <urn:held> <urn:y> )>> ; <urn:author> <urn:b> .
    "#,
        None,
    )
    .unwrap();
    let rules = admit(
        r#"
        PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
        RULE <urn:rule:attribution> { ?s <urn:derived> ?o }
        WHERE { ?r rdf:reifies <<( ?s <urn:held> ?o )>> . ?r <urn:author> ?who }
    "#,
        None,
    )
    .unwrap();
    assert_eq!(
        evaluate(&input, &rules).unwrap().len(),
        1,
        "one fact, with one proof kept"
    );
    let facts = every_route(&input, &rules);
    assert_eq!(facts.len(), 2);
    let authors: BTreeSet<_> = facts
        .iter()
        .map(|fact| {
            assert_eq!(fact.quad.to_string(), "<urn:x> <urn:derived> <urn:y>");
            assert_eq!(fact.support.method.as_str(), "urn:rule:attribution");
            let [left, right] = fact.support.premises.as_slice() else {
                panic!("reification and attribution premises")
            };
            assert_eq!(left.subject, right.subject);
            [left, right]
                .into_iter()
                .find(|quad| quad.predicate.as_str() == "urn:author")
                .unwrap()
                .object
                .to_string()
        })
        .collect();
    assert_eq!(authors, ["<urn:a>".into(), "<urn:b>".into()].into());
}

#[test]
fn refusal_preserves_the_previous_materialization() {
    let rules = admit("RULE { <urn:a> <urn:result> <urn:b> } WHERE {}", None).unwrap();
    assert!(!rules.requires_replay_context());
    let wrong_rules = admit("RULE { <urn:c> <urn:result> <urn:d> } WHERE {}", None).unwrap();
    let cursor = Seq(1);
    let key = DerivedKey {
        cursor,
        rule_digest: rules.digest().0,
    };
    let mut dataset = IndexedDataset::for_graph_at(&mere::ResourceGraph::new(), cursor);
    materialize(&mut dataset, key, &rules).unwrap();
    let previous: Vec<_> = dataset.derived_view(&key).unwrap().quads().collect();
    assert_eq!(previous.len(), 1);

    let error = materialize(&mut dataset, key, &wrong_rules).unwrap_err();
    assert!(matches!(error, RuleEvalError::DigestMismatch));
    let error = materialize_with_options(
        &mut dataset,
        key,
        &rules,
        &EvalOptions {
            max_passes_per_stratum: 1,
        },
    )
    .unwrap_err();
    assert!(matches!(
        error,
        RuleEvalError::FixedPointLimit { passes: 1, .. }
    ));
    assert_eq!(
        dataset
            .derived_view(&key)
            .unwrap()
            .quads()
            .collect::<Vec<_>>(),
        previous
    );
    assert!(dataset.quads(View::Live).next().is_none());
}

#[test]
fn scalar_evaluation_keeps_the_rule_base_and_a_single_clock_value() {
    let rules = admit(
        r#"
        BASE <https://example.test/base/>
        RULE { ?iri <urn:when> ?first . }
        WHERE {
            SET (?iri := IRI("relative"))
            SET (?first := NOW())
            FILTER(sameTerm(?first, NOW()))
        }
        RULE { <urn:marker> <urn:when> ?second . }
        WHERE { SET (?second := NOW()) }
    "#,
        None,
    )
    .unwrap();
    let facts = evaluate(&IndexedDataset::from_quads([]), &rules).unwrap();
    assert_eq!(facts.len(), 2);
    assert!(
        facts
            .iter()
            .any(|fact| fact.quad.subject.to_string() == "<https://example.test/base/relative>")
    );
    assert_eq!(facts[0].quad.object, facts[1].quad.object);
}

#[test]
fn volatile_rule_values_replay_by_context_call_and_solution() {
    use mere::rules::{RuleReplayContext, evaluate_replay, materialize_replay};
    use oxrdf::Term;

    let source = r#"
        RULE { ?s <urn:first> ?first ; <urn:second> ?second ;
                  <urn:time> ?time ; <urn:blank> ?blank ; <urn:token> ?token }
        WHERE {
            ?s <urn:input> ?o
            SET (?first := UUID())
            SET (?second := IF(true, UUID(), IRI("not an iri")))
            SET (?time := NOW())
            SET (?blank := BNODE("two words"))
            SET (?blankAgain := BNODE("two words"))
            SET (?token := STRUUID())
            FILTER(sameTerm(?blank, ?blankAgain))
            FILTER(sameTerm(BNODE("two words"), BNODE("two words")))
            FILTER(!sameTerm(BNODE(), BNODE()))
        }
    "#;
    let rules = admit(source, None).unwrap();
    assert!(rules.requires_replay_context());
    let forward = mere::parse_turtle(
        "<urn:a> <urn:input> <urn:x> . <urn:b> <urn:input> <urn:y> .",
        None,
    )
    .unwrap();
    let reverse = mere::parse_turtle(
        "<urn:b> <urn:input> <urn:y> . <urn:a> <urn:input> <urn:x> .",
        None,
    )
    .unwrap();
    let original = RuleReplayContext::capture();
    let decoded = serde_json::from_slice(&serde_json::to_vec(&original).unwrap()).unwrap();
    assert_eq!(original, decoded);
    let fixed_clock = RuleReplayContext::V1 {
        unix_seconds: 0,
        nanoseconds: 123,
        seed: uuid::Uuid::nil(),
    };
    let at_epoch = evaluate_replay(&forward, &rules, &fixed_clock).unwrap();
    assert!(at_epoch.iter().any(|fact| matches!(&fact.quad.object, Term::Literal(time)
        if fact.quad.predicate.as_str() == "urn:time" && time.value() == "1970-01-01T00:00:00.000000123Z")));
    let rows = |facts: Vec<DerivedFact>| {
        facts
            .into_iter()
            .map(|fact| fact.quad)
            .collect::<HashSet<_>>()
    };
    let first = rows(evaluate_replay(&forward, &rules, &original).unwrap());
    let admitted_again = admit(source, None).unwrap();
    assert_eq!(
        first,
        rows(evaluate_replay(&reverse, &admitted_again, &decoded).unwrap())
    );
    assert_eq!(first.len(), 10);
    let identifiers: HashSet<_> = first
        .iter()
        .filter(|quad| matches!(quad.predicate.as_str(), "urn:first" | "urn:second"))
        .map(|quad| quad.object.clone())
        .collect();
    assert_eq!(identifiers.len(), 4);
    assert!(
        identifiers.iter().all(
            |term| matches!(term, Term::NamedNode(iri) if iri.as_str().starts_with("urn:uuid:"))
        )
    );
    let tokens: HashSet<_> = first
        .iter()
        .filter(|quad| quad.predicate.as_str() == "urn:token")
        .map(|quad| quad.object.clone())
        .collect();
    assert_eq!(tokens.len(), 2);
    assert!(tokens.iter().all(
        |term| matches!(term, Term::Literal(token) if uuid::Uuid::parse_str(token.value()).is_ok())
    ));
    assert_eq!(
        first
            .iter()
            .filter(|quad| quad.predicate.as_str() == "urn:blank")
            .map(|quad| &quad.object)
            .collect::<HashSet<_>>()
            .len(),
        2
    );
    assert_eq!(
        first
            .iter()
            .filter(|quad| quad.predicate.as_str() == "urn:time")
            .map(|quad| &quad.object)
            .collect::<HashSet<_>>()
            .len(),
        1
    );
    let fresh = rows(evaluate_replay(&forward, &rules, &RuleReplayContext::capture()).unwrap());
    assert!(fresh.iter().all(|quad| !identifiers.contains(&quad.object)));
    assert_ne!(
        rows(evaluate(&forward, &rules).unwrap()),
        rows(evaluate(&forward, &rules).unwrap())
    );

    let other = admit(
        &format!("{source}\nDATA {{ <urn:other> <urn:data> true }}"),
        None,
    )
    .unwrap();
    assert!(
        evaluate_replay(&forward, &other, &original)
            .unwrap()
            .iter()
            .all(|fact| !identifiers.contains(&fact.quad.object))
    );

    let cursor = Seq(2);
    let mut pinned = IndexedDataset::for_graph_at(&mere::ResourceGraph::new(), cursor);
    let key = DerivedKey {
        cursor,
        rule_digest: rules.digest().0,
    };
    assert!(matches!(
        materialize(&mut pinned, key, &rules),
        Err(RuleEvalError::MissingReplayContext)
    ));
    assert!(pinned.derived_view(&key).is_err());
    materialize_replay(&mut pinned, key, &rules, &original).unwrap();
    let invalid = RuleReplayContext::V1 {
        unix_seconds: 1,
        nanoseconds: 1_000_000_000,
        seed: uuid::Uuid::nil(),
    };
    assert!(matches!(
        materialize_replay(&mut pinned, key, &rules, &invalid),
        Err(RuleEvalError::InvalidReplayTime)
    ));
    assert!(pinned.derived_view(&key).is_ok());
    assert!(serde_json::from_str::<RuleReplayContext>(r#"{"version":"2"}"#).is_err());
}

#[test]
fn replay_keeps_duplicate_path_occurrences_distinct_and_recursion_finite() {
    use mere::rules::{RuleReplayContext, evaluate_replay};
    let source = r#"
        RULE { ?s <urn:connected> ?o }
        WHERE {
            ?s <urn:connected> ?mid . ?mid <urn:connected> ?o .
            FILTER(isIRI(UUID()))
        }
        RULE { ?s <urn:ticket> ?id }
        WHERE { ?s <urn:first>/<urn:second> <urn:z> SET (?id := UUID()) }
    "#;
    let data = r#"
        <urn:a> <urn:connected> <urn:b> ; <urn:first> <urn:m1>, <urn:m2> .
        <urn:b> <urn:connected> <urn:c> .
        <urn:m1> <urn:second> <urn:z> .
        <urn:m2> <urn:second> <urn:z> .
    "#;
    let dataset = mere::parse_turtle(data, None).unwrap();
    let context = RuleReplayContext::capture();
    let run = || {
        let rules = admit(source, None).unwrap();
        let facts = evaluate_replay(&dataset, &rules, &context).unwrap();
        facts
            .into_iter()
            .map(|fact| (fact.quad, fact.support.premises))
            .collect::<HashSet<_>>()
    };
    let first = run();
    assert_eq!(first, run());
    let tickets: HashSet<_> = first
        .iter()
        .filter(|(quad, _)| quad.predicate.as_str() == "urn:ticket")
        .map(|(quad, _)| &quad.object)
        .collect();
    assert_eq!(tickets.len(), 2);
    assert!(
        first
            .iter()
            .any(|(quad, _)| quad.to_string() == "<urn:a> <urn:connected> <urn:c>")
    );
}
