//! Queries that ask other servers, which the stand-in plays.
#![cfg(feature = "query")]

mod answers;
mod known;
mod queries;
mod random;
mod sending;
#[path = "../stand_in/mod.rs"]
#[allow(dead_code, reason = "the W3C tests use the rest")]
mod stand_in;

use mere::acquire::remote::{Grant, Request, Response};
use mere::dataset::IndexedRead;
use mere::query::{
    Answer, Call, Federated, FederatedError, FederatedOptions, IndexedDataset, Row, View,
    sparql_federated_on,
};
use oxrdf::{NamedNode, Term, Variable};
use oxttl::TriGParser;
use sparesults::QueryResultsFormat;
use spareval::{QueryEvaluationError, QueryResults};
use spargebra::Query;
use stand_in::{Operation, World};

const ONE: &str = "http://one.example/sparql";
const TWO: &str = "http://two.example/sparql";
const DOWN: &str = "http://down.example/sparql";

const PREFIXES: &str = "PREFIX : <http://example.org/> PREFIX one: <http://one.example/>
    PREFIX two: <http://two.example/> PREFIX down: <http://down.example/>
    PREFIX xsd: <http://www.w3.org/2001/XMLSchema#> ";

fn dataset(trig: &str) -> IndexedDataset {
    let text = format!("{PREFIXES} {trig}");
    let quads = TriGParser::new().for_slice(text.as_bytes());
    IndexedDataset::from_quads(quads.map(|quad| (quad.unwrap(), true)))
}

fn world(one: &str, two: &str) -> World {
    let servers = [(ONE, one), (TWO, two)];
    let servers = servers.map(|(name, data)| (name.to_owned(), dataset(data)));
    World::new(servers, QueryResultsFormat::Json)
}

fn grant(server: &str, values: &[&str]) -> Grant {
    let values = values
        .iter()
        .map(|name| Variable::new((*name).to_owned()).unwrap());
    let grant = Grant::new(NamedNode::new(server.to_owned()).unwrap()).unwrap();
    grant.with_values(values)
}

fn granted(grants: &[(&str, &[&str])]) -> FederatedOptions {
    let grants = grants.iter().map(|(server, values)| grant(server, values));
    FederatedOptions {
        grants: grants.collect(),
        ..FederatedOptions::default()
    }
}

fn carried_out(
    here: IndexedDataset,
    query: &str,
    options: FederatedOptions,
    send: &mut dyn FnMut(&Request) -> Result<Response, String>,
) -> Result<Federated, FederatedError> {
    let query = format!("{PREFIXES} {query}");
    let read = IndexedRead::asserted(here, View::Live);
    stand_in::carried_out(sparql_federated_on(read, &query, options)?, send)
}

/// The rows as sorted text.
fn rows(ready: &Federated) -> Vec<String> {
    let answered = ready.answer().unwrap().finish().unwrap();
    let Answer::Rows(rows) = answered.answer else {
        panic!("no rows");
    };
    let names = &rows.variables;
    let bound = |row: &Row| {
        let cells = names.iter().zip(row);
        line(cells.filter_map(|(name, cell)| Some((name, cell.as_ref()?))))
    };
    let mut rows: Vec<_> = rows.rows.iter().map(bound).collect();
    rows.sort();
    rows
}

fn ask(
    world: &World,
    here: &str,
    query: &str,
    options: FederatedOptions,
) -> Result<(Vec<String>, Vec<Call>), FederatedError> {
    let mut send = |request: &Request| world.send(request);
    let ready = carried_out(dataset(here), query, options, &mut send)?;
    Ok((rows(&ready), ready.calls().to_vec()))
}

/// The rows if one evaluator asks each server by itself, for all of its rows.
fn at_once(world: &World, here: &str, query: &Query) -> Result<Vec<String>, QueryEvaluationError> {
    let here = dataset(here);
    let evaluator = world.evaluator();
    let results = evaluator.prepare(query).execute(here.read(View::Live))?;
    let QueryResults::Solutions(solutions) = results else {
        panic!("no rows");
    };
    let mut rows = Vec::new();
    for solution in solutions {
        rows.push(line(solution?.iter()));
    }
    rows.sort();
    Ok(rows)
}

/// One row as text, with its columns in the order of their names.
fn line<'a>(row: impl IntoIterator<Item = (&'a Variable, &'a Term)>) -> String {
    let short = |text: String| {
        let text = text.replace("http://example.org/", ":");
        text.replace("http://www.w3.org/2001/XMLSchema#", "xsd:")
    };
    let cells = row.into_iter();
    let mut cells: Vec<_> = cells
        .map(|(name, value)| format!("{name}={}", short(value.to_string())))
        .collect();
    cells.sort();
    cells.join(" ")
}

/// The queries that were sent, each with its server.
fn sent(world: &World) -> Vec<(String, String)> {
    let asked = world.asked.lock().unwrap();
    let texts = asked.iter().map(|wire| {
        let server = wire.url.host_str().unwrap().to_owned();
        (server, Operation::read(wire).unwrap().text)
    });
    texts.collect()
}

#[test]
fn saved_membership_checks_the_projection_without_contacting_the_server() {
    use mere::query::check_member_query;
    let service = "SERVICE <https://example.org/rdf> { ?member <urn:p> ?hidden }";
    for columns in ["?member", "*", "(?hidden AS ?memberName) ?member"] {
        let query = format!("SELECT {columns} WHERE {{ {service} }}");
        check_member_query(&query, "member").unwrap();
    }
    let projected = format!("SELECT ?member WHERE {{ {service} }}");
    assert!(check_member_query(&projected, "hidden").is_err());
    assert!(check_member_query("ASK { ?member ?p ?o }", "member").is_err());
    assert!(check_member_query("SELECT", "member").is_err());
}
