use mere::dataset::IndexedDataset;
use mere_shapes::{Data, GraphSelector};

use super::super::shapes::{Form, shapes};
use super::PARTS;
use crate::tests::{BASE, failing, read, schema};

/// Whether all shapes of a schema are checked here.
fn is_quick(text: &str) -> bool {
    let schema = schema(text).unwrap();
    let data = Data::new(
        read(IndexedDataset::from_quads([])),
        &GraphSelector::Default,
    );
    let shapes = shapes(&schema, &data);
    let mut forms = shapes.iter().map(|it| &it.form);
    let quick = forms.clone().any(|it| matches!(it, Form::Extended(_)));
    let slow = forms.any(|it| matches!(it, Form::Unknown));
    assert!(quick || slow, "{text}");
    !slow
}

#[test]
fn a_predicate_says_for_which_shape_a_statement_is() {
    for text in [
        "<S> EXTENDS @<T> { <p> . } <T> { <q> . }",
        "<S> EXTENDS @<T> { <p> . } <T> { ^<p> . }",
        "<S> EXTENDS @<T> { <p> @<T> } <T> { <q> @<S> }",
        "<S> EXTENDS @<T> CLOSED EXTRA <q> { <p> . ; <p> IRI } <T> { <q> . }",
        "<S> EXTENDS @<T> { <p> . } <T> { <q> . } OR { <r> . }",
        "<S> EXTENDS @<T> { <p> . } <T> EXTENDS @<U> { <q> . } <U> { <r> . }",
        "<S> EXTENDS @<T> EXTENDS @<U> { } <T> EXTENDS @<V> { <p> . } <U> EXTENDS @<V> { <q> . } <V> { <r> . }",
    ] {
        assert!(is_quick(text), "{text}");
    }
    for text in [
        "<S> EXTENDS @<T> { <p> . } <T> { <p> . }",
        "<S> EXTENDS @<T> { <p> . } <T> { <q> . } OR { <p> . }",
        "<S> EXTENDS @<T> { <p> . } <T> EXTENDS @<U> { <q> . } <U> { <p> . }",
        "<S> EXTENDS @<T> EXTENDS @<U> { } <T> { <p> . } <U> { <p> . }",
    ] {
        assert!(!is_quick(text), "{text}");
    }
}

#[test]
fn only_actions_that_run_need_rudof() {
    assert!(is_quick(
        "<S> EXTENDS @<T> { <p> . %<act>{ a %} } %<act>{ b %} <T> { ( <q> . ; <r> . ) %<act>{ c %} }"
    ));
}

/// What comes after the `AND` of `<T>`, which `<S>` extends together with `<U>`.
#[test]
fn a_shape_after_an_and_can_see_less_than_all_statements() {
    let text = |extra: &str, more: &str| {
        format!(
            "<S> EXTENDS @<T> EXTENDS @<U> {extra} {{ <p> . }}
             <T> IRI AND {{ <q> . ; <s> . }} AND {more} <U> {{ <r> . }}
             <V> {{ <q> . }} <W> EXTENDS @<V> {{ }} <X> {{ <q> . }} ABSTRACT <Y> {{ <q> . }} <Z> EXTERNAL"
        )
    };
    for more in [
        "{ <q> . }",
        "EXTRA <q> { <q> . ; ^<q> . ; <t> . }",
        "NOT { <t> . }",
        "( { <q> . } OR NOT ( LITERAL AND { <s> IRI } ) )",
        "@<X>",
        "@<Z>",
        "{ <q> @<W> ; <s> { <r> . } }",
    ] {
        assert!(is_quick(&text("", more)), "{more}");
    }
    for more in [
        "{ <p> . }",
        "{ <q> . ; <r> . }",
        "NOT { <r> . }",
        "( IRI OR ( IRI AND { <p> . } ) )",
        "CLOSED { <q> . ; <s> . }",
        "@<V>",
        "@<W>",
        "@<Y>",
        "NOT @<V>",
    ] {
        assert!(!is_quick(&text("", more)), "{more}");
    }
    assert!(is_quick(&text("EXTRA <q>", "{ <s> . }")));
    assert!(!is_quick(&text("EXTRA <q>", "{ <q> . }")));
    // All statements are for those that are not after a shape.
    for (more, quick) in [
        ("NOT CLOSED { <p> . }", true),
        ("NOT { <q> . } AND NOT { <p> . }", true),
        ("NOT @<U>", true),
        ("NOT @<V>", false),
    ] {
        let text = format!(
            "<S> EXTENDS @<T> EXTRA <p> {{ <p> . }} <T> IRI AND {more}
             <U> {{ <p> . }} <V> {{ <p> . }} <W> EXTENDS @<V> {{ }}"
        );
        assert_eq!(is_quick(&text), quick, "{more}");
    }
}

#[test]
fn what_counts_for_a_shape_that_extends_another() {
    // Some nodes only conform to `<S>` as a `<T>`.
    let abstract_one = "ABSTRACT <S> { <p> . }
        <T> ( { <r> . } OR EXTENDS @<S> { <q> . } ) AND { <s> . }";
    // Some lead back to themselves through what comes after the `AND`.
    let circle = "<S> { <p> . } AND { <q> @<T> * } <T> EXTENDS @<S> { }";
    // Each shape has its own `EXTRA`.
    let extended_extra = "<S> EXTENDS @<T> { } <T> EXTRA <q> { <q> IRI }";
    let own_extra = "<S> EXTENDS @<T> EXTRA <q> { } <T> { <q> IRI }";
    let data = "<x> <p> 1 ; <q> <x> . <y> <p> 1 ; <q> <x> ; <s> 1 . <z> <p> 1 ; <q> <y> , 1 .";
    for (text, shape, wrong) in [
        (abstract_one, "S", &["x", "z"][..]),
        (circle, "T", &["z"]),
        (extended_extra, "S", &["z"]),
        (own_extra, "S", &[]),
    ] {
        let map = ["x", "y", "z"].map(|it| format!("<{it}>@<{shape}>"));
        let wrong = wrong
            .iter()
            .map(|it| format!("<{BASE}{it}> <{BASE}{shape}>"));
        let found = failing(&schema(text).unwrap(), data, &map.join(", "));
        assert_eq!(found, wrong.collect::<Vec<_>>(), "{text}");
    }
}

#[test]
fn shapes_can_have_too_many_parts() {
    let schema = |extended: usize, has_ways: bool| {
        let extends = (0..extended).map(|it| format!("EXTENDS @<T{it}> "));
        let shapes = (0..extended).map(|it| match has_ways {
            true => format!("<T{it}> {{ <p{it}> . }} OR {{ <q{it}> . }}\n"),
            false => format!("<T{it}> {{ <p{it}> . }}\n"),
        });
        let (extends, shapes): (String, String) = (extends.collect(), shapes.collect());
        format!("<S> {extends} {{ }}\n{shapes}")
    };
    assert!(is_quick(&schema(PARTS - 1, false)));
    assert!(!is_quick(&schema(PARTS, false)));
    // 32 ways with 6 parts, and 64 with 7.
    assert!(is_quick(&schema(5, true)));
    assert!(!is_quick(&schema(6, true)));
}
