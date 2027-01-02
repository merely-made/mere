use mere::acquire::remote::{GraphChange, Request, Response, StoredGraph};
use mere::query::Answer;
use mere_test_suites::{assert_pinned, suite};
use oxrdf::{Dataset, GraphName, NamedNode, Triple};
use sparesults::QueryResultsFormat;
use url::Url;

use super::store::{Store, statements};
use super::{Exchange, HOST, exchanges, grant};
use crate::manifest::{Index, local, walk};
use crate::rdf::{Fmt, dataset_of, isomorphic, parse_rdf};
use crate::rdfs::PIN;
use crate::stand_in::{Refused, Wire, response};

const FOLDER: &str = "sparql/sparql11/graph-store-protocol";
/// The manifest has this test, and leaves it out of its list.
const UNLISTED: &str = "head_non_existing_direct";

/// What came back, and its graph if our client has read it.
type Answered = (Response, Option<Dataset>);

struct Client {
    store: Store,
    address: Url,
    ours: bool,
}

impl Client {
    fn new(ours: bool) -> Self {
        Self {
            store: Store::new(Dataset::new(), QueryResultsFormat::Json),
            address: Url::parse(&format!("{HOST}/gsp")).unwrap(),
            ours,
        }
    }

    fn send(&mut self, wire: &Wire) -> Response {
        let answer: Result<_, Refused> = self.store.graph(&self.address, wire);
        answer.unwrap_or_else(|(status, why)| response(status, "text/plain", why.into_bytes()))
    }

    fn carry_out(&mut self, wire: &Wire) -> Answered {
        if !self.ours {
            return (self.send(wire), None);
        }
        let request = same_request(&self.address, wire);
        let response = self.send(&Wire::from(&request));
        let graph = match request.answer(&response) {
            Ok(Answer::Graph(graph)) if wire.method == "GET" => Some(dataset_of(&graph)),
            _ => None,
        };
        (response, graph)
    }
}

/// Our client's request for the same.
fn same_request(address: &Url, wire: &Wire) -> Request {
    let (server, graph) = match wire.url.query_pairs().next() {
        None => (&wire.url, StoredGraph::Direct),
        Some((key, _)) if key == "default" => (address, StoredGraph::Default),
        Some((_, name)) => {
            let name = NamedNode::new(name.into_owned()).unwrap();
            (address, StoredGraph::Named(name))
        },
    };
    let grant = grant(server.as_str());
    let triples = || -> Vec<Triple> {
        let quads = statements(wire, &GraphName::DefaultGraph).unwrap();
        quads.into_iter().map(Triple::from).collect()
    };
    let change = match wire.method.as_str() {
        "GET" => return grant.read_graph(&graph),
        "HEAD" => return grant.look_for_graph(&graph),
        "DELETE" => grant.change_graph(&graph, GraphChange::Delete),
        "PUT" => grant.change_graph(&graph, GraphChange::Replace(&triples())),
        "POST" => grant.change_graph(&graph, GraphChange::Add(&triples())),
        other => panic!("{other}"),
    };
    change.unwrap()
}

fn check(exchange: &Exchange, (response, read): &Answered, ours: bool) -> Result<(), String> {
    exchange.expected.check_status(response)?;
    let Some(expected) = &exchange.expected.body else {
        return Ok(());
    };
    let expected = parse_rdf(Fmt::Turtle, expected.as_bytes(), HOST)?;
    let got = if ours {
        read.clone().ok_or("our client can't read it")?
    } else {
        parse_rdf(Fmt::Turtle, &response.body, HOST)?
    };
    if isomorphic(got, expected) {
        Ok(())
    } else {
        Err("another graph".to_owned())
    }
}

fn run(exchanges: Vec<Exchange>, ours: bool) -> Result<usize, String> {
    let mut client = Client::new(ours);
    let mut places: Vec<(String, String)> = Vec::new();
    let count = exchanges.len();
    for (at, mut exchange) in exchanges.into_iter().enumerate() {
        for (name, address) in &places {
            exchange.path = exchange.path.replace(name, address);
        }
        let answered = client.carry_out(&exchange.wire());
        check(&exchange, &answered, ours).map_err(|why| format!("request {}: {why}", at + 1))?;
        if let Some(name) = exchange.expected.location.clone() {
            places.push((name, answered.0.location.ok_or("no address")?));
        }
    }
    Ok(count)
}

#[test]
#[ignore = "needs the W3C suites in paredros"]
fn w3c_graph_store_protocol() {
    let root = suite("rdf-tests");
    assert_pinned(&root, FOLDER, PIN);
    let mut entries = Vec::new();
    walk(&root.join(FOLDER).join("manifest.ttl"), &mut entries).unwrap();
    let mut tests: Vec<_> = entries
        .iter()
        .map(|entry| (entry.id.clone(), entry.manifest.clone()))
        .collect();
    let direct = tests
        .iter()
        .find(|(id, _)| id.ends_with("head_existing_direct>"));
    let (id, manifest) = direct.unwrap().clone();
    let unlisted = id.replace("head_existing_direct", UNLISTED);
    assert!(tests.iter().all(|(id, _)| *id != unlisted));
    tests.push((unlisted, manifest));

    let mut wrong = Vec::new();
    let mut counts = [0, 0];
    for (id, manifest) in &tests {
        let index = Index::load(manifest).unwrap();
        for ours in [false, true] {
            match run(exchanges(&index, id), ours) {
                Ok(requests) => counts[usize::from(ours)] += requests,
                Err(why) => {
                    let who = if ours { "our client" } else { "the server" };
                    wrong.push(format!("{who}: {}: {why}", local(id)));
                },
            }
        }
    }
    let [theirs, ours] = counts;
    println!(
        "GRAPH-STORE {} tests, {theirs} requests of W3C and {ours} of ours",
        tests.len()
    );
    assert_eq!(tests.len(), 14);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
