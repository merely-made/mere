mod agreement;
mod reference;
mod vocabularies;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use oxrdf::{GraphName, NamedNode, Triple};
use oxttl::TriGParser;

use super::{Cause, Contradiction, Entailment, EntailmentOptions, Regime};
use crate::dataset::{IndexedDataset, View};
use crate::query::{CancellationToken, Ended, Limit, QueryError, QueryLimits};
use crate::values::{Datatype, Datatypes};

const PREFIXES: [(&str, &str); 4] = [
    ("rdf:", "http://www.w3.org/1999/02/22-rdf-syntax-ns#"),
    ("rdfs:", "http://www.w3.org/2000/01/rdf-schema#"),
    ("xsd:", "http://www.w3.org/2001/XMLSchema#"),
    (":", "http://example.org/"),
];

fn dataset(trig: &str) -> IndexedDataset {
    let prefixes = PREFIXES.map(|(name, iri)| format!("PREFIX {name} <{iri}>\n"));
    let text = prefixes.concat() + trig;
    let quads = TriGParser::new().for_slice(&text);
    IndexedDataset::from_quads(quads.map(|quad| (quad.expect("right TriG"), true)))
}

fn claim(turtle: &str) -> Vec<Triple> {
    let claim = dataset(turtle);
    claim.quads(View::Live).map(Triple::from).collect()
}

/// With short names, as in the tests' graphs.
fn short(text: impl ToString) -> String {
    let mut text = text.to_string();
    for (name, iri) in PREFIXES {
        while let Some(start) = text.find(&format!("<{iri}")) {
            let end = start + text[start..].find('>').expect("an IRI ends");
            text.remove(end);
            text.replace_range(start..start + 1 + iri.len(), name);
        }
    }
    text
}

/// The cause and the statements of a contradiction, each on a line of its own.
fn told(contradiction: &Contradiction) -> String {
    let cause = match &contradiction.cause {
        Cause::IllTyped(literal) => format!("{literal} is nothing"),
        Cause::NotOfDatatype { literal, datatype } => format!("{literal} is no {}", datatype.iri()),
        Cause::NothingInCommon { thing, datatypes } => {
            let datatypes = datatypes.iter().map(|datatype| datatype.iri().to_string());
            format!("{thing} is {}", Vec::from_iter(datatypes).join(" and "))
        },
    };
    let statements = contradiction.statements.iter();
    let mut statements: Vec<_> = statements.map(|quad| short(quad) + " .").collect();
    statements.sort_unstable();
    statements.insert(0, short(cause));
    statements.join("\n")
}

fn contradictions(trig: &str, options: &EntailmentOptions) -> Vec<String> {
    let dataset = dataset(trig);
    let answer = dataset.read(View::Live).contradictions(options);
    let answer = answer.expect("a right question");
    assert_eq!(answer.ended, Ended::Complete);
    answer.found.iter().map(told).collect()
}

fn under(regime: Regime) -> EntailmentOptions {
    EntailmentOptions {
        regime,
        ..EntailmentOptions::default()
    }
}

/// Each block of `expected` is a cause and its statements.
#[track_caller]
fn finds(trig: &str, expected: &str) {
    let trimmed = expected.lines().map(str::trim);
    let expected = Vec::from_iter(trimmed).join("\n");
    let expected = expected
        .trim()
        .split("\n\n")
        .filter(|block| !block.is_empty());
    let expected: Vec<_> = expected.collect();
    assert_eq!(
        contradictions(trig, &EntailmentOptions::default()),
        expected
    );
}

fn entails(trig: &str, wanted: &str, options: &EntailmentOptions) -> Entailment {
    let dataset = dataset(trig);
    let answer = dataset.read(View::Live).entails(claim(wanted), options);
    answer.expect("a right question")
}

#[track_caller]
fn follows(trig: &str, wanted: &str) {
    let answer = entails(trig, wanted, &EntailmentOptions::default());
    assert_eq!(answer, Entailment::Follows);
}

#[track_caller]
fn does_not_follow(trig: &str, wanted: &str) {
    let answer = entails(trig, wanted, &EntailmentOptions::default());
    assert_eq!(answer, Entailment::NotDerived);
}

