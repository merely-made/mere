//! Random data and random shapes, as Turtle.

use proptest::collection::vec;
use proptest::option::weighted;
use proptest::sample::select;
use proptest::strategy::Union;

use super::*;

#[derive(Clone)]
pub struct Case {
    pub data: String,
    pub shapes: String,
    pub selector: GraphSelector,
    pub edition: Edition,
    pub disallows: Option<Vec<&'static str>>,
    pub as_rdf: bool,
}

impl std::fmt::Debug for Case {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (edition, disallows) = (self.edition, &self.disallows);
        write!(f, "{:?}, edition {edition}, {disallows:?}", self.selector)?;
        writeln!(f, "{}", if self.as_rdf { ", as RDF" } else { "" })?;
        writeln!(f, "data:\n{}shapes:\n{}", self.data, self.shapes)
    }
}

impl Case {
    pub fn options(&self) -> ValidationOptions {
        let severity =
            |name: &&str| NamedNode::new_unchecked(format!("http://www.w3.org/ns/shacl#{name}"));
        let severities = |names: &Vec<_>| names.iter().map(severity).collect();
        ValidationOptions {
            edition: self.edition,
            conformance_disallows: self.disallows.as_ref().map(severities),
            as_rdf: self.as_rdf,
            ..ValidationOptions::default()
        }
    }
}

type Text = BoxedStrategy<String>;

