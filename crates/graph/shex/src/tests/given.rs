//! What a schema gets from elsewhere, what is refused, and which nodes a map names.

use oxrdf::{NamedNode, Term};

use super::{BASE, address, failing, name, schema};
use crate::{CompiledSchema, Nodes, Parts, Schema, SchemaError, SchemaFormat, ShapeLabel};

fn parsed(address: &str, text: &str) -> Schema {
    Schema::parse(text, SchemaFormat::ShExC, name(address)).unwrap()
}

/// The first of these schemas, with the others for it to import.
fn with_others(schemas: &[(&str, &str)]) -> Result<CompiledSchema, SchemaError> {
    let mut schemas = schemas.iter().map(|(address, text)| parsed(address, text));
    let first = schemas.next().unwrap();
    let imports = schemas.collect();
    let parts = Parts {
        imports,
        ..Parts::default()
    };
    CompiledSchema::new(&first, parts)
}

const ROOT: (&str, &str) = (
    "a/root",
    "IMPORT <../b/one> IMPORT <two> <S> { <../p> @<../b/T> }",
);
/// Leads back to the first one.
const ONE: (&str, &str) = ("b/one", "IMPORT <two> IMPORT <../a/root> <T> @<U>");
/// Imports itself, by an address that starts from its own `BASE`.
const TWO: (&str, &str) = (
    "b/two",
    "BASE <http://a.example/c/> IMPORT <../b/two> <../b/U> [ 1 ]",
);
const OTHER: (&str, &str) = ("a/two", "<V> .");

#[test]
fn imports_come_from_those_given() {
    let missing = |schemas: &[_]| match with_others(schemas) {
        Err(SchemaError::Missing(missing)) => missing,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        parsed(ROOT.0, ROOT.1).imports(),
        [name("b/one"), name("a/two")]
    );
    assert_eq!(missing(&[ROOT]), [name("b/one"), name("a/two")]);
    assert_eq!(missing(&[ROOT, ONE]), [name("a/two"), name("b/two")]);
    let error = SchemaError::Missing(missing(&[ROOT, ONE, OTHER]));
    assert_eq!(
        error.to_string(),
        "the schema imports others that were not given: <http://a.example/b/two>"
    );

    // One that nobody imports can say what it wants.
    let unused = ("a/unused", "<S> . <../b/U> .");
    let schema = with_others(&[ROOT, unused, TWO, OTHER, ONE]).unwrap();
    let data = "<x> <p> 1 . <y> <p> 2 .";
    let map = "<x>@<S>, <y>@<S>, 3@<V>, 1@<../b/T>, <x>@<../b/U>";
    let expected = [
        "<http://a.example/y> <http://a.example/a/S>",
        "<http://a.example/x> <http://a.example/b/U>",
    ];
    assert_eq!(failing(&schema, data, map), expected);
}

#[test]
fn a_schema_has_its_own_start() {
    let other = ("b", "start = @<T> <T> [ 1 ]");
    let schema = with_others(&[("a", "IMPORT <b> <S> @<T>"), other]).unwrap();
    let map = schema.shape_map("1@START", &[], None).unwrap();
    assert_eq!(map.0, [(Nodes::Node(one()), ShapeLabel::Start)]);
    let options = crate::ValidationOptions::default();
    let read = super::read(mere::dataset::IndexedDataset::from_quads([]));
    let result = schema.validate(read, crate::GraphSelector::Default, &map, &options);
    assert_eq!(
        result.unwrap_err().to_string(),
        "the schema does not have the shape START"
    );

    let schema = with_others(&[("a", "IMPORT <b> start = [ 2 ]"), other]).unwrap();
    let start = "\"1\"^^<http://www.w3.org/2001/XMLSchema#integer> START";
    assert_eq!(failing(&schema, "", "1@START, 2@START"), [start]);
}

fn one() -> Term {
    oxrdf::Literal::from(1).into()
}

