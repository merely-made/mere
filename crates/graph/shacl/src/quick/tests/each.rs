//! Each rule by itself over every kind of value, so that one mistake cannot hide another.

use super::random::{FOR_ALL, FOR_PROPERTIES, LITERALS, PATHS, PATTERNS, UNKNOWN, lines};
use super::*;
use oxrdf::{GraphName, Literal, Quad};

const NODES: &str = "
    :a
    :b
    :C
    :D
    _:n
    _:empty
    ()
    ( 1 )
    ( 1 2 )
    ( :a :a )
    _:two
    _:round
    <<( :a :p :b )>>
    <<( _:n :q 1 )>>
";

const KNOWN: &str = "
    :a a :C ; :q :b . :b a :D . _:n a :E ; rdfs:subClassOf :C . :D rdfs:subClassOf :C .
    _:two rdf:first 1, 2 ; rdf:rest () .
    _:round rdf:first 1 ; rdf:rest _:round .
";

/// Rules with a part that is switched off, that does not count, or that only rudof can check.
const PARTS: &str = "
    sh:nodeKind sh:BlankNode ; sh:severity sh:Debug
    sh:nodeKind sh:BlankNode {| sh:severity sh:Debug |}
    sh:nodeKind sh:BlankNode ; sh:deactivated [ shnex:exists [ shnex:pathValues :q ] ]
    sh:nodeKind sh:BlankNode {| sh:deactivated [ shnex:exists [ shnex:pathValues :q ] ] |}
    sh:property [ sh:path :q ; sh:maxCount 0 ] {| sh:deactivated [ shnex:exists [ shnex:pathValues :q ] ] |}
    sh:path :q ; sh:maxCount 0 ; sh:values 1
    sh:path :q ; sh:maxCount 0 ; sh:defaultValue 1
";

/// Of the values of `:p`.
const NESTED: &str = "
    sh:not [ sh:class :C ]
    sh:node [ sh:class :C ]
    sh:someValue [ sh:class :C ]
    sh:memberShape [ sh:class :C ]
    sh:and ( [ sh:class :C ] [ sh:nodeKind sh:BlankNode ] )
    sh:or ( [ sh:class :D ] [ sh:nodeKind sh:BlankNode ] )
    sh:xone ( [ sh:class :C ] [ sh:nodeKind sh:IRI ] )
    sh:reifierShape [ sh:class :C ]
    sh:reifierShape [ sh:class :C ] ; sh:reificationRequired true
    sh:reifierShape [ sh:class :C ] ; sh:reificationRequired false
    sh:qualifiedValueShape [ sh:class :C ] ; sh:qualifiedMinCount 1
    sh:qualifiedValueShape [ sh:class :C ] ; sh:qualifiedMinCount 2
    sh:qualifiedValueShape [ sh:class :C ] ; sh:qualifiedMaxCount 0
    sh:qualifiedValueShape [ sh:class :C ] ; sh:qualifiedMinCount 1 ; sh:qualifiedMaxCount 1
    sh:qualifiedValueShape [ sh:closed sh:ByTypes ] ; sh:qualifiedMaxCount 0
";

/// Two shapes of values that are to have nothing in common, the second of them perhaps one for rudof.
const APART: &str = "
    sh:nodeKind sh:BlankNode
    sh:class :D
    sh:nodeKind sh:Literal
    sh:closed sh:ByTypes
    sh:expression true
    sh:expression false
";

fn case(data: String, shape: String) -> Case {
    Case {
        data,
        shapes: format!(":S {shape} ."),
        selector: GraphSelector::Default,
        edition: Edition::V1_2,
        disallows: None,
        as_rdf: true,
    }
}

/// The quick check has to find what rudof finds, and leave it only what is wrong.
fn check(data: &str, shape: &str) {
    let case = case(format!("{KNOWN}{data}"), shape.to_owned());
    assert!(
        compare(&case).is_some() && settled(&case).is_some(),
        "{shape}"
    );
}

fn values() -> Vec<&'static str> {
    lines(LITERALS).chain(lines(NODES)).collect()
}

#[test]
fn a_rule_has_the_same_answer_for_every_value() {
    let data = format!(":x :p {} .", values().join(", "));
    for rule in lines(FOR_ALL).chain(lines(PATTERNS)).chain(lines(PARTS)) {
        check(&data, &format!("sh:targetObjectsOf :p ; {rule}"));
        check(&data, &format!("sh:targetObjectsOf :p ; sh:not [ {rule} ]"));
    }
}

#[test]
fn a_shape_leaves_a_node_alone_by_the_same_conditions() {
    let data = format!(":x :p {} .", values().join(", "));
    let known = lines(FOR_ALL).chain(lines(PATTERNS)).chain(lines(PARTS));
    for condition in known.chain(lines(UNKNOWN)) {
        let shape = "sh:targetObjectsOf :p ; sh:nodeKind sh:BlankNode";
        check(&data, &format!("{shape} ; sh:condition [ {condition} ]"));
    }
}

