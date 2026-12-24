//! Vocabularies that say something about the words of RDF Schema, or have other words for these.

use oxrdf::Quad;

use super::{dataset, finds, short};
use crate::dataset::{IndexedDataset, View};
use crate::entailment::EntailmentOptions;

/// The graph contradicts itself once, and as soon as any of its statements is missing it does not.
fn needs_all(trig: &str) {
    let quads: Vec<_> = dataset(trig).quads(View::Live).collect();
    let find = |quads: &[Quad]| {
        let quads = quads.iter().map(|quad| (quad.clone(), true));
        let dataset = IndexedDataset::from_quads(quads);
        let answer = dataset
            .read(View::Live)
            .contradictions(&EntailmentOptions::default());
        answer.expect("a right question").found
    };
    let found = find(&quads);
    assert_eq!(found.len(), 1, "{trig}: {found:?}");
    assert_eq!(found[0].statements.len(), quads.len(), "{trig}: {found:?}");
    for at in 0..quads.len() {
        let mut others = quads.clone();
        let missing = short(others.remove(at));
        assert_eq!(find(&others), [], "{trig} without {missing}");
    }
}

#[test]
fn a_word_can_have_another_name() {
    needs_all(":isA rdfs:subPropertyOf rdf:type . :a :isA xsd:integer , xsd:string .");
    needs_all(
        ":under rdfs:subPropertyOf rdfs:subClassOf . :Age :under xsd:integer . :a a :Age , xsd:string .",
    );
}

