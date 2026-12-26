//! Semantic actions.

use std::any::Any;
use std::sync::{Arc, Mutex};

use mere::dataset::{IndexedDataset, IndexedRead, View};
use oxrdf::{GraphName, Quad, Term};
use rudof_iri::IriS;

use super::{BASE, address, failing, name, report};
use crate::{
    CompiledSchema, GraphSelector, Nodes, Parts, Reason, Schema, SchemaFormat,
    SemanticActionContext, SemanticActionError, SemanticActionExtension, ShapeLabel, ShapeMap,
    ValidationOptions,
};

/// Writes down what its actions are told. One with a code such as `a not 2` refuses the node `2`.
struct Noting(Arc<Mutex<Vec<String>>>);

impl SemanticActionExtension for Noting {
    fn action_iri(&self) -> IriS {
        IriS::new_unchecked(name("act").as_str())
    }

    fn run_action(
        &self,
        code: Option<&str>,
        context: &SemanticActionContext,
    ) -> Result<(), SemanticActionError> {
        let node = |it: shex_ast::Node| match Term::from(it.as_object().clone()) {
            Term::NamedNode(name) => name.as_str().replace(BASE, ""),
            Term::Literal(literal) => literal.value().to_owned(),
            other => other.to_string(),
        };
        let predicate = context.p().map(|it| it.iri().as_str().replace(BASE, ""));
        let node_itself = context.n().map(node);
        let told = [
            context.s().map(node),
            predicate,
            context.o().map(node),
            node_itself.clone(),
        ];
        let mut code = code.unwrap_or_default().trim().split(" not ");
        let mut text = code.next().unwrap().to_owned();
        for it in told {
            text.push(' ');
            text.push_str(it.as_deref().unwrap_or("-"));
        }
        self.0.lock().unwrap().push(text.clone());
        match code.next() == Some(node_itself.as_deref().unwrap_or("-")) {
            true => Err(SemanticActionError::FailAction { message: text }),
            false => Ok(()),
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// With what its actions note.
fn acting(text: &str, format: SchemaFormat) -> (CompiledSchema, Arc<Mutex<Vec<String>>>) {
    let schema = Schema::parse(text, format, address()).unwrap();
    let notes = Arc::<Mutex<_>>::default();
    let parts = Parts {
        extensions: vec![Box::new(Noting(notes.clone()))],
        ..Parts::default()
    };
    (CompiledSchema::new(&schema, parts).unwrap(), notes)
}

const DATA: &str = "<x> <p> 1 , 2 ; <q> <y> . <y> <p> 1 ; <r> 3 .";

#[test]
fn values_come_in_the_order_of_the_data() {
    let values: Vec<_> = (0..40).map(|it| it * 7 % 40).collect();
    // rudof writes these languages in another way.
    let written = values.iter().map(|it| match it % 5 {
        0 => format!("\"{it}\"@en-us"),
        _ => it.to_string(),
    });
    let written: Vec<_> = written.collect();
    let subjects = values.iter().map(|it| format!("<n{it}> <q> <x> ."));
    let subjects: String = subjects.collect();
    let data = format!("<x> <p> {} . {subjects}", written.join(" , "));
    let text = "<S> { ^<q> . + %<act>{ a %} ; <p> . + %<act>{ b %} %<act>{ c %} }";
    let (schema, notes) = acting(text, SchemaFormat::ShExC);
    assert!(failing(&schema, &data, "<x>@<S>").is_empty());
    let subjects = values.iter().map(|it| format!("a n{it} q x n{it}"));
    let mut expected: Vec<_> = subjects.collect();
    expected.extend(
        values
            .iter()
            .flat_map(|it| ["b", "c"].map(|code| format!("{code} x p {it} {it}"))),
    );
    assert_eq!(*notes.lock().unwrap(), expected);
}

#[test]
fn actions_run_in_order_and_once() {
    let text = "<S> { <p> . + %<act>{ a %} ; <q> @<T> %<act>{ b %} } %<act>{ c %}
        <T> { <r> . %<act>{ d %} ; ( <p> . %<act>{ e %} %<act>{ f %} ; <s> . * ) %<act>{ g %} }";
    let (schema, notes) = acting(text, SchemaFormat::ShExC);
    assert!(schema.ignored_actions().is_empty());
    assert!(failing(&schema, DATA, "<x>@<S>").is_empty());
    let expected = [
        "d y r 3 3",
        "e y p 1 1",
        "f y p 1 1",
        "g y - - y",
        "a x p 1 1",
        "a x p 2 2",
        "b x q y y",
        "c x - - x",
    ];
    assert_eq!(*notes.lock().unwrap(), expected);
}

#[test]
fn an_action_that_a_shape_has_twice_runs_once() {
    let text = "<S> { <p> . + %<act>{ a %} %<act>{ b %} %<act>{ a %} }";
    let (schema, notes) = acting(text, SchemaFormat::ShExC);
    assert!(failing(&schema, DATA, "<x>@<S>").is_empty());
    let expected = ["a x p 1 1", "b x p 1 1", "a x p 2 2", "b x p 2 2"];
    assert_eq!(*notes.lock().unwrap(), expected);
}

#[test]
fn a_refusal_counts_as_a_value_that_does_not_fit() {
    for (text, wrong) in [
        ("<S> { <p> . + %<act>{ a not 2 %} }", &["x"][..]),
        ("<S> { ^<p> . + %<act>{ a not x %} }", &["x", "y"]),
        ("<S> EXTRA <p> { <p> . %<act>{ a not 2 %} }", &[]),
        ("<S> EXTRA <p> { <p> . %<act>{ a not 1 %} }", &["y"]),
        ("<S> { <p> . + %<act>{ a not 1 %} | <p> . + }", &[]),
        ("<S> { <p> . + } %<act>{ a not x %}", &["x"]),
        ("<S> { ( <p> . + ; <r> . ? ) %<act>{ a not x %} }", &["x"]),
        ("<S> NOT @<T> <T> { <p> . + } %<act>{ a not x %}", &["y"]),
        (
            "<S> { <q> @<S> ? ; <r> . ? %<act>{ a not 3 %} }",
            &["x", "y"],
        ),
        ("<S> { <q> @<S> * %<act>{ a not y %} ; <p> . + }", &["x"]),
        (
            "<S> EXTENDS @<T> { <p> . + } <T> { <r> . * %<act>{ a not 3 %} }",
            &["y"],
        ),
        (
            "<S> EXTENDS @<T> { <p> . + } <T> { <r> . * } AND { <r> . * %<act>{ a not 3 %} }",
            &["y"],
        ),
    ] {
        let (schema, _) = acting(text, SchemaFormat::ShExC);
        let wrong: Vec<_> = wrong
            .iter()
            .map(|it| format!("{} {}", name(it), name("S")))
            .collect();
        assert_eq!(failing(&schema, DATA, "<x>@<S>, <y>@<S>"), wrong, "{text}");
    }
}

/// The compact syntax has no place for these.
#[test]
fn a_node_constraint_can_have_actions() {
    let text = r#"{ "type": "Schema", "shapes": [ {
        "type": "NodeConstraint", "id": "http://a.example/S", "nodeKind": "iri",
        "semActs": [ { "type": "SemAct", "name": "http://a.example/act", "code": "a not x" } ]
    } ] }"#;
    let (schema, notes) = acting(text, SchemaFormat::ShExJ);
    let wrong = [format!("{} {}", name("x"), name("S"))];
    assert_eq!(failing(&schema, DATA, "<x>@<S>"), wrong);
    assert_eq!(*notes.lock().unwrap(), ["a x - - x"]);
    assert!(failing(&schema, DATA, "<y>@<S>").is_empty());
}

