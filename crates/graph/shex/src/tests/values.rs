//! The rules for single values, next to rudof's engine. The fork's `values_by_definition.rs` compares that one with the
//! specification.

use std::collections::HashSet;

use mere::dataset::IndexedDataset;
use oxrdf::{GraphName, Literal, NamedNode, Quad, Term};
use oxttl::TurtleParser;

use super::extending::Alone;
use super::random::label;
use super::{BASE, read, schema};
use crate::{GraphSelector, Nodes, ShapeMap, ValidationOptions};

const PREFIXES: &str = "PREFIX : <http://a.example/>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>
PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
";

const RULES: &str = r#"
MININCLUSIVE 5
MINEXCLUSIVE 5
MAXINCLUSIVE 5
MAXEXCLUSIVE 5
MININCLUSIVE 0.1 MAXINCLUSIVE 0.1
MININCLUSIVE 1e-1 MAXINCLUSIVE 1e-1
MININCLUSIVE 9007199254740993
MAXEXCLUSIVE 9007199254740993
TOTALDIGITS 0
TOTALDIGITS 3
TOTALDIGITS 31
FRACTIONDIGITS 0
FRACTIONDIGITS 1
xsd:integer
xsd:decimal
xsd:double
xsd:float
xsd:boolean
xsd:string
rdf:langString
xsd:dateTime
xsd:date
xsd:time
xsd:gYear
xsd:duration
xsd:dateTimeStamp
xsd:int
xsd:nonNegativeInteger
xsd:unsignedByte
xsd:anyURI
:mine
LENGTH 0
LENGTH 1
LENGTH 3
LENGTH 20
MINLENGTH 2
MAXLENGTH 2
/b/
/b/i
/^[0-9]+$/
/^a.c$/
/^a.c$/s
/^b$/m
/a b/x
/^[01]$/
/^http:\/\/a\.example\/.$/
/^\u0061\U0001F600$/
IRI
BNODE
LITERAL
NONLITERAL
[ :a ]
[ 1 ]
[ 01 ]
[ 1.0 ]
[ 1e0 ]
[ true ]
[ "1"^^xsd:boolean ]
[ "a" ]
[ "a"^^:mine ]
[ "a"@en ]
[ "a"@en-gb ]
[ "2016-07-08T01:23:45Z"^^xsd:dateTime ]
[ "NaN"^^xsd:double ]
[ "5"^^xsd:int ]
[ "x"^^xsd:integer ]
[ <http://a.example/a>~ ]
[ <http:>~ ]
[ :a~ - :ab - :ac~ ]
[ "a"~ ]
[ "a"~ - "ab" - "ac"~ ]
[ "1"~ ]
[ . - :a - :b~ ]
[ . - "a" - "b"~ ]
[ @en ]
[ @en--ltr ]
[ @en--rtl ]
[ @en--ltr~ ]
[ @--ltr ]
[ @~ - @en--ltr ]
[ @~ - @en--rtl~ ]
[ @en-GB ]
[ @en~ ]
[ @en-GB~ ]
[ @en~ - @en-GB ]
[ @en~ - @en-GB~ ]
[ @~ ]
[ @~ - @en ]
[ . - @en ]
[ . - @en~ ]
[ :nobody 1 "a"~ @fr ]
LITERAL MINLENGTH 2 MAXLENGTH 3
xsd:integer MININCLUSIVE 1 MAXEXCLUSIVE 10
IRI /example/ MINLENGTH 20
[ 1 2 "a"~ ] MAXLENGTH 1
"#;

const VALUES: &str = r#"
:a :b :ab :abc :ac :acd :bc :en :abcd :12345678901234567890 <http://b.example/> <a:b> <http:> _:a []
1 2 5 6 01 +1 -1 007 12 0 -5 123 1234 9007199254740992 9007199254740993 1000000000000000000000000000000
1.0 1.00 5.0 4.99 5.01 0.1 0.10 0.11 -0.01 5.12 5.10 12.34 1234.5 9007199254740992.9
1e0 1E0 5e0 1e-1 1e30 -1e30 4.99e0 true false
"INF"^^xsd:double "-INF"^^xsd:double "NaN"^^xsd:double "inf"^^xsd:double "1"^^xsd:double "1e400"^^xsd:double
"INF"^^xsd:float "NaN"^^xsd:float "0.1"^^xsd:float "5"^^xsd:float "1"^^xsd:float "nan"^^xsd:float
"5"^^xsd:int "4"^^xsd:int "05"^^xsd:int "1"^^xsd:int "2147483648"^^xsd:int "300"^^xsd:byte "6"^^xsd:byte
"-5"^^xsd:negativeInteger "7"^^xsd:unsignedLong "-1"^^xsd:nonNegativeInteger "+1"^^xsd:nonNegativeInteger
"255"^^xsd:unsignedByte "256"^^xsd:unsignedByte
"a"^^xsd:integer "x"^^xsd:integer "y"^^xsd:integer "1.0"^^xsd:integer ""^^xsd:integer "1_000"^^xsd:integer
"1"^^xsd:decimal ".5"^^xsd:decimal "1e0"^^xsd:decimal "."^^xsd:decimal "0.1234567890123456789012345678901234567890"^^xsd:decimal
"1"^^xsd:boolean "0"^^xsd:boolean "TRUE"^^xsd:boolean
"" "a" "ab" "abc" "ac" "acd" "ad" "abcd" "b" "bc" "A" "aBc" "1" "12" "true" "a\u0020b" "a\nc" "a\nb\nc" "a😀" "a😀é"
"http://a.example/a" "1234567890123456789" "12345678901234567890"
"a"@en "a"@en-GB "a"@en-US "a"@en-GB-oed "a"@en-Latn-GB "a"@eng "a"@fr "a"@fr-be-fbcl "abc"@en "b"@en "a"@en--ltr
"a"^^:mine "abc"^^:mine ""^^:mine "a"^^:yours "5"^^:number "a"^^xsd:anyURI
"2016-07-08T01:23:45Z"^^xsd:dateTime "2016-07-08T01:23:45+00:00"^^xsd:dateTime "2016-07-08T01:23:45"^^xsd:dateTime
"2015-02-29T00:00:00"^^xsd:dateTime "2016-07-08"^^xsd:dateTime "2016-02-29T24:00:00"^^xsd:dateTime
"2016-07-08"^^xsd:date "2016-07"^^xsd:date "2016-02-30"^^xsd:date "01:23:45"^^xsd:time "01:23"^^xsd:time
"2016"^^xsd:gYear "16"^^xsd:gYear "P1Y2M3DT4H5M6.7S"^^xsd:duration "P"^^xsd:duration
"2016-07-08T01:23:45Z"^^xsd:dateTimeStamp "2016-07-08T01:23:45"^^xsd:dateTimeStamp
"#;

/// All of them as terms.
fn values() -> Vec<Term> {
    let list = VALUES
        .split_ascii_whitespace()
        .collect::<Vec<_>>()
        .join(" , ");
    let text = format!("{PREFIXES}:x :p {list} , <<( :a :b 1 )>> .");
    let parser = TurtleParser::new().lenient().with_base_iri(BASE).unwrap();
    let mut all: Vec<_> = parser
        .for_slice(&text)
        .map(|it| it.unwrap().object)
        .collect();
    // No reader of Mere keeps upper case in a language, but a dataset can have it.
    for language in ["EN", "en-gb", "FR", "en-US"] {
        all.push(Literal::new_language_tagged_unchecked("a", language).into());
    }
    all
}

#[test]
fn single_values_are_checked_as_by_rudof() {
    let rules: Vec<_> = RULES.trim().lines().collect();
    let mut text = PREFIXES.to_owned();
    for (at, rule) in rules.iter().enumerate() {
        text += &format!("<S{at}> {rule}\n");
    }
    let schema = schema(&text).unwrap();
    let values = values();
    let node = NamedNode::new_unchecked(BASE);
    let quads = values.iter().map(|value| {
        let quad = Quad::new(
            node.clone(),
            node.clone(),
            value.clone(),
            GraphName::DefaultGraph,
        );
        (quad, true)
    });
    let of_rule = |at| {
        values
            .iter()
            .map(move |it| (Nodes::Node(it.clone()), label(at)))
    };
    let map = ShapeMap((0..rules.len()).flat_map(of_rule).collect());

    let mut wrong = Vec::new();
    // Nodes that the data does not have are looked at in another way.
    for dataset in [
        IndexedDataset::from_quads(quads),
        IndexedDataset::from_quads([]),
    ] {
        let read = read(dataset);
        let options = ValidationOptions::default();
        let report = schema
            .validate(read.clone(), GraphSelector::Default, &map, &options)
            .unwrap();
        assert!(report.findings.iter().all(|it| !it.reasons.is_empty()));
        let failing = report.findings.iter().map(|it| (&it.shape, &it.node));
        let failing: HashSet<_> = failing.collect();
        let mut alone = Alone::new(&schema, &read);
        for (at, rule) in rules.iter().enumerate() {
            let label = label(at);
            for value in &values {
                let conforms = alone.conforms(value.clone(), &label).unwrap();
                if failing.contains(&(&label, value)) == conforms {
                    wrong.push(format!("{value} {rule}: {conforms}"));
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} are wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}
