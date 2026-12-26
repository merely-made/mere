//! What a report says, and about which graph.

use oxrdf::NamedNode;

use super::{BASE, address, name, read, schema};
use crate::{GraphSelector, ValidationOptions};

const DATA: &str = "
    <x> <p> 1 , 2 ; <q> <y> ; <r> \"a\"@en .
    <y> <p> 'text' ; <s> <y> .
    <l> <v> 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13 .";

/// The findings about a node and the shape `<S>` in a short form, with so many reasons at most.
fn why(text: &str, node: &str, reasons: usize) -> String {
    let schema = schema(text).unwrap();
    let map = format!("{node}@<S>");
    let map = schema.shape_map(&map, &[], Some(&address())).unwrap();
    let data = read(mere::parse_turtle(DATA, Some(BASE)).unwrap());
    let options = ValidationOptions {
        reasons,
        ..ValidationOptions::default()
    };
    let report = schema.validate(data, GraphSelector::Default, &map, &options);
    let [finding] = <[_; 1]>::try_from(report.unwrap().findings).expect(text);
    let text = finding.to_string();
    text.replace(BASE, "")
        .replace("http://www.w3.org/2001/XMLSchema#", "xsd:")
        .replace("^^<xsd:integer>", "")
}

/// A schema, and why a node does not conform to its shape `<S>`.
const WHY: &str = r#"
<S> LITERAL
<x>: <x> does not fit LITERAL

<S> [ 1 'a'~ @en~ - @en-us <n>~ - <no>~ ]
<x>: <x> does not fit [ "1" "a"~ @en~ - @en-US <n>~ - <no>~ ]

<S> [ 1 2 3 4 5 6 7 8 9 10 11 12 ]
13: "13" does not fit [ "1" "2" "3" "4" "5" "6" "7" "8" "9" "10" and 2 more ]

<S> { <p> [ 2 ] + }
<x>: <p> has the value "1" ("1" does not fit [ "2" ])