#[test]
fn start_actions_run_once_for_all_nodes() {
    let map = "<x>@<S>, <y>@<S>, <x>@<T>";
    let text = "%<act>{ a %} %<act>{ b %} <S> . <T> { <q> . %<act>{ c %} }";
    let (schema, notes) = acting(text, SchemaFormat::ShExC);
    assert!(failing(&schema, DATA, map).is_empty());
    assert_eq!(
        *notes.lock().unwrap(),
        ["a - - - -", "b - - - -", "c x q y y"]
    );

    let text = "%<act>{ a not - %} %<act>{ b %} <S> . <T> .";
    let (schema, notes) = acting(text, SchemaFormat::ShExC);
    let report = report(&schema, DATA, map);
    assert_eq!((report.checked, report.findings.len()), (3, 3));
    let failed = [Reason::StartAction(name("act"))];
    assert!(report.findings.iter().all(|it| it.reasons == failed));
    assert_eq!(*notes.lock().unwrap(), ["a - - - -"]);
}

#[test]
fn actions_that_nothing_runs_are_passed_over() {
    let text =
        "%<b>{ no %} <S> { <p> . + %<act>{ a %} } %<c>{ no %} <T> EXTENDS @<S> { <q> . %<b> % }";
    let (schema, notes) = acting(text, SchemaFormat::ShExC);
    assert_eq!(schema.ignored_actions(), [name("b"), name("c")]);
    assert!(failing(&schema, DATA, "<x>@<T>").is_empty());
    assert!(
        notes
            .lock()
            .unwrap()
            .iter()
            .all(|it| it.starts_with("a x p "))
    );

    let schema = super::schema(text).unwrap();
    assert_eq!(
        schema.ignored_actions(),
        [name("act"), name("b"), name("c")]
    );
    assert!(failing(&schema, DATA, "<x>@<T>, <x>@<S>").is_empty());
}

