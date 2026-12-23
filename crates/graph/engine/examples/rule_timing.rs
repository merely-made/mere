//! Times a rule pack over a made-up graph, and edits to it: `rule_timing <rdfs|owl> <library|ladder> <n>`.
//!
//! `rule_timing <rules.srl> <data.nt> <edits.txt>` times other rules and data. The edits are N-Triples
//! lines, each withdrawn and put back, in groups that start with a `# name` line.

use std::fmt::Write;
use std::time::Instant;

use mere::dataset::View;
use mere::profile::load::Limits;
use mere::profile::load_local_rule_shape_selection;
use mere::rules::{Closure, EvalOptions, RuleGraphScope};

const LENS: &str = include_str!("../tests/fixtures/rdfs-lens.toml");
const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const RDFS: &str = "http://www.w3.org/2000/01/rdf-schema#";
const OWL: &str = "http://www.w3.org/2002/07/owl#";

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [pack, shape, size] = args.as_slice() else {
        panic!("rule_timing <rdfs|owl> <library|ladder> <n>")
    };
    if !["rdfs", "owl"].contains(&pack.as_str()) {
        return files(pack, shape, size);
    }
    let size = size.parse().expect("a count");
    let text = match shape.as_str() {
        "ladder" => ladder(size),
        _ => library(size),
    };
    let lens = match pack.as_str() {
        "owl" => LENS
            .replace("rdfs = true", "rdfs = false")
            .replace("owl2-rl = false", "owl2-rl = true"),
        _ => LENS.to_owned(),
    };
    let bytes = eidetic::pack::compile_authored(&lens).unwrap().1;
    let selected = load_local_rule_shape_selection(&bytes, &Limits::default()).unwrap();
    let rules = &selected.rules[0].set;
    let data = mere::parse_ntriples(&text, None).unwrap();
    let held = data.quads(View::Live).count();
    let options = EvalOptions::default();

    let start = Instant::now();
    let mut closure =
        Closure::run(&data, rules, &RuleGraphScope::default(), &options, None).unwrap();
    let took = start.elapsed();
    let facts = closure.quads().count();
    println!("{pack} {shape}: held {held}, derived {facts}, full run {took:.2?}");
    let start = Instant::now();
    let premises: usize = closure
        .facts()
        .map(|fact| fact.support.premises.len())
        .sum();
    println!(
        "spelling out every kept proof: {premises} premises, {:.2?}",
        start.elapsed()
    );

    let edits = [
        (
            "link",
            ["urn:e:i7", "urn:e:p3", "urn:e:i500"].map(String::from),
        ),
        (
            "subclass",
            [
                "urn:e:C39".into(),
                format!("{RDFS}subClassOf"),
                "urn:e:New".into(),
            ],
        ),
        (
            "root subclass",
            [
                "urn:e:C0".into(),
                format!("{RDFS}subClassOf"),
                "urn:e:Top".into(),
            ],
        ),
    ];
    for (name, [subject, predicate, object]) in edits {
        let row = format!("<{subject}> <{predicate}> <{object}> .\n");
        let row: Vec<_> = mere::parse_ntriples(&row, None)
            .unwrap()
            .quads(View::Live)
            .collect();
        for round in 0..4 {
            let start = Instant::now();
            let (next, added) = closure.apply([], &row, &options, None).unwrap();
            let adding = start.elapsed();
            let start = Instant::now();
            let (next, removed) = next.apply(&row, [], &options, None).unwrap();
            let removing = start.elapsed();
            closure = next;
            if round > 0 {
                println!(
                    "{name}: add {adding:.2?} ({} facts), withdraw {removing:.2?} ({} facts)",
                    added.added.len(),
                    removed.removed.len()
                );
            }
        }
        assert_eq!(
            closure.quads().count(),
            facts,
            "withdrawing restores the closure"
        );
    }
    let goal = closure.quads().last().expect("a derived fact");
    let start = Instant::now();
    let routes = closure.routes(&goal, 64).unwrap();
    println!(
        "routes of one fact: {} (complete: {}), {:.2?}",
        routes.supports.len(),
        routes.complete,
        start.elapsed()
    );
}