<S> { <p> <http://www.w3.org/2001/XMLSchema#integer> MININCLUSIVE 1 MAXLENGTH 3 ; <q> . }
<y>: <p> has the value "text" ("text" does not fit <xsd:integer>; "text" does not fit MININCLUSIVE 1; "text" does not fit MAXLENGTH 3); <q> has 0 values, and needs 1

<S> { <p> /^b/i }
<y>: <p> has the value "text" ("text" does not fit /^b/i)

<S> { <p> . }
<x>: <p> has 2 values, and needs 1

<S> { <p> . {3,4} }
<x>: <p> has 2 values, and needs 3 to 4

<S> { ^<q> . + }
<x>: ^<q> has 0 values, and needs at least 1

<S> { <p> . * } AND { ^<q> . {2} }
<y>: ^<q> has 1 value, and needs 2

<S> EXTRA <p> { <p> [ 1 2 ] }
<x>: <p> has 2 values, and needs 1

<S> EXTRA <p> { <p> [ 3 ] }
<x>: <p> has 0 values, and needs 1

<S> { <p> . + ; <q> . | <r> . }
<x>: these numbers of values do not go together: <p> 2 <q> 1 <r> 1

<S> { <p> . {2} | <q> . {3} }
<x>: these numbers of values do not go together: <p> 2 <q> 1

<S> { ( <p> . {2,3} ; <q> . + ) {2,3} }
<x>: <p> has 2 values, and needs 4 to 9; <q> has 1 value, and needs at least 2

<S> CLOSED { <p> . + ; ^<r> . * }
<x>: <q> is not in the closed shape; <r> is not in the closed shape

<S> CLOSED { <q> . ; <r> . }
<x>: <p> is not in the closed shape

<S> { <q> @<T> } <T> { <p> [ 1 ] }
<x>: <q> has the value <y> (<y> does not conform to <T>)

<S> { <q> { <p> [ 1 ] } }
<x>: <q> has the value <y> (<p> has the value "text" ("text" does not fit [ "1" ]))

<S> @<T> <T> { <p> [ 1 ] }
<y>: <p> has the value "text" ("text" does not fit [ "1" ])

<S> NOT @<T> <T> IRI
<x>: <x> conforms to @<T>, and must not

<S> IRI AND NOT ( IRI AND { <p> . + } )
<x>: <x> conforms to @<S>/shapeExprs/*[1]/shapeExpr, and must not

<S> LITERAL OR { <p> . } OR { <t> . }
<x>: no alternative holds (<x> does not fit LITERAL) (<p> has 2 values, and needs 1) (<t> has 0 values, and needs 1)

<S> { <p> LITERAL AND [ 'a' ] | <p> IRI }
<y>: <p> has the value "text" (no alternative holds ("text" does not fit [ "a" ]) ("text" does not fit IRI))

<S> { <s> @<S> ; <t> . }
<y>: <s> has the value <y> (<y> does not conform to <S>); <t> has 0 values, and needs 1

<S> EXTERNAL
<x>: the shape is EXTERNAL and has no definition

ABSTRACT <S> { <p> . + }
<x>: the shape is ABSTRACT and no other one extends it

<S> EXTENDS @<T> { <p> . } <T> { <q> LITERAL } AND { <t> . }
<x>: <p> has 2 values, and needs 1; <q> has the value <y> (<y> does not fit LITERAL); <t> has 0 values, and needs 1

<S> EXTENDS @<T> CLOSED { <p> . + } <T> { <q> . } OR { <t> . }
<x>: no alternative holds (<r> is not in the closed shape) (<q> is not in the closed shape; <r> is not in the closed shape; <t> has 0 values, and needs 1)

<S> CLOSED { <p> . + } <T> ( { <t> . } OR EXTENDS @<S> { <q> . ; <r> . } ) AND @<X> <X> @<S> AND { <t> . }
<x>: no alternative holds (<q> is not in the closed shape; <r> is not in the closed shape) (<x> does not conform to @<S>; <t> has 0 values, and needs 1)
"#;

#[test]
fn a_finding_says_why() {
    for case in WHY.trim().split("\n\n") {
        let (text, expected) = case.split_once('\n').unwrap();
        let (node, _) = expected.split_once(": ").unwrap();
        let node_itself = node
            .parse::<usize>()
            .map_or(node.to_owned(), |it| format!("\"{it}\""));
        let expected = expected.replacen(node, &node_itself, 1);
        let expected = expected.replacen(": ", " does not conform to <S>: ", 1);
        assert_eq!(why(text, node, 8), expected, "{text}");
    }
    // In the words of rudof.
    let extending = why("<S> EXTENDS @<T> { <p> . } <T> { <p> . {2} }", "<x>", 8);
    let start = "<x> does not conform to <S>: ";
    assert!(
        extending.len() > start.len() && extending.starts_with(start),
        "{extending}"
    );
}

#[test]
fn a_finding_gives_only_so_many_reasons() {
    let text = "<S> { <v> [ 1 2 3 ] * }";
    for reasons in [0, 1, 3, 9, 10, 11] {
        let why = why(text, "<l>", reasons);
        assert_eq!(
            why.matches("has the value").count(),
            reasons.min(10),
            "{why}"
        );
        assert_eq!(why.ends_with("; and more"), reasons < 10, "{why}");
    }
    let alternatives = why("<S> LITERAL OR { <p> . } OR { <t> . }", "<x>", 2);
    assert!(
        alternatives.ends_with(" (<p> has 2 values, and needs 1); and more"),
        "{alternatives}"
    );
}

/// The same triple can be in several graphs.
#[test]
fn a_check_reads_the_graphs_that_it_is_told() {
    let data =
        "<x> <p> 1 ; <q> 1 . GRAPH <g> { <x> <p> 1 , 2 . } GRAPH <h> { <x> <p> 2 . <y> <p> 1 }";
    let data = read(mere::parse_trig(data, Some(BASE)).unwrap());
    let named = |name_of: &str| GraphSelector::Named(name(name_of).into());
    let graphs = [
        GraphSelector::Default,
        named("g"),
        named("h"),
        GraphSelector::Union,
        named("i"),
    ];
    // How many values <x> has in each of them.
    for (property, numbers) in [
        ("<p>", [1, 2, 1, 2, 0]),
        ("^<p>", [0; 5]),
        ("<q>", [1, 0, 0, 1, 0]),
    ] {
        for (graph, number) in graphs.iter().zip(numbers) {
            for text in [
                format!("<S> {{ {property} . {{{number}}} }}"),
                // Reads all rows of a node at once.
                format!("<S> CLOSED {{ {property} . {{{number}}} ; <p> . * ; <q> . * }}"),
                format!("<S> EXTENDS @<T> {{ }} <T> {{ {property} . {{{number}}} }}"),
                format!(
                    "<S> EXTENDS @<T> {{ {property} . ? }} <T> {{ {property} . {{{number}}} }}"
                ),
            ] {
                let schema = schema(&text).unwrap();
                let map = schema.shape_map("<x>@<S>", &[], Some(&address())).unwrap();
                let options = ValidationOptions::default();
                let report = schema.validate(data.clone(), graph.clone(), &map, &options);
                let closed = text.contains("CLOSED") && property != "^<p>";
                // There, the same property has two constraints.
                assert!(closed || report.unwrap().conforms, "{text} {graph:?}");
            }
        }
    }
    let schema = schema("<S> .").unwrap();
    let map = schema
        .shape_map("{FOCUS <p> _}@<S>", &[], Some(&address()))
        .unwrap();
    let checked = |graph: &GraphSelector| {
        let options = ValidationOptions::default();
        let report = schema.validate(data.clone(), graph.clone(), &map, &options);
        report.unwrap().checked
    };
    assert_eq!(graphs.each_ref().map(checked), [1, 1, 2, 2, 0]);
}

#[test]
fn a_node_can_have_more_rows_than_are_kept() {
    let number = |predicate: &str, values: usize| {
        let values: Vec<_> = (0..values).map(|it| it.to_string()).collect();
        format!("<x> <{predicate}> {} .", values.join(" , "))
    };
    let data = number("p", 300) + &number("q", 3) + "<x> <r> 1 . GRAPH <g> { <x> <p> 1 , 2 , 300 }";
    let data = read(mere::parse_trig(&data, Some(BASE)).unwrap());
    let graph = NamedNode::new_unchecked(format!("{BASE}g"));
    for (graph, number) in [
        (GraphSelector::Default, 300),
        (GraphSelector::Union, 301),
        (GraphSelector::Named(graph.into()), 3),
    ] {
        for (least, conforms) in [(number, true), (number + 1, false)] {
            let text = format!("<S> CLOSED {{ <p> . {{{least},}} ; <q> . * ; <r> [ 1 ] ? }}");
            let schema = schema(&text).unwrap();
            let map = schema.shape_map("<x>@<S>", &[], Some(&address())).unwrap();
            let options = ValidationOptions::default();
            let report = schema.validate(data.clone(), graph.clone(), &map, &options);
            assert_eq!(report.unwrap().conforms, conforms, "{text} {graph:?}");
        }
    }
}