#[test]
fn a_rule_for_rudof_reaches_it_from_every_place() {
    let data = format!(":x :p {} .", values().join(", "));
    for place in [
        "sh:property [ sh:path :p ; RULE ]",
        "sh:property [ sh:path :p ; sh:property [ sh:path :q ; RULE ] ]",
        "sh:path :p ; sh:property [ sh:path :q ; RULE ]",
        "sh:path :p ; sh:node [ RULE ]",
        "sh:not [ sh:property [ sh:path :p ; RULE ] ]",
    ] {
        for rule in lines(UNKNOWN) {
            let shape = place.replace("RULE", rule);
            check(&data, &format!("sh:targetSubjectsOf :p ; {shape}"));
        }
    }
}

/// Other formats than Turtle can have such a literal.
#[test]
fn a_rule_has_the_same_answer_for_a_malformed_language() {
    let odd = Literal::new_language_tagged_literal_unchecked("one", "no tag");
    let [a, p] = ["a", "p"].map(|it| NamedNode::new_unchecked(format!("https://e.example/{it}")));
    let quad = Quad::new(a, p, odd, GraphName::DefaultGraph);
    let data = Arc::new(IndexedDataset::from_quads([(quad, true)]));
    let mut errors = 0;
    for rule in lines(FOR_ALL).chain(lines(FOR_PROPERTIES)) {
        let shape = format!("sh:path :p ; {rule}");
        for shape in [format!("sh:node [ sh:property [ {shape} ] ]"), shape] {
            let case = case(String::new(), format!("sh:targetNode :a ; {shape}"));
            errors += usize::from(compare_over(data.clone(), &case).is_none());
        }
    }
    assert!(errors > 20, "{errors}");
}

#[test]
fn a_path_leads_to_the_same_values() {
    let data =
        ":a :p :c, :b ; :q :b ; :r :b, :e . :b :p :d . :c :p :d, :a ; :q :d . :d :q :e ; :p 1 .
        :e :p :e, :f ; :r :a . :f :p :g ; :q :a ; a :C . :g :p :h .";
    let nodes = [":a", ":b", ":c", ":d", ":e", ":f", ":g", ":h", ":C", "1"];
    let targets = nodes[..9].join(", ");
    for path in lines(PATHS) {
        let path = format!("sh:targetNode {targets} ; sh:path {path} ;");
        for node in nodes {
            check(data, &format!("{path} sh:hasValue {node}"));
        }
        for count in 0..9 {
            check(data, &format!("{path} sh:minCount {count}"));
            check(data, &format!("{path} sh:maxCount {count}"));
        }
    }
}

#[test]
fn a_rule_has_the_same_answer_for_every_two_values() {
    let values = values();
    let (mut both, mut each) = (String::new(), String::new());
    for (at, one) in values.iter().enumerate() {
        for other in &values[at..] {
            both += &format!("[] :p {one}, {other} .\n");
        }
        for other in &values {
            each += &format!("[] :p {one} ; :q {other} .\n");
        }
    }
    for rule in lines(FOR_PROPERTIES).filter(|rule| !rule.contains(":q")) {
        check(
            &both,
            &format!("sh:targetSubjectsOf :p ; sh:path :p ; {rule}"),
        );
    }
    for name in [
        "equals",
        "disjoint",
        "subsetOf",
        "lessThan",
        "lessThanOrEquals",
    ] {
        check(
            &each,
            &format!("sh:targetSubjectsOf :q ; sh:path :p ; sh:{name} :q"),
        );
    }
}

#[test]
fn a_rule_about_shapes_has_the_same_answer_for_every_two_nodes() {
    let nodes: Vec<_> = lines(NODES).chain(["1", "\"one\""]).collect();
    let mut data = String::new();
    for (at, one) in nodes.iter().enumerate() {
        for other in &nodes[at..] {
            data += &format!("[] :p {one}, {other} .\n[] :p {one} ~ :a, {other} ~ :b, _:n .\n");
        }
    }
    let target = "sh:targetSubjectsOf :p ;";
    for rule in lines(NESTED) {
        check(&data, &format!("{target} sh:path :p ; {rule}"));
        check(&data, &format!("{target} sh:not [ sh:path :p ; {rule} ]"));
    }
    for one in lines(APART) {
        for other in lines(APART) {
            // The second one always holds, so all depends on the first.
            let [one, other] = [(one, 1), (other, 0)].map(|(shape, least)| {
                format!(
                    "[ sh:path :p ; sh:qualifiedValueShape [ {shape} ] ; sh:qualifiedMinCount {least} ;
                       sh:qualifiedValueShapesDisjoint true ]"
                )
            });
            check(&data, &format!("{target} sh:property {one}, {other}"));
        }
    }
}