#[test]
fn an_external_shape_can_have_a_definition() {
    let text = "<S> EXTERNAL <T> { <p> @<S> } <U> NOT @<S>";
    let externals = "<S> [ 1 ] AND LITERAL <T> . <V> { <p> . %<act>{ %} }";
    let with = CompiledSchema::new(
        &parsed("", text),
        Parts {
            externals: Some(parsed("externals", externals)),
            ..Parts::default()
        },
    );
    let with = with.unwrap();
    assert_eq!(with.ignored_actions(), [name("act")]);
    let map = "1@<S>, 2@<S>, <x>@<T>, <y>@<T>, 1@<U>, 2@<U>";
    let data = "<x> <p> 1 . <y> <p> 2 .";
    let number = |it: &str| format!("\"{it}\"^^<http://www.w3.org/2001/XMLSchema#integer>");
    let (one, two) = (number("1"), number("2"));
    let [s, t, u] = ["S", "T", "U"].map(|it| name(it).to_string());
    let [x, y] = ["x", "y"].map(|it| name(it).to_string());
    let expected = [
        format!("{two} {s}"),
        format!("{y} {t}"),
        format!("{one} {u}"),
    ];
    assert_eq!(failing(&with, data, map), expected);
    // Without one, no node conforms.
    let expected = [
        format!("{one} {s}"),
        format!("{two} {s}"),
        format!("{x} {t}"),
        format!("{y} {t}"),
    ];
    assert_eq!(failing(&schema(text).unwrap(), data, map), expected);
}