#[test]
fn a_property_can_be_put_under_the_one_for_members() {
    for how in [
        ":p a rdfs:ContainerMembershipProperty",
        ":p a :Place . :Place rdfs:subClassOf rdfs:ContainerMembershipProperty",
        ":p :holds :x . :holds rdfs:domain rdfs:ContainerMembershipProperty",
        ":x :is :p . :is rdfs:range rdfs:ContainerMembershipProperty",
        ":p a :D . :D a rdfs:Datatype . rdfs:Literal rdfs:subClassOf rdfs:ContainerMembershipProperty",
        "rdf:Property rdfs:subClassOf rdfs:ContainerMembershipProperty",
        "rdfs:subPropertyOf rdfs:domain rdfs:ContainerMembershipProperty",
    ] {
        needs_all(&format!(
            r#"{how} . rdfs:member rdfs:range xsd:integer . :a :p "old" ."#
        ));
    }
    needs_all(r#"rdfs:member rdfs:range xsd:integer . :a rdf:_2 "old" ."#);
    // The reason why `:p` is an integer is one of the statements that make it a property here.
    finds(
        "xsd:integer rdfs:subClassOf rdfs:ContainerMembershipProperty . :p a xsd:integer , xsd:string .",
        "
        :p is xsd:string and xsd:integer
        :p rdf:type xsd:integer .
        :p rdf:type xsd:string .
        ",
    );
}

/// As a property it is then under `rdfs:Literal`.
#[test]
fn a_datatype_that_nobody_knows_can_be_a_property_too() {
    for how in [
        ":D a rdfs:Datatype",
        ":D a :Kind . :Kind rdfs:subClassOf rdfs:Datatype",
        ":D :holds :x . :holds rdfs:domain rdfs:Datatype",
        ":x :is :D . :is rdfs:range rdfs:Datatype",
    ] {
        needs_all(&format!(
            r#"{how} . rdfs:subClassOf rdfs:subPropertyOf rdfs:subPropertyOf . rdfs:Literal rdfs:range xsd:integer .
            :a :D "old" ."#
        ));
    }
}

/// Everything that has a domain is a string here, also if only RDF Schema gives it one. Then every class is.
#[test]
fn a_word_can_be_an_ordinary_thing_too() {
    needs_all(
        "rdfs:domain rdfs:domain xsd:string . :p rdfs:range xsd:integer . :a :p rdfs:member .",
    );
    needs_all(
        "rdfs:subClassOf rdfs:domain xsd:string . :p rdfs:range xsd:integer . :a :p rdf:Alt .",
    );
}

/// Something here is a string, and only for that reason.
#[test]
fn all_properties_or_all_classes_can_have_a_datatype() {
    for (thing, why) in [
        (":p", "rdf:Property rdfs:subClassOf xsd:string . :a :p :b"),
        (
            ":p",
            "rdf:Property rdfs:subClassOf xsd:string . :a :r <<( :b :p :c )>>",
        ),
        (":p", "rdfs:subPropertyOf rdfs:domain xsd:string . :a :p :b"),
        ("rdf:value", "rdf:Property rdfs:subClassOf xsd:string"),
        (":C", "rdfs:Class rdfs:subClassOf xsd:string . :a a :C"),
        (
            ":C",
            "rdfs:subClassOf rdfs:range xsd:string . :C a rdfs:Class",
        ),
        (
            ":C",
            "rdf:type rdfs:range xsd:string . :a :r :b . :r rdfs:range :C",
        ),
        (
            ":C",
            "rdf:type rdfs:range xsd:string . :a :r :b . :r a rdfs:ContainerMembershipProperty . rdfs:member rdfs:range :C",
        ),
    ] {
        needs_all(&format!("{thing} a xsd:integer . {why} ."));
    }
}

#[test]
fn all_triple_terms_can_have_a_datatype() {
    needs_all(
        "
        rdfs:Proposition rdfs:subClassOf xsd:string . :r rdfs:range xsd:integer .
        :a :r <<( :b :p :c )>> .
        ",
    );
    // All properties and all triple terms have the same one, but not everything has it.
    finds(
        "
        rdf:Property rdfs:subClassOf xsd:string . rdfs:Proposition rdfs:subClassOf xsd:string .
        :a :r <<( :b :p :c )>> . :p a xsd:integer .
        ",
        "
        :p is xsd:string and xsd:integer
        :a :r <<( :b :p :c )>> .
        :p rdf:type xsd:integer .
        rdf:Property rdfs:subClassOf xsd:string .
        ",
    );
}

/// `_:b` is a string and an integer by all of these statements, and `_:d` by five of them.
#[test]
fn a_contradiction_that_holds_another_is_not_told() {
    finds(
        "
        :a :z _:b . :q rdfs:range _:b . :x :p :z . :p rdfs:range _:d . _:d a rdfs:Datatype .
        rdfs:Datatype rdfs:subClassOf xsd:string . rdfs:range rdfs:range :R . :R rdfs:subClassOf xsd:integer .
        rdfs:Literal rdfs:subClassOf rdfs:ContainerMembershipProperty . rdfs:member rdfs:range rdfs:Datatype .
        ",
        "
        _:d is xsd:string and xsd:integer
        :R rdfs:subClassOf xsd:integer .
        :p rdfs:range _:d .
        _:d rdf:type rdfs:Datatype .
        rdfs:Datatype rdfs:subClassOf xsd:string .
        rdfs:range rdfs:range :R .
        ",
    );
}

/// Each of these classes has a member that no statement needs to name. If there are several, one of them is told.
#[test]
fn some_things_are_always_there() {
    for (thing, class) in [
        ("rdf:nil", "rdf:List"),
        ("rdf:Alt", "rdfs:Class"),
        ("rdf:_1", "rdfs:ContainerMembershipProperty"),
        ("<<( rdf:type rdf:type rdf:Property )>>", "rdfs:Proposition"),
    ] {
        finds(
            &format!("{class} rdfs:subClassOf xsd:string , xsd:integer ."),
            &format!(
                "{thing} is xsd:string and xsd:integer
                {class} rdfs:subClassOf xsd:integer .
                {class} rdfs:subClassOf xsd:string ."
            ),
        );
    }
}

#[test]
fn what_is_always_true_is_not_a_reason() {
    finds(
        "
        rdf:reifies rdfs:range rdfs:Proposition . rdfs:Proposition rdfs:subClassOf xsd:string .
        :a rdf:reifies 5 .
        ",
        r#"
        "5"^^xsd:integer is no xsd:string
        :a rdf:reifies "5"^^xsd:integer .
        rdfs:Proposition rdfs:subClassOf xsd:string .
        "#,
    );
    finds(
        "
        xsd:integer rdfs:subClassOf xsd:integer . rdf:type rdfs:subPropertyOf rdf:type .
        :a a xsd:integer , xsd:string .
        ",
        "
        :a is xsd:string and xsd:integer
        :a rdf:type xsd:integer .
        :a rdf:type xsd:string .
        ",
    );
}