#[test]
fn actions_can_be_anywhere_in_a_schema() {
    let text = "%<a>{ %} start = { <p> . %<b>{ %} }
        <S> { <p> . %<c>{ %} } %<d>{ %} OR NOT { <p> { <q> . %<e>{ %} } }
        <T> IRI AND { ( <p> . ; <q> . ) %<f>{ %} | ( <p> . | <q> . ) %<g>{ %} }";
    let schema = super::schema(text).unwrap();
    let expected = ["a", "b", "c", "d", "e", "f", "g"].map(name);
    assert_eq!(schema.ignored_actions(), expected);
}

#[test]
fn nothing_conforms_to_an_or_of_nothing() {
    for action in [
        "",
        r#", "semActs": [ { "type": "SemAct", "name": "act", "code": "a" } ]"#,
    ] {
        let text = format!(
            r#"{{ "type": "Schema", "shapes": [
                {{ "type": "ShapeOr", "id": "S", "shapeExprs": [] }},
                {{ "type": "ShapeOr", "id": "U", "shapeExprs": [] }},
                {{ "type": "Shape", "id": "T", "extends": [ "S" ] {action} }} ] }}"#
        );
        let (schema, _) = acting(&text, SchemaFormat::ShExJ);
        let report = report(&schema, DATA, "<x>@<S>, <x>@<T>, <x>@<U>");
        assert_eq!(report.findings.len(), 3, "{action}");
        assert!(report.findings.iter().all(|it| !it.reasons.is_empty()));
    }
}

#[test]
fn what_rudof_cannot_read_is_an_error() {
    // The parsers refuse such a language, but a dataset can have it.
    let text = oxrdf::Literal::new_language_tagged_literal_unchecked("a", "x_y");
    let statement = Quad::new(name("x"), name("p"), text.clone(), GraphName::DefaultGraph);
    let data = IndexedDataset::from_quads([(statement, true)]);
    let data = IndexedRead::asserted(data, View::Live);
    for (shape, action, reads) in [
        ("{ <p> . }", "", true),
        ("{ <p> . %<act>{ a %} }", "", false),
        ("LITERAL", "%<act>{ a %}", false),
    ] {
        let (schema, _) = acting(&format!("<S> {shape} {action}"), SchemaFormat::ShExC);
        let node = match shape {
            "LITERAL" => Term::from(text.clone()),
            _ => name("x").into(),
        };
        let shape = ShapeLabel::Named(name("S").into());
        let map = ShapeMap(vec![(Nodes::Node(node), shape)]);
        let options = ValidationOptions::default();
        let report = schema.validate(data.clone(), GraphSelector::Default, &map, &options);
        assert_eq!(report.is_ok(), reads, "{report:?}");
    }
}

#[test]
fn many_nodes_can_have_actions() {
    let node = |at| format!("<n{at}> <p> {} ; <q> <n{}> .\n", at % 10, at / 2);
    let data: String = (0..3000).map(node).collect();
    let text = "<S> { <p> . %<act>{ a not 7 %} ; <q> . }";
    let (schema, notes) = acting(text, SchemaFormat::ShExC);
    let mut wrong = failing(&schema, &data, "{FOCUS <p> _}@<S>");
    let mut expected: Vec<_> = (0..3000)
        .filter(|at| at % 10 == 7)
        .map(|at| format!("{} {}", name(&format!("n{at}")), name("S")))
        .collect();
    wrong.sort_unstable();
    expected.sort_unstable();
    assert_eq!(wrong, expected);
    let mut notes = std::mem::take(&mut *notes.lock().unwrap());
    notes.sort_unstable();
    notes.dedup();
    assert_eq!(notes.len(), 3000);
}