#[test]
fn some_schemas_are_refused() {
    let refused = |schemas: &[_]| match with_others(schemas) {
        Err(SchemaError::Invalid(why)) => why,
        other => panic!("{schemas:?}: {other:?}"),
    };
    let twice = "the shape http://a.example/S is defined more than once";
    assert_eq!(refused(&[("a", "IMPORT <b> <S> ."), ("b", "<S> .")]), twice);
    let imports = "IMPORT <b> IMPORT <c> <T> .";
    assert_eq!(
        refused(&[("a", imports), ("b", "<S> ."), ("c", "<S> .")]),
        twice
    );
    let acting = ("b", "%<act>{ code %} <S> .");
    assert_eq!(
        refused(&[("a", "IMPORT <b> <T> ."), acting]),
        "<http://a.example/b> is imported, but has start actions"
    );
    let same_triples = refused(&[
        ("a", "IMPORT <b> <S> { $<E> <p> . }"),
        ("b", "<T> { $<E> <q> . }"),
    ]);
    assert!(
        same_triples.contains("http://a.example/E"),
        "{same_triples}"
    );

    let one = |text| refused(&[("", text)]);
    let itself = "the definition of a shape refers to itself: ";
    assert_eq!(one("<S> @<S>"), format!("{itself}@<http://a.example/S>"));
    for text in [
        "<S> IRI AND @<T> <T> NOT @<S>",
        "<S> NOT ( LITERAL OR @<S> )",
    ] {
        assert!(one(text).starts_with(itself), "{text}: {}", one(text));
    }
    let negated = "whether a node conforms would depend on that it does not, by NOT or EXTRA: ";
    let circle = "<U> { <p> @<T> } <T> { <p> NOT @<S> } <S> { <p> @<U> } <V> { <p> @<U> }";
    let [s, t, u] = ["S", "T", "U"].map(|it| format!("@<{BASE}{it}>"));
    let value = format!("{t}~<{BASE}p>/valueExpr");
    let names = format!("{s}, {t}, {value}, {value}/shapeExpr, {u}");
    assert_eq!(one(circle), format!("{negated}{names}"));
    for text in [
        "<S> { <p> NOT @<S> }",
        "<S> { <p> @<T> } <T> { ^<q> NOT @<S> * }",
        "<S> { <p> NOT ( NOT @<S> AND NOT ( NOT @<T> ) ) } <T> { <p> @<S> }",
        "<S> EXTRA <p> { <p> @<S> }",
        "<S> EXTRA <p> { ^<p> @<S> }",
        "<S> { <p> @<T> } <T> EXTENDS @<S> { <q> NOT @<S> }",
        // The values of <p> that are no <S> are left out for a <T>, and every <T> is an <S>.
        "<S> { <p> @<S> } <T> EXTENDS @<S> EXTRA <p> { }",
        "<R> { <p> @<R> } <S> EXTENDS @<R> { } <T> EXTENDS @<S> EXTRA <p> { }",
        // Every <T> is an <S> here, and leads to what it says itself.
        "<S> { <p> NOT @<T> * } <T> EXTENDS @<S> { }",
        // What holds beside the extension counts too.
        "<S> { <p> . } <T> EXTENDS @<S> { } AND { <q> NOT @<S> * }",
        "<S> { <p> . } <T> ( { <r> . } OR EXTENDS @<S> { } ) AND { <q> NOT @<S> * }",
        "<S> EXTRA <p> { <p> @<S> %<act>{ a %} }",
    ] {
        assert!(one(text).starts_with(negated), "{text}: {}", one(text));
    }
    for text in [
        "<S> { <p> NOT ( NOT @<S> ) }",
        "<S> { <p> NOT ( NOT @<S> OR NOT @<T> ) } <T> { <p> @<S> }",
        "<S> { <p> @<S> } <T> EXTENDS @<S> EXTRA <q> { }",
        "<S> { <q> @<S> } AND { <p> @<S> } <T> EXTENDS @<S> EXTRA <p> { }",
        "<S> EXTRA <p> { <p> @<T> } <T> { <p> NOT @<U> } <U> EXTRA <p> { <p> [ 1 ] }",
    ] {
        assert!(schema(text).is_ok(), "{text}");
    }

    for pattern in ["/(/", "/[b-a]/", "/a{2,1}/"] {
        let text = format!("<S> {{ <p> NOT {pattern} }}");
        assert!(schema(&text).is_err(), "{pattern}");
        assert!(schema(&text.replace("NOT", "")).is_err(), "{pattern}");
        assert!(schema(&format!("<S> {pattern}")).is_err(), "{pattern}");
    }
    let parse = |text: &str, format| Schema::parse(text, format, address()).is_ok();
    assert!(!parse("<S> {", SchemaFormat::ShExC));
    assert!(!parse("{", SchemaFormat::ShExJ));
    assert!(parse("", SchemaFormat::ShExC));
    assert!(parse(r#"{ "type": "Schema" }"#, SchemaFormat::ShExJ));
}

/// As in any JSON-LD.
#[test]
fn addresses_in_json_can_be_relative() {
    let text = r#"{ "type": "Schema",
        "startActs": [ { "type": "SemAct", "name": "BASEact", "code": "start" } ],
        "start": "BASES",
        "shapes": [
            { "type": "ShapeDecl", "id": "BASES", "abstract": false, "shapeExpr": {
                "type": "ShapeAnd", "shapeExprs": [
                    "BASEb/T",
                    { "type": "ShapeNot", "shapeExpr": "_:N" },
                    { "type": "ShapeNot", "shapeExpr": "BASEN" },
                    { "type": "Shape", "extra": [ "BASEp" ], "extends": [ "BASEU" ], "expression": "BASEE",
                      "semActs": [ { "type": "SemAct", "name": "BASEact", "code": "code" } ],
                      "annotations": [
                        { "type": "Annotation", "predicate": "BASEp", "object": "BASEo" },
                        { "type": "Annotation", "predicate": "BASEp", "object": { "value": "text" } }
                      ] }
                ] } },
            { "type": "NodeConstraint", "id": "_:N", "datatype": "BASEd" },
            { "type": "NodeConstraint", "id": "BASEb/T", "values": [ "BASE", { "value": "b/T" } ] },
            { "type": "Shape", "id": "BASEU", "expression": {
                "type": "EachOf", "id": "BASEE", "expressions": [
                    { "type": "TripleConstraint", "id": "_:E", "predicate": "BASEp", "valueExpr": "BASES" },
                    { "type": "TripleConstraint", "id": "BASEF", "predicate": "http://other.example/p",
                      "min": 0, "max": -1,
                      "valueExpr": { "type": "NodeConstraint", "pattern": "p", "mininclusive": 0.1 } },
                    "_:E", "BASEF"
                ] } }
        ] }"#;
    let read = |base: &str| {
        let text = text.replace("BASE", base);
        Schema::parse(&text, SchemaFormat::ShExJ, address()).unwrap()
    };
    let absolute = read(BASE);
    assert_eq!(read("").ast, absolute.ast);
    assert_eq!(read("/").ast, absolute.ast);
    assert_eq!(read("//a.example/").ast, absolute.ast);

    let values = |values: &str| {
        let shape =
            format!(r#"{{ "type": "NodeConstraint", "id": "{BASE}S", "values": [ {values} ] }}"#);
        let text = format!(r#"{{ "type": "Schema", "shapes": [ {shape} ] }}"#);
        let schema = Schema::parse(&text, SchemaFormat::ShExJ, address());
        schema.map(|it| format!("{:?}", it.ast))
    };
    // One relative address is enough, and a whole one stays as it is.
    let two = values(r#""b", "http://b.example/c/../d""#).unwrap();
    assert!(
        two.contains("http://a.example/b") && two.contains("/c/../d"),
        "{two}"
    );
    // Where a text begins is no address, and needs a whole one.
    let stem = |stem: &str| values(&format!(r#"{{ "type": "IriStem", "stem": "{stem}" }}"#));
    assert!(stem(BASE).is_ok());
    assert!(stem("a").is_err());
}

/// JSON can name the same shape twice, where the compact syntax is refused as a text.
#[test]
fn a_name_is_for_one_shape_in_json_too() {
    let shape =
        |id: &str| format!(r#"{{ "type": "NodeConstraint", "id": "{id}", "nodeKind": "iri" }}"#);
    let schema = |ids: [&str; 2]| {
        let shapes = ids.map(shape).join(",");
        let text = format!(r#"{{ "type": "Schema", "shapes": [ {shapes} ] }}"#);
        let schema = Schema::parse(&text, SchemaFormat::ShExJ, address()).unwrap();
        CompiledSchema::new(&schema, Parts::default())
    };
    assert!(schema(["http://a.example/S", "http://a.example/T"]).is_ok());
    assert!(schema(["_:S", "_:T"]).is_ok());
    for id in ["http://a.example/S", "_:S"] {
        let why = schema([id, id]).unwrap_err().to_string();
        assert_eq!(why, format!("the shape {id} is defined more than once"));
    }
}

#[test]
fn a_map_names_nodes_and_shapes() {
    let schema = schema("PREFIX s: <http://s.example/> start = @s:T s:T . <S> . _:B .").unwrap();
    let base = name("data/");
    let prefixes = [("n".to_owned(), name("n/"))];
    let map = |text: &str| schema.shape_map(text, &prefixes, Some(&base));

    let node = |relative: &str| Nodes::Node(name(relative).into());
    let shape = |name: NamedNode| ShapeLabel::Named(name.into());
    let s = || shape(name("S"));
    let subjects = |object: Option<Term>| Nodes::SubjectsOf {
        predicate: name("n/p"),
        object,
    };
    let objects = |subject: Option<&str>| Nodes::ObjectsOf {
        subject: subject.map(|it| name(it).into()),
        predicate: name("n/p"),
    };
    let blank = |name: &str| oxrdf::BlankNode::new_unchecked(name.to_owned());
    let t = shape(NamedNode::new_unchecked("http://s.example/T"));
    let one = |text: &str| Nodes::Node(text.parse().unwrap());
    let rdf = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
    let a = Nodes::SubjectsOf {
        predicate: NamedNode::new_unchecked(rdf),
        object: Some(name("data/C").into()),
    };
    for (text, expected) in [
        ("<x>@<S>", (node("data/x"), s())),
        ("n:x@s:T", (node("n/x"), t)),
        ("<http://a.example/x>@START", (node("x"), ShapeLabel::Start)),
        (
            "_:b@_:B",
            (
                Nodes::Node(blank("b").into()),
                ShapeLabel::Named(blank("B").into()),
            ),
        ),
        ("\"a\\nb\"@<S>", (one("\"a\\nb\""), s())),
        ("'a'@en-GB@<S>", (one("\"a\"@en-gb"), s())),
        (
            "\"01\"^^n:x@<S>",
            (one("\"01\"^^<http://a.example/n/x>"), s()),
        ),
        (
            "true@<S>",
            (
                one("\"true\"^^<http://www.w3.org/2001/XMLSchema#boolean>"),
                s(),
            ),
        ),
        (
            "1.50@<S>",
            (
                one("\"1.50\"^^<http://www.w3.org/2001/XMLSchema#decimal>"),
                s(),
            ),
        ),
        ("{FOCUS n:p _}@<S>", (subjects(None), s())),
        (
            "{FOCUS n:p 1}@<S>",
            (subjects(Some(super::given::one())), s()),
        ),
        (
            "{FOCUS n:p <y>}@<S>",
            (subjects(Some(name("data/y").into())), s()),
        ),
        ("{_ n:p FOCUS}@<S>", (objects(None), s())),
        ("{<y> n:p FOCUS}@<S>", (objects(Some("data/y")), s())),
        ("{FOCUS a <C>}@<S>", (a, s())),
    ] {
        let map = map(text).unwrap_or_else(|error| panic!("{text}: {error}"));
        assert_eq!(map.0, [expected], "{text}");
    }
    assert_eq!(map("<x>@<S>,\n <y>@<S> , <x>@START").unwrap().0.len(), 3);

    for text in [
        "<x>",
        "<x>@<S>,,",
        "m:x@<S>",
        "<x>@n:x",
        "{FOCUS n:p FOCUS}@<S>",
        "{<x> n:p <y>}@<S>",
        "{FOCUS n:p/n:q _}@<S>",
        "{1 n:p FOCUS}@<S>",
        "SPARQL \"SELECT ?x { ?x ?p ?o }\"@<S>",
    ] {
        assert!(map(text).is_err(), "{text}: {:?}", map(text));
    }
}

#[test]
fn a_map_takes_the_base_of_the_schema_for_shapes() {
    let schema = schema("BASE <http://s.example/> <S> .").unwrap();
    let map = schema.shape_map("<x>@<S>", &[], Some(&address())).unwrap();
    let shape = ShapeLabel::Named(NamedNode::new_unchecked("http://s.example/S").into());
    assert_eq!(map.0, [(Nodes::Node(name("x").into()), shape)]);
}

#[test]
fn nothing_leads_to_a_node_that_the_data_does_not_have() {
    let schema = schema("<S> { ^<urn:mere:node> . }").unwrap();
    assert_eq!(failing(&schema, "", "<x>@<S>").len(), 1);
}

#[test]
fn findings_come_in_the_order_of_shapes_and_nodes() {
    let schema = schema("start = @<S> <S> LITERAL _:T LITERAL <R> LITERAL").unwrap();
    let nodes = ["_:b", "<y>", "<x>"];
    let shapes = ["_:T", "<S>", "START", "<R>"];
    let pairs = shapes.map(|shape| nodes.map(|node| format!("{node}@{shape}")));
    let found = failing(&schema, "", &pairs.concat().join(", "));
    let nodes = [
        "<http://a.example/x>".to_owned(),
        "<http://a.example/y>".to_owned(),
        "_:b".to_owned(),
    ];
    let shapes = [
        "START",
        "<http://a.example/R>",
        "<http://a.example/S>",
        "_:T",
    ];
    let expected = shapes.map(|shape| nodes.each_ref().map(|node| format!("{node} {shape}")));
    assert_eq!(found, expected.concat());
}

#[test]
fn each_node_is_checked_once_for_a_shape() {
    let schema = schema("<S> { <p> . + } <T> { ^<p> . }").unwrap();
    // The value `1` and <n> are not in the data, and <x> and <y> come several times.
    let data = "<x> <p> 2 , <y> . <y> <p> <x> , 2 .";
    for (map, checked, wrong) in [
        (
            "<x>@<S>, <x>@<S>, {FOCUS <p> _}@<S>, {FOCUS <p> 2}@<S>",
            2,
            0,
        ),
        ("{_ <p> FOCUS}@<S>, {<x> <p> FOCUS}@<S>", 3, 1),
        (
            "{FOCUS <p> 3}@<S>, {FOCUS <q> _}@<S>, {<z> <p> FOCUS}@<S>",
            0,
            0,
        ),
        ("1@<S>, <n>@<S>, 1@<S>, 1@<T>, <n>@<S>", 3, 3),
        ("{_ <p> FOCUS}@<T>, <x>@<S>", 4, 1),
    ] {
        let map = schema.shape_map(map, &[], Some(&address())).unwrap();
        let options = crate::ValidationOptions::default();
        let read = super::read(mere::parse_turtle(data, Some(BASE)).unwrap());
        let report = schema.validate(read, crate::GraphSelector::Default, &map, &options);
        let report = report.unwrap();
        assert_eq!(
            (report.checked, report.findings.len()),
            (checked, wrong),
            "{map:?}"
        );
        assert_eq!(report.conforms, wrong == 0);
    }
    let map = schema.shape_map("<x>@<S>, <x>@<U>", &[], None).unwrap();
    let options = crate::ValidationOptions::default();
    let read = super::read(mere::dataset::IndexedDataset::from_quads([]));
    let result = schema.validate(read, crate::GraphSelector::Default, &map, &options);
    assert_eq!(
        result.unwrap_err().to_string(),
        "the schema does not have the shape <http://a.example/U>"
    );
}

#[test]
fn triple_terms_select_their_own_focus_and_check_their_parts() {
    let shapes = schema("<S> TRIPLE(IRI <p> IRI)").unwrap();
    for (predicate, count) in [("p", 0), ("q", 1)] {
        let focus = format!("<<( <s> <{predicate}> <o> )>>");
        let data = format!("<a> <v> {focus} .");
        assert_eq!(
            failing(&shapes, &data, &format!("{focus}@<S>")).len(),
            count
        );
    }
}

#[test]
fn a_reifier_is_not_an_assertion() {
    let plain = schema("<S> { <p> . }").unwrap();
    let unasserted = schema("<S> { NONASSERTED <p> . }").unwrap();
    let requires = schema("<S> { <p> . {| <by> . |} }").unwrap();
    let data = "<r> <http://www.w3.org/1999/02/22-rdf-syntax-ns#reifies> <<( <a> <p> <b> )>> .";
    assert_eq!(failing(&plain, data, "<a>@<S>").len(), 1);
    assert!(failing(&unasserted, data, "<a>@<S>").is_empty());
    assert_eq!(failing(&requires, "<a> <p> <b> .", "<a>@<S>").len(), 1);
    assert!(failing(&requires, "<a> <p> <b> {| <by> <c> |} .", "<a>@<S>").is_empty());
}