#[test]
fn a_literal_can_stand_for_nothing() {
    finds(
        r#":anna :age "old"^^xsd:integer . :ben :says <<( :anna :age "old"^^xsd:integer )>> , "old"^^:years ."#,
        r#"
        "old"^^xsd:integer is nothing
        :anna :age "old"^^xsd:integer .

        "old"^^xsd:integer is nothing
        :ben :says <<( :anna :age "old"^^xsd:integer )>> .
        "#,
    );
}

#[test]
fn a_literal_can_have_the_wrong_datatype() {
    finds(
        r#":age rdfs:range xsd:byte . :anna :age 7 , 7.0 , "8"^^xsd:long , 200 , "old" . :ben :age "old" ."#,
        r#"
        "200"^^xsd:integer is no xsd:byte
        :age rdfs:range xsd:byte .
        :anna :age "200"^^xsd:integer .

        "old" is no xsd:byte
        :age rdfs:range xsd:byte .
        :anna :age "old" .

        "old" is no xsd:byte
        :age rdfs:range xsd:byte .
        :ben :age "old" .
        "#,
    );
}

/// It is told as wrong once, also if it is right for another property.
#[test]
fn a_literal_can_be_right_for_one_property_only() {
    finds(
        "
        :p rdfs:range xsd:integer . :q rdfs:range xsd:string .
        :a :p 5 , _:one ; :q 5 , _:other .
        ",
        r#"
        "5"^^xsd:integer is no xsd:string
        :a :q "5"^^xsd:integer .
        :q rdfs:range xsd:string .
        "#,
    );
}

#[test]
fn the_reasons_are_all_there() {
    finds(
        r#"
        :Age rdfs:subClassOf xsd:integer . :age rdfs:range :Age . :years rdfs:subPropertyOf :age .
        :anna :years "old" ; :name "Anna" . :Old rdfs:subClassOf :Age .
        "#,
        r#"
        "old" is no xsd:integer
        :Age rdfs:subClassOf xsd:integer .
        :age rdfs:range :Age .
        :anna :years "old" .
        :years rdfs:subPropertyOf :age .
        "#,
    );
}

#[test]
fn a_thing_can_be_in_datatypes_with_nothing_in_common() {
    finds(
        "
        :length rdfs:range xsd:decimal . :width rdfs:range xsd:integer . :name rdfs:range xsd:string .
        :a :length _:one ; :width _:one ; :width _:other . :b :name _:one .
        ",
        "
        _:one is xsd:string and xsd:integer
        :a :width _:one .
        :b :name _:one .
        :name rdfs:range xsd:string .
        :width rdfs:range xsd:integer .
        ",
    );
    finds(
        ":width rdfs:domain xsd:integer . :name rdfs:domain xsd:string . :a :width :b ; :name :c .",
        "
        :a is xsd:string and xsd:integer
        :a :name :c .
        :a :width :b .
        :name rdfs:domain xsd:string .
        :width rdfs:domain xsd:integer .
        ",
    );
}

#[test]
fn a_wrong_vocabulary_is_told_once() {
    finds(
        ":a :p 1 . :b :p 2 , 3 . xsd:integer rdfs:subClassOf xsd:string .",
        r#"
        "0"^^xsd:integer is no xsd:string
        xsd:integer rdfs:subClassOf xsd:string .
        "#,
    );
    finds(
        ":Age rdfs:subClassOf xsd:integer , :Text . :Text rdfs:subClassOf xsd:string . :a a :Age .
            :b a :Text ; :p _:x .",
        "
        :a is xsd:string and xsd:integer
        :Age rdfs:subClassOf :Text .
        :Age rdfs:subClassOf xsd:integer .
        :Text rdfs:subClassOf xsd:string .
        :a rdf:type :Age .
        ",
    );
    // What is also wrong without it is told too.
    finds(
        "xsd:integer rdfs:subClassOf xsd:string . :a a xsd:integer , xsd:string .",
        r#"
        "0"^^xsd:integer is no xsd:string
        xsd:integer rdfs:subClassOf xsd:string .

        :a is xsd:string and xsd:integer
        :a rdf:type xsd:integer .
        :a rdf:type xsd:string .
        "#,
    );
    // That a text would then be a number too is not told.
    finds(
        "xsd:string rdfs:subClassOf xsd:time . xsd:time rdfs:subClassOf xsd:integer .",
        r#"
        "a"^^xsd:language is no xsd:time
        xsd:string rdfs:subClassOf xsd:time .

        "00:00:00"^^xsd:time is no xsd:integer
        xsd:time rdfs:subClassOf xsd:integer .
        "#,
    );
}

