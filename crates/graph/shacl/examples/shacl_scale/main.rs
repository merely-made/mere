//! Checks a large dataset against shapes, and prints what each kind of shape takes as a table.
//!
//! `shacl_scale <millions>…` makes the data up. `shacl_scale --file <data.nt> <millions>…` reads the first
//! statements of an N-Triples file of dblp's, and `-` stands for the standard input. `--only <text>` is for the
//! shapes whose name has that text. Run it with `--release` on a quiet machine.

use std::io::{BufRead, BufReader};
use std::sync::Arc;
use std::time::{Duration, Instant};

use mere::ContextCache;
use mere::dataset::{IndexedDataset, IndexedRead, LoadOptions, View};
use mere::formats::RdfFormat;
use mere::query::CancellationToken;
use mere_shacl::{CompiledShapes, GraphSelector, ValidationOptions, ValidationReport};
use oxrdf::Triple;

#[allow(dead_code)]
#[path = "../../../engine/examples/scale/made_up.rs"]
mod made_up;

const DBLP: [(&str, &str); 1] = [("the shapes of dblp.ttl", include_str!("dblp.ttl"))];

const PREFIXES: &str = "
PREFIX sh: <http://www.w3.org/ns/shacl#>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>
PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
PREFIX e: <https://data.example/terms/>
PREFIX dct: <http://purl.org/dc/terms/>
PREFIX foaf: <http://xmlns.com/foaf/0.1/>
";

const SHAPES: [(&str, &str); 14] = [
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
];

fn compiled(text: &str) -> CompiledShapes {
    let years: Vec<String> = (1900..2025).map(|year| year.to_string()).collect();
    let text = format!("{PREFIXES}{}", text.replace("YEARS", &years.join(" ")));
    let graph = mere::parse_turtle(&text, Some("https://shapes.example/")).expect("Turtle");
    let graph = graph.quads(View::Live).map(Triple::from).collect();
    CompiledShapes::new(&graph).expect("shapes")
}

fn shown(took: Duration) -> String {
    match took.as_secs_f64() {
        s if s >= 1.0 => format!("{s:.2} s"),
        s => format!("{:.1} ms", s * 1e3),
    }
}

/// The most memory since the last call, on Linux.
fn most_memory() -> String {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status.lines().find_map(|line| line.strip_prefix("VmHWM:"));
    let kilobytes = line.and_then(|line| line.trim().trim_end_matches(" kB").parse::<f64>().ok());
    let _ = std::fs::write("/proc/self/clear_refs", "5");
    kilobytes.map_or("?".into(), |it| format!("{:.0} MB", it / 1e3))
}

/// How long it goes on after it was told to stop, at the worst of seven moments.
fn longest_wait(whole: Duration, run: impl Fn(CancellationToken) -> ValidationReport) -> Duration {
    let wait = |eighths| {
        let stop = Instant::now() + whole * eighths / 8;
        let _report = run(CancellationToken::with_check(move || {
            Instant::now() >= stop
        }));
        Instant::now().saturating_duration_since(stop)
    };
    (1..8).map(wait).max().unwrap_or_default()
}

fn first_lines(mut from: impl BufRead, lines: usize) -> String {
    let mut text = String::new();
    for _ in 0..lines {
        if from.read_line(&mut text).expect("text") == 0 {
            break;
        }
    }
    // A download that stops early can end within a line.
    text.truncate(text.rfind('\n').map_or(0, |end| end + 1));
    text
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut named = |name: &str| {
        let at = args.iter().position(|arg| arg == name)?;
        args.remove(at);
        Some(args.remove(at))
    };
    let (file, only) = (named("--file"), named("--only"));
    for millions in &args {
        let size = (millions.parse::<f64>().expect("millions of statements") * 1e6) as usize;
        let text = match file.as_deref() {
            None => made_up::nquads(size),
            Some("-") => first_lines(std::io::stdin().lock(), size),
            Some(path) => {
                let file = std::fs::File::open(path).expect("a file");
                first_lines(BufReader::new(file), size)
            },
        };
        let options = LoadOptions::default();
        let bytes = text.as_bytes();
        let data = mere::load(RdfFormat::NQuads, bytes, None, ContextCache::new(), options);
        let data: Arc<IndexedDataset> = data.expect("N-Quads").into();
        drop(text);
        most_memory();
        println!("{millions} million statements, {} held\n", most_memory());
        println!(
            "| | Time | Findings | Most memory | Goes on after a stop |\n|---|---|---|---|---|"
        );
        let all = file.as_ref().map_or(&SHAPES[..], |_| &DBLP[..]);
        for (name, text) in all {
            if only
                .as_ref()
                .is_some_and(|only| !name.contains(only.as_str()))
            {
                continue;
            }
            let shapes = compiled(text);
            let check = |options: &ValidationOptions| -> ValidationReport {
                let read = IndexedRead::asserted(data.clone(), View::Live);
                let report = shapes.validate(read, GraphSelector::Default, options);
                report.expect("a report")
            };
            let start = Instant::now();
            let findings = check(&ValidationOptions::default()).findings.len();
            let took = start.elapsed();
            let memory = most_memory();
            let wait = longest_wait(took, |token| {
                check(&ValidationOptions {
                    cancellation: Some(token),
                    ..ValidationOptions::default()
                })
            });
            println!(
                "| {name} | {} | {findings} | {memory} | {} |",
                shown(took),
                shown(wait)
            );
        }
        println!();
    }
}
