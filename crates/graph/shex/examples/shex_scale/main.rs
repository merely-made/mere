//! Checks a large dataset against ShEx schemas, and prints what each kind of shape takes as a table. `table.rs` says
//! how to call it.

use mere_shex::{CompiledSchema, GraphSelector, Parts, Schema, SchemaFormat, ValidationOptions};
use oxrdf::NamedNode;

#[path = "../../../shapes/examples/scale/table.rs"]
mod table;

const PREFIXES: &str = "
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>
PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
PREFIX e: <https://data.example/terms/>
PREFIX dct: <http://purl.org/dc/terms/>
PREFIX foaf: <http://xmlns.com/foaf/0.1/>
PREFIX d: <https://dblp.org/rdf/schema#>
PREFIX datacite: <http://purl.org/spar/datacite/>
PREFIX literal: <http://purl.org/spar/literal/>
";

/// First the class of the nodes that are checked, or what stands for them in a shape map, then their shape and others
/// that it needs. Where the name is one of `shacl_scale`, the shape asks for the same, as far as ShEx can say it.
const SHAPES: [(&str, &str); 21] = [
    ("count of one property", "foaf:Person { foaf:name . }"),
    ("datatype and length", "foaf:Person { foaf:name xsd:string MINLENGTH 3 * }"),
    ("class of each value", "foaf:Person { foaf:knows IRI AND { a [ foaf:Person ] } * }"),
    ("range of a number", "e:Document { e:year MININCLUSIVE 1900 MAXINCLUSIVE 2024 * }"),
    ("pattern", "e:Document { dct:title /[0-9]+$/ * }"),
    ("one of 125 numbers", "e:Document { e:year [ YEARS ] * }"),
    ("a shape for each value", "e:Document { dct:creator @<P> * } <P> { foaf:name . + }"),
    ("one of two shapes", "e:Document { dct:abstract . {0} } OR { dct:title . + }"),
    ("a third of the nodes are wrong", "e:Document { e:year MININCLUSIVE 1942 * }"),
    (
        "seven properties at once",
        "e:Document {
             dct:title rdf:langString + ; dct:creator @<P> + ;
             e:year xsd:integer MININCLUSIVE 1900 MAXINCLUSIVE 2024 * ; dct:references @<D> *
         }
         <D> EXTRA a { a [ e:Document ] }
         <P> { foaf:name xsd:string ; foaf:knows IRI AND { a [ foaf:Person ] } * ; e:award /^[0-9]+$/ ? }",
    ),
    ("a shape that refers to itself", "e:Document { dct:references IRI AND @<S> * }"),
    ("the same over circles", "foaf:Person { e:award . {0} ; foaf:knows @<S> * }"),
    ("a closed shape", "foaf:Person CLOSED { a . ; foaf:name . ; foaf:knows . * ; e:award . ? }"),
    (
        "two rules for one property",
        "e:Document { a [ e:Document ] ; a [ e:Article e:Book e:Report e:Map e:Letter ] }",
    ),
    ("values that fit both rules", "e:Document { dct:references IRI ; dct:references . * }"),
    ("a shape that extends another", "e:Document EXTENDS @<D> { e:year xsd:integer } <D> { dct:title . }"),
    (
        "a shape that extends another for each value",
        "e:Document { dct:creator @<P> * } <N> { foaf:name . } <P> EXTENDS @<N> { foaf:knows IRI * }",
    ),
    ("all that refers to something", "{FOCUS dct:references _} { dct:title . + }"),
    ("one node with very many values", "<https://data.example/terms/Document> { ^a /^https/ * }"),
    ("one node with very many wrong values", "<https://data.example/terms/Document> { ^a /[0-4]$/ * }"),
    ("circles without a fault", "foaf:Person { foaf:knows @<S> * }"),
];

/// What dblp's own data looks like.
const DBLP: [(&str, &str); 1] = [(
    "the shapes of dblp's publications",
    r"d:Publication {
        rdfs:label xsd:string AND /^[^\n\r]*$/ ;
        d:title MINLENGTH 2 ;
        d:yearOfPublication xsd:gYear ? ;
        d:bibtexType IRI + ;
        d:authoredBy IRI /^https:\/\/dblp.org\/pid\// * ;
        datacite:hasIdentifier @<Identifier> + ;
        d:hasSignature @<Signature> *
    } AND ( { d:authoredBy . + } OR { d:editedBy . + } )
    <Identifier> {
        datacite:usesIdentifierScheme IRI ; literal:hasLiteralValue xsd:string + ; ^datacite:hasIdentifier .
    }
    <Signature> EXTRA a {
        a [ d:Signature ] ; d:signatureOrdinal xsd:integer MININCLUSIVE 1 + ; d:signaturePublication .
    }",
)];

fn main() {
    table::print(&SHAPES, &DBLP, |text| {
        let years: Vec<String> = (1900..2025).map(|year| year.to_string()).collect();
        let text = text.replace("YEARS", &years.join(" "));
        let end = if text.starts_with('{') { "} " } else { " " };
        let (nodes, shapes) = text.split_once(end).expect("nodes and shapes");
        let nodes = match nodes.strip_prefix('{') {
            Some(nodes) => format!("{{{nodes}}}"),
            None if nodes.starts_with('<') => nodes.to_owned(),
            None => format!("{{FOCUS a {nodes}}}"),
        };
        let text = format!("{PREFIXES}<S> {shapes}");
        let address = NamedNode::new_unchecked("https://shapes.example/");
        let schema = Schema::parse(&text, SchemaFormat::ShExC, address.clone()).expect("ShExC");
        let schema = CompiledSchema::new(&schema, Parts::default()).expect("a schema");
        let prefixes = PREFIXES.lines().filter_map(|line| {
            let (prefix, name) = line.strip_prefix("PREFIX ")?.split_once(": <")?;
            Some((
                prefix.to_owned(),
                NamedNode::new_unchecked(name.strip_suffix('>')?),
            ))
        });
        let map = schema.shape_map(
            &format!("{nodes}@<S>"),
            &prefixes.collect::<Vec<_>>(),
            Some(&address),
        );
        let map = map.expect("a shape map");
        move |read, cancellation| {
            let options = ValidationOptions {
                cancellation,
                ..ValidationOptions::default()
            };
            let report = schema.validate(read, GraphSelector::Default, &map, &options);
            report.expect("a report").findings
        }
    });
}