#[test]
fn equal_triple_terms_are_one_thing() {
    finds(
        "
        :p rdfs:range xsd:integer . :q rdfs:range xsd:string .
        :a :p <<( :s :r 1 )>> . :b :q <<( :s :r 01 )>> . :c :q <<( :s :r 2 )>> .
        ",
        r#"
        <<( :s :r "1"^^xsd:integer )>> is xsd:string and xsd:integer
        :a :p <<( :s :r "1"^^xsd:integer )>> .
        :b :q <<( :s :r "01"^^xsd:integer )>> .
        :p rdfs:range xsd:integer .
        :q rdfs:range xsd:string .
        "#,
    );
}

#[test]
fn a_number_that_is_too_large_to_hold_is_still_a_number() {
    let large = "9".repeat(60);
    finds(&format!(":p rdfs:range xsd:decimal . :a :p {large} ."), "");
    let found = format!(
        r#"
        "{large}"^^xsd:integer is no xsd:string
        :a :p "{large}"^^xsd:integer .
        :p rdfs:range xsd:string .
        "#
    );
    finds(
        &format!(":p rdfs:range xsd:string . :a :p {large} ."),
        &found,
    );
}

/// Nobody can add up so many years.
#[test]
fn a_literal_whose_value_is_not_known_has_its_datatype() {
    let long = format!("\"P{}Y\"^^xsd:duration", "9".repeat(60));
    let is_there = format!(":a :p {long} .");
    follows(&is_there, ":a :p _:x . _:x a xsd:duration .");
    finds(&format!(":p rdfs:range xsd:duration . {is_there}"), "");
    finds(
        &format!(":p rdfs:range xsd:string . {is_there}"),
        &format!("{long} is xsd:string and xsd:duration\n{is_there}\n:p rdfs:range xsd:string ."),
    );
}

#[test]
fn each_regime_knows_its_own_words() {
    let graph = r#"
        :age rdfs:range xsd:integer . :a :age "old" .
        :b a xsd:integer , xsd:string .
        :c :p "x"^^xsd:integer .
    "#;
    let count = |regime| contradictions(graph, &under(regime)).len();
    assert_eq!(
        [Regime::Simple, Regime::Rdf, Regime::Rdfs].map(count),
        [1, 2, 3]
    );
}

#[test]
fn only_recognized_datatypes_count() {
    let graph = r#"
        :age rdfs:range xsd:byte . :a :age 300 , "x"^^xsd:byte , "old" .
        :p rdfs:range xsd:string . :a :p "text"@en .
    "#;
    let count = |datatypes: Datatypes| {
        let options = EntailmentOptions {
            datatypes,
            ..EntailmentOptions::default()
        };
        contradictions(graph, &options).len()
    };
    assert_eq!(count(Datatypes::ALL), 4);
    assert_eq!(count(Datatypes::NONE), 1);
    assert_eq!(count(Datatypes::NONE.with(Datatype::Byte)), 3);

    let options = EntailmentOptions {
        datatypes: Datatypes::NONE.with(Datatype::Byte),
        ..EntailmentOptions::default()
    };
    let found = contradictions("xsd:byte rdfs:subClassOf xsd:string .", &options);
    let told = "\"0\"^^xsd:byte is no xsd:string\nxsd:byte rdfs:subClassOf xsd:string .";
    assert_eq!(found, [told]);
}

#[test]
fn the_named_graphs_are_read_as_one() {
    let graph =
        r#":one { :age rdfs:range xsd:integer } :two { :a :age "old" } :three { :b :age "young" }"#;
    let name = |name| {
        GraphName::from(NamedNode::new_unchecked(format!(
            "http://example.org/{name}"
        )))
    };
    let count = |graphs: &[GraphName]| {
        let options = EntailmentOptions {
            graphs: graphs.to_vec(),
            ..EntailmentOptions::default()
        };
        contradictions(graph, &options).len()
    };
    assert_eq!(count(&[GraphName::DefaultGraph]), 0);
    assert_eq!(count(&[name("one")]), 0);
    assert_eq!(count(&[name("two"), name("one")]), 1);
    assert_eq!(
        count(&[name("two"), name("one"), name("two"), name("three")]),
        2
    );
    let options = EntailmentOptions {
        graphs: vec![name("three"), name("nowhere")],
        ..EntailmentOptions::default()
    };
    let wanted = [("", ":b :age _:x ."), ("not", ":a :age _:x .")];
    let answers = wanted.map(|(_, wanted)| entails(graph, wanted, &options));
    assert_eq!(answers, [Entailment::Follows, Entailment::NotDerived]);
}