fn files(rules: &str, data: &str, edits: &str) {
    let read = |path| std::fs::read_to_string(path).unwrap();
    let rules = mere::rules::admit(&read(rules), None).unwrap();
    let data = mere::parse_ntriples(&read(data), None).unwrap();
    let options = EvalOptions::default();
    let start = Instant::now();
    let mut closure =
        Closure::run(&data, &rules, &RuleGraphScope::default(), &options, None).unwrap();
    let took = start.elapsed();
    let new = |closure: &Closure| {
        let held: std::collections::HashSet<_> = data.quads(View::Live).collect();
        closure.quads().filter(|quad| !held.contains(quad)).count()
    };
    let facts = new(&closure);
    println!("full run {took:.2?}, derived and not held {facts}");
    for group in read(edits).split("# ").skip(1) {
        let (name, lines) = group.split_once('\n').unwrap();
        let (mut out, mut back, mut moved) = (Vec::new(), Vec::new(), Vec::new());
        for line in lines.lines() {
            let row: Vec<_> = mere::parse_ntriples(line, None)
                .unwrap()
                .quads(View::Live)
                .collect();
            let start = Instant::now();
            let (next, changes) = closure.apply(&row, [], &options, None).unwrap();
            out.push(start.elapsed());
            moved.push(changes.removed.len());
            let start = Instant::now();
            closure = next.apply([], &row, &options, None).unwrap().0;
            back.push(start.elapsed());
        }
        let middle = out.len() / 2;
        out.sort_unstable();
        back.sort_unstable();
        moved.sort_unstable();
        println!(
            "{name}: withdraw {:.2?}, add {:.2?}, facts {}",
            out[middle], back[middle], moved[middle]
        );
    }
    assert_eq!(new(&closure), facts, "putting everything back restores the closure");
}

fn statement(text: &mut String, subject: &str, predicate: &str, object: &str) {
    writeln!(text, "<{subject}> <{predicate}> <{object}> .").unwrap();
}

/// Two nodes a level, each linked to both of the next, by one transitive property.
fn ladder(levels: usize) -> String {
    let mut text = String::new();
    let transitive = format!("{OWL}TransitiveProperty");
    statement(&mut text, "urn:e:reach", &format!("{RDF}type"), &transitive);
    for level in 0..levels {
        for from in 0..2 {
            for to in 0..2 {
                let (from, to) = (
                    format!("urn:e:{level}_{from}"),
                    format!("urn:e:{}_{to}", level + 1),
                );
                statement(&mut text, &from, "urn:e:reach", &to);
            }
        }
    }
    text
}

/// Forty classes in a tree, twenty properties under five parents, and items with types and links.
fn library(statements: usize) -> String {
    let mut text = String::new();
    let mut add = |subject: String, predicate: String, object: String| {
        statement(&mut text, &subject, &predicate, &object);
    };
    let e = "urn:e:";
    for i in 1..40 {
        add(
            format!("{e}C{i}"),
            format!("{RDFS}subClassOf"),
            format!("{e}C{}", (i - 1) / 3),
        );
    }
    for i in 0..20 {
        let property = format!("{e}p{i}");
        add(
            property.clone(),
            format!("{RDFS}subPropertyOf"),
            format!("{e}P{}", i % 5),
        );
        add(
            property.clone(),
            format!("{RDFS}domain"),
            format!("{e}C{}", i + 1),
        );
        add(property, format!("{RDFS}range"), format!("{e}C{}", i + 15));
    }
    add(
        format!("{e}partOf"),
        format!("{RDF}type"),
        format!("{OWL}TransitiveProperty"),
    );
    add(
        format!("{e}p1"),
        format!("{OWL}inverseOf"),
        format!("{e}q1"),
    );
    add(
        format!("{e}p2"),
        format!("{RDF}type"),
        format!("{OWL}SymmetricProperty"),
    );
    let items = statements / 5;
    for i in 0..items {
        let item = format!("{e}i{i}");
        add(
            item.clone(),
            format!("{RDF}type"),
            format!("{e}C{}", i % 40),
        );
        for k in 0..3 {
            add(
                item.clone(),
                format!("{e}p{}", (i + k * 7) % 20),
                format!("{e}i{}", (i * 31 + k * 977 + 1) % items),
            );
        }
        if i % 5 != 0 {
            add(item, format!("{e}partOf"), format!("{e}i{}", i - 1));
        }
    }
    text
}
