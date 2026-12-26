//! Checks a large dataset against SHACL shapes, and prints what each kind of shape takes as a table. `table.rs` says
//! how to call it.

use mere::dataset::View;
use mere_shacl::{CompiledShapes, GraphSelector, ValidationOptions};
use oxrdf::Triple;

#[path = "../../../shapes/examples/scale/table.rs"]
mod table;

const DBLP: [(&str, &str); 1] = [("the shapes of dblp.ttl", include_str!("dblp.ttl"))];

const PREFIXES: &str = "
PREFIX sh: <http://www.w3.org/ns/shacl#>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>
PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
PREFIX e: <https://data.example/terms/>
PREFIX dct: <http://purl.org/dc/terms/>
PREFIX foaf: <http://xmlns.com/foaf/0.1/>
";

const SHAPES: [(&str, &str); 17] = [
    (
        "count of one property",
        "e:S sh:targetClass foaf:Person ; sh:property [ sh:path foaf:name ; sh:minCount 1 ; sh:maxCount 1 ] .",
    ),
    (
        "datatype and length",
        "e:S sh:targetClass foaf:Person ; sh:property [ sh:path foaf:name ; sh:datatype xsd:string ; sh:minLength 3 ] .",
    ),
    (
        "class of each value",
        "e:S sh:targetClass foaf:Person ;
             sh:property [ sh:path foaf:knows ; sh:nodeKind sh:IRI ; sh:class foaf:Person ] .",
    ),
    (
        "range of a number",
        "e:S sh:targetClass e:Document ;
             sh:property [ sh:path e:year ; sh:minInclusive 1900 ; sh:maxInclusive 2024 ] .",
    ),
    (
        "pattern",
        "e:S sh:targetClass e:Document ; sh:property [ sh:path dct:title ; sh:pattern \"[0-9]+$\" ] .",
    ),
    (
        "one of 125 numbers",
        "e:S sh:targetClass e:Document ; sh:property [ sh:path e:year ; sh:in (YEARS) ] .",
    ),
    (
        "path of two steps",
        "e:S sh:targetClass e:Document ; sh:property [ sh:path ( dct:creator foaf:name ) ; sh:minCount 1 ] .",
    ),
    (
        "a shape for each value",
        "e:P a sh:NodeShape ; sh:property [ sh:path foaf:name ; sh:minCount 1 ] .
         e:S sh:targetClass e:Document ; sh:property [ sh:path dct:creator ; sh:node e:P ] .",
    ),
    (
        "one of two shapes",
        "e:S sh:targetClass e:Document ;
             sh:or ( [ sh:path dct:abstract ; sh:maxCount 0 ] [ sh:path dct:title ; sh:minCount 1 ] ) .",
    ),
    (
        "a query for each node",
        "e:S sh:targetClass e:Document ; sh:sparql [ sh:select \"\"\"
            SELECT $this ?value WHERE { $this <https://data.example/terms/year> ?value FILTER(?value > 2030) }\"\"\" ] .",
    ),
    (
        "a third of the nodes are wrong",
        "e:S sh:targetClass e:Document ; sh:property [ sh:path e:year ; sh:minInclusive 1942 ] .",
    ),
    (
        "seven properties at once",
        "e:P a sh:NodeShape ; sh:targetClass foaf:Person ;
             sh:property [ sh:path foaf:name ; sh:minCount 1 ; sh:maxCount 1 ; sh:datatype xsd:string ] ;
             sh:property [ sh:path foaf:knows ; sh:nodeKind sh:IRI ; sh:class foaf:Person ] ;
             sh:property [ sh:path e:award ; sh:maxCount 1 ; sh:pattern \"^[0-9]+$\" ] .
         e:S sh:targetClass e:Document ;
             sh:property [ sh:path dct:title ; sh:minCount 1 ; sh:datatype rdf:langString ; sh:uniqueLang true ] ;
             sh:property [ sh:path dct:creator ; sh:minCount 1 ; sh:node e:P ] ;
             sh:property [ sh:path e:year ; sh:datatype xsd:integer ; sh:minInclusive 1900 ; sh:maxInclusive 2024 ] ;
             sh:property [ sh:path dct:references ; sh:class e:Document ] .",
    ),
    (
        "a shape that refers to itself",
        "e:S sh:targetClass e:Document ; sh:property [ sh:path dct:references ; sh:nodeKind sh:IRI ; sh:node e:S ] .",
    ),
    (
        "the same over circles",
        "e:S sh:targetClass foaf:Person ;
             sh:or ( [ sh:path e:award ; sh:minCount 1 ] [ sh:path foaf:knows ; sh:someValue e:S ] ) .",
    ),
    (
        "all that refers to something",
        "e:S sh:targetSubjectsOf dct:references ; sh:property [ sh:path dct:title ; sh:minCount 1 ] .",
    ),
    (
        "one node with very many values",
        "e:S sh:targetNode e:Document ;
             sh:property [ sh:path [ sh:inversePath rdf:type ] ; sh:pattern \"^https\" ] .",
    ),
    (
        "one node with very many wrong values",
        "e:S sh:targetNode e:Document ;
             sh:property [ sh:path [ sh:inversePath rdf:type ] ; sh:pattern \"[0-4]$\" ] .",
    ),
];

fn compiled(text: &str) -> CompiledShapes {
    let years: Vec<String> = (1900..2025).map(|year| year.to_string()).collect();
    let text = format!("{PREFIXES}{}", text.replace("YEARS", &years.join(" ")));
    let graph = mere::parse_turtle(&text, Some("https://shapes.example/")).expect("Turtle");
    let graph = graph.quads(View::Live).map(Triple::from).collect();
    CompiledShapes::new(&graph).expect("shapes")
}

fn main() {
    table::print(&SHAPES, &DBLP, |text| {
        let shapes = compiled(text);
        move |read, cancellation| {
            let options = ValidationOptions {
                cancellation,
                ..ValidationOptions::default()
            };
            let report = shapes.validate(read, GraphSelector::Default, &options);
            report.expect("a report").findings
        }
    });
}