pub fn lines(text: &'static str) -> impl Iterator<Item = &'static str> {
    text.lines().map(str::trim).filter(|line| !line.is_empty())
}

/// One of the lines.
fn one(text: &'static str) -> Text {
    let lines: Vec<_> = lines(text).collect();
    select(lines).prop_map(str::to_owned).boxed()
}

fn node() -> Text {
    one(":a\n:b\n:c\n:d\n_:n\n_:m")
}

fn property() -> Text {
    one(":p\n:p\n:q\n:r")
}

fn class() -> Text {
    one(":C\n:D\n:E")
}

pub const LITERALS: &str = r#"
        1
        2
        10
        -3
        01
        1.0
        1.5e0
        "1"
        "one"
        "\u00E9\u00E9"
        ""
        "a\nb"
        "one"@en
        "two"@en
        "one"@EN-gb
        "one"@enm
        "eins"@de
        "one"@en--ltr
        "one"@en--rtl
        "x"^^xsd:integer
        12345678901234567890123
        12345678901234567890124.0
        "INF"^^xsd:double
        "inf"^^xsd:double
        "300"^^xsd:byte
        "3"^^xsd:byte
        "2020-01-01T00:00:00Z"^^xsd:dateTime
        "2020-01-01T01:00:00+01:00"^^xsd:dateTime
        "2020-01-01T00:00:00"^^xsd:dateTime
        "2020-01-01"^^xsd:date
        "2020-02-30"^^xsd:date
        true
        "1"^^xsd:boolean
        "x"^^xsd:boolean
        "x"^^:own
"#;

fn literal() -> Text {
    one(LITERALS)
}

fn list() -> Text {
    one("()\n( 1 )\n( 1 2 )\n( :a :a )\n( :a \"one\" 1 1.0 )\n( ( 1 ) :b )\n_:l\n_:k")
}

fn value(triples: bool) -> Text {
    let mut kinds = vec![(5, node()), (6, literal()), (2, list()), (1, class())];
    if triples {
        kinds.push((1, one("<<( :a :p :b )>>\n<<( _:n :q 1 )>>")));
    }
    Union::new_weighted(kinds).boxed()
}

fn statement(triples: bool) -> Text {
    let plain = (node(), property(), value(triples)).prop_map(|(s, p, o)| format!("{s} {p} {o}"));
    let typed = (node(), class()).prop_map(|(s, class)| format!("{s} a {class}"));
    let below = (one(":C\n:D\n:E\n_:n"), class());
    let below = below.prop_map(|(a, b)| format!("{a} rdfs:subClassOf {b}"));
    let cell = one("_:l rdf:first\n_:k rdf:first\nrdf:nil rdf:first");
    let first = (cell, value(false)).prop_map(|(cell, value)| format!("{cell} {value}"));
    let rest =
        one("_:l rdf:rest ()\n_:k rdf:rest ()\n_:l rdf:rest _:k\n_:k rdf:rest _:l\n_:k rdf:rest 1");
    let named =
        (node(), one(":S0\n:S1")).prop_map(|(node, shape)| format!("{node} sh:shape {shape}"));
    let reified = (plain.clone(), node(), property(), literal())
        .prop_map(|(plain, reifier, p, o)| format!("{plain} ~ {reifier} {{| {p} {o} |}}"));
    prop_oneof![
        16 => plain,
        5 => typed,
        1 => below,
        1 => first,
        1 => rest,
        1 => named,
        2 => reified,
    ]
    .boxed()
}

fn dataset(triples: bool) -> Text {
    let graph = prop_oneof![4 => Just(""), 2 => Just(":g"), 1 => Just(":h")];
    let statement = (graph, statement(triples)).prop_map(|(graph, statement)| match graph {
        "" => format!("{statement} .\n"),
        graph => format!("{graph} {{ {statement} }}\n"),
    });
    let some = prop_oneof![vec(statement.clone(), 1..10), vec(statement, 10..40)];
    let literals: Vec<_> = lines(LITERALS).collect();
    let each_literal = format!(":e :p {} .\n", literals.join(", "));
    let each_literal = format!("{each_literal}:g {{ {each_literal} }}\n");
    (weighted(0.2, Just(each_literal)), some)
        .prop_map(|(literals, some)| literals.unwrap_or_default() + &some.concat())
        .boxed()
}

pub const FOR_ALL: &str = r#"
    sh:class :C
    sh:class :D
    sh:class ( :D :E )
    sh:datatype xsd:integer
    sh:datatype xsd:string
    sh:datatype xsd:dateTime
    sh:datatype xsd:double
    sh:datatype :own
    sh:datatype ( xsd:byte rdf:langString )
    sh:datatype ( xsd:boolean rdf:dirLangString xsd:date )
    sh:nodeKind sh:IRI
    sh:nodeKind sh:BlankNodeOrIRI
    sh:nodeKind sh:BlankNodeOrLiteral
    sh:nodeKind ( sh:Literal sh:TripleTerm )
    sh:minInclusive 2
    sh:maxInclusive 1.5e0
    sh:minExclusive 1.0
    sh:maxExclusive 2
    sh:minInclusive "2020-01-01T00:00:00Z"^^xsd:dateTime
    sh:minInclusive 12345678901234567890124
    sh:minLength 2
    sh:maxLength 3
    sh:maxLength 0
    sh:singleLine true
    sh:singleLine false
    sh:languageIn ( "en" )
    sh:languageIn ( "DE" "en-GB" )
    sh:languageIn ( "*" )
    sh:hasValue 1
    sh:hasValue :a
    sh:hasValue "01"^^xsd:integer
    sh:hasValue true
    sh:in ( 1 :a "one"@en 01 :b )
    sh:in ( "1"^^xsd:boolean "2020-01-01T00:00:00Z"^^xsd:dateTime 12345678901234567890123 "INF"^^xsd:double )
    sh:in ( :a :b :c "1" <<( :a :p :b )>> )
    sh:in ()
    sh:rootClass :C
    sh:rootClass ( :D :E )
    sh:equals :q
    sh:disjoint :q
    sh:subsetOf :r
    sh:equals [ sh:inversePath :q ]
    sh:closed true
    sh:closed true ; sh:ignoredProperties ( :p rdf:type )
    sh:closed false
    sh:minListLength 1
    sh:maxListLength 1
    sh:uniqueMembers true
    sh:uniqueMembers false
"#;

pub const PATTERNS: &str = r#"
    sh:pattern "^[0-9]"
    sh:pattern "ONE" ; sh:flags "i"
    sh:pattern "[ab]$"
    sh:pattern "^https://e.example/[a-c]$"
"#;

pub const FOR_PROPERTIES: &str = r#"
    sh:minCount 1
    sh:minCount 2
    sh:minCount 0
    sh:maxCount 1
    sh:maxCount 0
    sh:uniqueLang true
    sh:uniqueLang false
    sh:lessThan :q
    sh:lessThanOrEquals :q
    sh:lessThan [ sh:alternativePath ( :q :r ) ]
"#;

/// What is no constraint.
const SAID: &str = r#"
    sh:message "said"
    sh:deactivated true
    sh:deactivated false
    sh:severity sh:Warning
    sh:severity sh:Debug
    sh:severity :own
"#;

/// What the quick check leaves to rudof.
pub const UNKNOWN: &str = r#"
    sh:closed sh:ByTypes
    sh:uniqueValuesFor :p
    sh:expression true
    sh:expression false
    sh:expression [ shnex:exists [ shnex:pathValues :p ] ]
    sh:deactivated [ shnex:exists [ shnex:pathValues :q ] ]
    sh:sparql [ sh:select "SELECT $this ?value { $this <https://e.example/q> ?value }" ]
"#;

pub const PATHS: &str = "
    :p
    :p
    :q
    [ sh:inversePath :p ]
    ( :p :q )
    ( :p [ sh:inversePath :p ] )
    [ sh:inversePath ( :p :q ) ]
    [ sh:alternativePath ( :p :r ) ]
    [ sh:zeroOrMorePath :p ]
    [ sh:oneOrMorePath :p ]
    [ sh:zeroOrOnePath :p ]
    ( :q [ sh:zeroOrOnePath :p ] )
    [ sh:inversePath [ sh:oneOrMorePath [ sh:alternativePath ( :p :q ) ] ] ]
    ( [ sh:zeroOrMorePath :q ] rdf:type )
";

/// Stands for one of the shapes that have a name.
fn named() -> Text {
    one(":S?0\n:S?1\n:S?2")
}

/// With its brackets.
fn shape(levels: u32, triples: bool) -> Text {
    let property = (one(PATHS), body(levels, true, triples))
        .prop_map(|(path, body)| format!("[ sh:path {path} ; {body} ]"));
    let node = body(levels, false, triples).prop_map(|body| format!("[ {body} ]"));
    prop_oneof![5 => property, 4 => node, 4 => named()].boxed()
}

fn body(levels: u32, property: bool, triples: bool) -> Text {
    let mut parts = vec![(10, one(FOR_ALL)), (1, one(PATTERNS)), (1, one(SAID))];
    if property {
        parts.push((6, one(FOR_PROPERTIES)));
    }
    if triples {
        parts.push((1, one(UNKNOWN)));
    }
    let annotated = (one(FOR_ALL), one(SAID)).prop_filter_map("several", |(part, said)| {
        (!part.contains(';')).then(|| format!("{part} {{| {said} |}}"))
    });
    parts.push((1, annotated.boxed()));
    if let Some(levels) = levels.checked_sub(1) {
        parts.push((10, nested(levels, property, triples)));
    }
    let part = Union::new_weighted(parts);
    // One mistake hides another in the same body.
    prop_oneof![
        part.clone(),
        vec(part, 2..4).prop_map(|parts| parts.join(" ; "))
    ]
    .boxed()
}

fn nested(levels: u32, of_property: bool, triples: bool) -> Text {
    let inner = shape(levels, triples);
    let one_of = one("sh:not\nsh:node\nsh:memberShape\nsh:condition\nsh:someValue");
    let single = (one_of, inner.clone()).prop_map(|(name, shape)| format!("{name} {shape}"));
    let several = (one("sh:and\nsh:or\nsh:xone"), vec(inner.clone(), 1..4))
        .prop_map(|(name, shapes)| format!("{name} ( {} )", shapes.join(" ")));
    let property = (
        one(PATHS),
        body(levels, true, triples),
        weighted(0.1, one(SAID)),
    );
    let property = property.prop_map(|(path, body, said)| {
        let said = said.map_or(String::new(), |said| format!("{{| {said} |}}"));
        format!("sh:property [ sh:path {path} ; {body} ] {said}")
    });
    let mut kinds = vec![
        (3, single.boxed()),
        (3, several.boxed()),
        (6, property.boxed()),
        (
            1,
            named()
                .prop_map(|name| format!("sh:property? {name}"))
                .boxed(),
        ),
    ];
    if of_property {
        let counts = one("
            sh:qualifiedMinCount 1
            sh:qualifiedMaxCount 1
            sh:qualifiedMinCount 1 ; sh:qualifiedMaxCount 2
            sh:qualifiedMinCount 1 ; sh:qualifiedValueShapesDisjoint true
            sh:qualifiedMaxCount 0 ; sh:qualifiedValueShapesDisjoint true
        ");
        let qualified = (inner.clone(), counts)
            .prop_map(|(shape, counts)| format!("sh:qualifiedValueShape {shape} ; {counts}"));
        kinds.push((2, qualified.boxed()));
        let reifier = (
            inner,
            one("\u{20}; sh:reificationRequired true\n; sh:reificationRequired false"),
        )
            .prop_map(|(shape, required)| format!("sh:reifierShape {shape} {required}"));
        kinds.push((1, reifier.boxed()));
    }
    Union::new_weighted(kinds).boxed()
}

const TARGETS: &str = "
    sh:targetNode :a, :b, 1, \"one\"@en, :nowhere
    sh:targetNode :c, 01, ()
    sh:targetSubjectsOf :p
    sh:targetSubjectsOf :p
    sh:targetObjectsOf :p
    sh:targetObjectsOf :p
    sh:targetObjectsOf :q ; sh:targetSubjectsOf :q
    sh:targetClass :C
    sh:targetClass :D ; sh:targetNode :a
    a rdfs:Class, sh:NodeShape
";

fn shapes(triples: bool) -> Text {
    let top = (one(TARGETS), weighted(0.3, one(PATHS)), 0..3u32).prop_flat_map(
        move |(target, path, levels)| {
            let property = path.is_some();
            let path = path.map_or(String::new(), |path| format!("sh:path {path} ; "));
            let body = body(levels, property, triples);
            body.prop_map(move |body| (property, format!("{target} ; {path}{body} .")))
        },
    );
    let names = [":S0", ":C", ":S1"];
    vec(top, 1..4)
        .prop_map(move |tops| {
            let shapes = tops.iter().zip(names);
            let mut text: String = shapes
                .map(|((_, top), name)| format!("{name} {top}\n"))
                .collect();
            for named in 0..3 {
                let shape = named % tops.len();
                let property = if tops[shape].0 {
                    "sh:property"
                } else {
                    "sh:node"
                };
                let property = format!("{property} {}", names[shape]);
                text = text.replace(&format!("sh:property? :S?{named}"), &property);
                text = text.replace(&format!(":S?{named}"), names[shape]);
            }
            text
        })
        .boxed()
}

/// With all that there is, or only with what the quick check can settle.
pub fn case(all: bool) -> impl Strategy<Value = Case> {
    let named = GraphSelector::Named(NamedNode::new_unchecked("https://e.example/g").into());
    let selector = prop_oneof![
        3 => Just(GraphSelector::Default),
        1 => Just(named),
        2 => Just(GraphSelector::Union),
    ];
    let disallows = select(vec![
        None,
        None,
        Some(vec!["Violation"]),
        Some(vec!["Violation", "Debug"]),
    ]);
    let rules = select(vec![Edition::V1_0, Edition::V1_2]);
    let rules = (rules, disallows, select(vec![false, true]));
    (dataset(all), shapes(all), selector, rules).prop_map(move |(data, shapes, selector, rules)| {
        Case {
            data,
            shapes,
            selector,
            edition: if all { rules.0 } else { Edition::V1_0 },
            disallows: rules.1.filter(|_| all),
            as_rdf: rules.2,
        }
    })
}