#[test]
fn a_limit_or_a_stop_is_told() {
    let graph = dataset(r#":age rdfs:range xsd:integer . :a :age "old" , "young" , "new" ."#);
    let read = graph.read(View::Live);
    let with = |limits| EntailmentOptions {
        limits,
        ..EntailmentOptions::default()
    };
    let rows = |rows| QueryLimits {
        rows: Some(rows),
        ..QueryLimits::default()
    };
    let ended = |options: &EntailmentOptions| {
        let answer = read.contradictions(options).unwrap();
        (answer.found.len(), answer.ended)
    };
    assert_eq!(ended(&with(rows(2))), (2, Ended::Limited(Limit::Rows(2))));
    assert_eq!(ended(&with(rows(3))), (3, Ended::Complete));

    let small = with(QueryLimits {
        memory: Some(10_000),
        ..QueryLimits::default()
    });
    assert_eq!(ended(&small), (0, Ended::Limited(Limit::Memory(10_000))));
    let none = claim("");
    let consistent = dataset(":a :age 5 . :age rdfs:range xsd:integer .");
    let answer = consistent.read(View::Live).entails(&none, &small);
    assert!(
        matches!(answer, Err(QueryError::Limited(Limit::Memory(_)))),
        "{answer:?}"
    );

    let stop = CancellationToken::new();
    stop.cancel();
    let stopped = EntailmentOptions {
        cancellation: Some(stop),
        ..EntailmentOptions::default()
    };
    assert_eq!(ended(&stopped), (0, Ended::Cancelled));
    let answer = consistent.read(View::Live).entails(&none, &stopped);
    assert!(matches!(answer, Err(QueryError::Cancelled)), "{answer:?}");
}

/// No part of the search takes a stop for its own end.
#[test]
fn a_stop_that_is_seen_only_once_is_enough() {
    let graph = dataset(":a :age 5 . :age rdfs:range xsd:integer .");
    let mut at = 0;
    loop {
        let checks = Arc::new(AtomicUsize::new(0));
        let counted = checks.clone();
        let token =
            CancellationToken::with_check(move || counted.fetch_add(1, Ordering::Relaxed) == at);
        let options = EntailmentOptions {
            cancellation: Some(token),
            ..EntailmentOptions::default()
        };
        let read = graph.read(View::Live);
        let answer = read.entails(claim("_:x :age _:y ."), &options);
        if checks.load(Ordering::Relaxed) <= at {
            assert_eq!(answer, Ok(Entailment::Follows));
            break;
        }
        assert_eq!(answer, Err(QueryError::Cancelled), "stopped at {at}");
        at += 1 + at / 30;
    }
}

#[test]
fn a_graph_that_contradicts_itself_says_nothing() {
    let graph = r#":age rdfs:range xsd:integer . :a :age "old" ."#;
    let answer = entails(graph, ":a :age _:x .", &EntailmentOptions::default());
    let Entailment::Contradiction(contradiction) = answer else {
        panic!("{answer:?}");
    };
    assert_eq!(contradiction.statements.len(), 2);
}

#[test]
fn a_blank_node_stands_for_anything() {
    let graph = ":a :p :b , 5 . :c :q 5.0 . _:x :p <<( :a :p :b )>> .";
    follows(graph, "_:x :p _:y . _:z :q _:y .");
    follows(graph, "_:x :p <<( _:y :p _:z )>> . _:y :p _:z .");
    follows(graph, ":a :p 05 , _:x . :c :q 5 .");
    does_not_follow(graph, "_:x :p _:y ; :q _:y .");
    does_not_follow(graph, "_:x :p _:y . _:y :q _:z .");
    does_not_follow(graph, "_:x :p <<( _:y :p _:y )>> .");
    does_not_follow(graph, ":a :p 5.5 .");
    does_not_follow(graph, ":a :p \"5\" .");
    does_not_follow(graph, ":a :p <<( :a :p :b )>> .");
}

/// Such a claim is false, whatever the graph says of all things.
#[test]
fn a_claim_can_have_a_part_that_stands_for_nothing() {
    let graph = "rdfs:Resource rdfs:subClassOf rdfs:Class .";
    follows(graph, "_:x rdfs:subClassOf 5 .");
    does_not_follow(graph, r#"_:x rdfs:subClassOf "old"^^xsd:integer ."#);
    // Nothing says that :b is a property.
    does_not_follow(graph, "_:x rdfs:subClassOf <<( :a :b :c )>> .");
}

/// The specification's examples of what its rules cannot find as long as each result has to be an RDF statement.
#[test]
fn what_follows_can_go_through_statements_that_nobody_can_write() {
    follows(
        r#":a :p "string" . :b :q "string" ."#,
        ":a :p _:b . :b :q _:b . _:b a xsd:string .",
    );
    follows(
        ":a rdfs:subPropertyOf _:b . _:b rdfs:domain :c . :d :a :e .",
        ":d a :c .",
    );
    follows(
        ":r rdf:reifies <<( :a :b <<( :c :d 1 )>> )>> .",
        "_:x rdf:reifies _:t . _:t a rdfs:Proposition . :b a rdf:Property . :d a rdf:Property .",
    );
    follows(
        ":a :p <<( :b :q :c )>> . rdfs:Resource rdfs:subClassOf :C .",
        ":a :p _:t . _:t a rdfs:Proposition . _:s a :C . _:o a :C . :a :p <<( _:s :q _:o )>> .",
    );
}

#[test]
fn some_statements_are_always_true() {
    follows(
        "",
        "
        rdf:type a rdf:Property ; rdfs:range rdfs:Class . rdf:_7 a rdfs:ContainerMembershipProperty .
        xsd:byte a rdfs:Datatype ; rdfs:subClassOf rdfs:Literal . _:p a rdfs:Proposition .
        _:x a xsd:byte , xsd:unsignedByte . :unseen a rdfs:Resource . rdfs:Proposition rdfs:subClassOf rdfs:Resource .
        rdf:reifies rdfs:domain rdfs:Resource ; rdfs:range rdfs:Proposition .
        ",
    );
    does_not_follow("", "xsd:byte rdfs:subClassOf xsd:integer .");
    does_not_follow("", "_:x a xsd:byte , xsd:string .");
    does_not_follow("", ":unseen a rdfs:Class .");
    does_not_follow("", "rdf:_0 a rdf:Property .");
    let answer = entails("", "rdf:type a rdf:Property .", &under(Regime::Simple));
    assert_eq!(answer, Entailment::NotDerived);
}

#[test]
fn rdf_alone_knows_properties_and_datatypes() {
    for (graph, wanted, answer) in [
        (
            "",
            "rdf:type a rdf:Property . rdf:_7 a rdf:Property .",
            Entailment::Follows,
        ),
        ("", "_:x a xsd:byte , xsd:integer .", Entailment::Follows),
        (
            ":a :p :b ; a xsd:byte .",
            ":p a rdf:Property . :a a xsd:integer .",
            Entailment::Follows,
        ),
        ("", "rdf:_0 a rdf:Property .", Entailment::NotDerived),
        ("", "rdf:_07 a rdf:Property .", Entailment::NotDerived),
        (":a a :b .", ":a a rdfs:Resource .", Entailment::NotDerived),
    ] {
        assert_eq!(
            entails(graph, wanted, &under(Regime::Rdf)),
            answer,
            "{wanted}"
        );
    }
}

/// These two are defined in W3C's manifest, but missing from the list of its tests.
#[test]
fn w3c_tests_that_no_manifest_lists() {
    let datatypes = Datatypes::NONE
        .with(Datatype::Integer)
        .with(Datatype::String);
    let options = EntailmentOptions {
        datatypes,
        ..EntailmentOptions::default()
    };
    assert_eq!(
        contradictions("xsd:integer rdfs:subClassOf xsd:string .", &options).len(),
        1
    );
    let options = EntailmentOptions {
        regime: Regime::Rdf,
        datatypes: Datatypes::NONE.with(Datatype::Int),
        ..EntailmentOptions::default()
    };
    assert_eq!(
        contradictions(r#":foo :bar " 3 "^^xsd:int ."#, &options).len(),
        1
    );
}

/// As the module's documentation says.
#[test]
fn the_values_of_a_datatype_are_not_tried_one_by_one() {
    does_not_follow(":a :p true , false . :v a xsd:boolean .", ":a :p :v .");
}
