use mere::acquire::remote::{RemoteDataset, RemoteError, Response, Via};
use mere::query::Answer;
use mere_test_suites::{assert_pinned, suite};
use oxrdf::{Dataset, GraphName, NamedNode, Quad};
use sparesults::QueryResultsFormat;

use super::store::Store;
use super::{Expected, HOST, exchanges, grant};
use crate::manifest::{Entry, Index, local, walk};
use crate::rdf::{Fmt, parse_rdf};
use crate::rdfs::PIN;
use crate::sparql::{Got, Table, read_results};
use crate::stand_in::{Operation, Refused, Wire, response};

const FOLDER: &str = "sparql/sparql11/protocol";
const WAYS: [Via; 3] = [Via::Form, Via::Body, Via::Address];
/// The formats of rows that we accept
const FORMATS: [QueryResultsFormat; 3] = [
    QueryResultsFormat::Json,
    QueryResultsFormat::Xml,
    QueryResultsFormat::Tsv,
];

/// The status of a refusal is a part of the answer.
fn told(answer: Result<Response, Refused>) -> Response {
    answer.unwrap_or_else(|(status, reason)| response(status, "text/plain", reason.into_bytes()))
}

fn store(entry: &Entry, index: &Index, format: QueryResultsFormat) -> Store {
    let mut quads = Dataset::new();
    let test = entry.id.trim_matches(['<', '>']);
    let held = index.store(&[NamedNode::new(test).unwrap().into()]);
    for (name, file) in held.graphs {
        let bytes = std::fs::read(file).unwrap();
        let name = GraphName::from(NamedNode::new(name).unwrap());
        for quad in &parse_rdf(Fmt::NTriples, &bytes, HOST).unwrap() {
            let quad = quad.into_owned();
            quads.insert(&Quad::new(
                quad.subject,
                quad.predicate,
                quad.object,
                name.clone(),
            ));
        }
    }
    Store::new(quads, format)
}

impl Expected {
    /// Reads the body without our client.
    fn check_answer(&self, response: &Response) -> Result<(), String> {
        self.check_status(response)?;
        let Some(expected) = self.format.as_deref() else {
            return Ok(());
        };
        let media_type = response.content_type.as_deref().unwrap_or_default();
        let got = match QueryResultsFormat::from_media_type(media_type) {
            Some(format) => read_results(format, &response.body)?,
            None if media_type == "text/turtle" => {
                Got::Graph(parse_rdf(Fmt::Turtle, &response.body, HOST)?)
            },
            None => return Err(format!("a body in {media_type}")),
        };
        self.check_kind(expected, &got)
    }

    fn check_kind(&self, expected: &str, got: &Got) -> Result<(), String> {
        let (kind, value) = match got {
            Got::Boolean(value) => ("boolean", Some(*value)),
            Got::Rows(_) => ("tabular", None),
            Got::Graph(_) => ("RDF", None),
        };
        let right = self.boolean.is_none() || value == self.boolean;
        if kind == expected && right {
            return Ok(());
        }
        Err(format!("{kind} {value:?}, not {expected}"))
    }

    /// What our client makes of the answer.
    fn check_read(&self, answer: Result<Option<Answer>, RemoteError>) -> Result<(), String> {
        let refused = self.statuses == ["4xx"];
        match answer {
            Err(RemoteError::Status(400..=499, _) | RemoteError::DatasetTwice) if refused => Ok(()),
            Err(error) => Err(error.to_string()),
            Ok(_) if refused => Err("accepted".to_owned()),
            Ok(answer) => match (answer, self.format.as_deref()) {
                (None, None) => Ok(()),
                (Some(answer), Some(expected)) => {
                    let got = match answer {
                        Answer::Boolean(value) => Got::Boolean(value),
                        Answer::Rows(_) => Got::Rows(Table {
                            variables: Vec::new(),
                            rows: Vec::new(),
                        }),
                        Answer::Graph(_) => Got::Graph(Dataset::new()),
                    };
                    self.check_kind(expected, &got)
                },
                _ => Err("an answer to an update, or none to a query".to_owned()),
            },
        }
    }
}

/// Sends the same operation with our client. `None` if it has no words for such a request.
fn ours(store: &mut Store, asked: &Wire, via: Via) -> Option<Result<Option<Answer>, RemoteError>> {
    let operation = Operation::read(asked).ok()?;
    let mut address = asked.url.clone();
    address.set_query(None);
    let grant = grant(address.as_str()).with_via(via);
    let dataset = operation.dataset.clone();
    let dataset = dataset.map_or_else(RemoteDataset::default, |dataset| RemoteDataset {
        default: dataset.default,
        named: dataset.named.unwrap_or_default(),
    });
    let request = if operation.updates {
        match grant.update(&operation.text, &dataset) {
            Ok(request) => request,
            Err(error) => return Some(Err(error)),
        }
    } else {
        grant.query(&operation.text, &dataset)
    };
    let wire = Wire::from(&request);
    assert_eq!(Operation::read(&wire).unwrap(), operation);
    let response = told(store.operation(&wire));
    Some(if operation.updates {
        response.check().map(|()| None)
    } else {
        request.answer(&response).map(Some)
    })
}

#[test]
#[ignore = "needs the W3C suites in paredros"]
fn w3c_protocol() {
    let root = suite("rdf-tests");
    assert_pinned(&root, FOLDER, PIN);
    let manifest = root.join(FOLDER).join("manifest.ttl");
    let index = Index::load(&manifest).unwrap();
    let mut entries = Vec::new();
    walk(&manifest, &mut entries).unwrap();
    let mut wrong = Vec::new();
    let (mut right, mut sent, mut wordless) = (0, 0, Vec::new());
    for entry in &entries {
        let id = local(&entry.id).trim_end_matches('>').to_owned();
        let exchanges = exchanges(&index, &entry.id);
        let mut server = store(entry, &index, QueryResultsFormat::Json);
        for exchange in &exchanges {
            let response = told(server.operation(&exchange.wire()));
            match exchange.expected.check_answer(&response) {
                Ok(()) => right += 1,
                Err(why) => wrong.push(format!("the server: {id}: {why}")),
            }
        }
        for (via, format) in WAYS.into_iter().flat_map(|via| FORMATS.map(|f| (via, f))) {
            let boolean =
                |exchange: &super::Exchange| exchange.expected.format.as_deref() == Some("boolean");
            if format == QueryResultsFormat::Tsv && exchanges.iter().any(boolean) {
                continue;
            }
            let mut server = store(entry, &index, format);
            for exchange in &exchanges {
                let Some(answer) = ours(&mut server, &exchange.wire(), via) else {
                    wordless.push(id.clone());
                    continue;
                };
                match exchange.expected.check_read(answer) {
                    Ok(()) => sent += 1,
                    Err(why) => wrong.push(format!("{via:?} {format}: {id}: {why}")),
                }
            }
        }
    }
    wordless.dedup();
    println!(
        "PROTOCOL {} tests, {right} requests of W3C and {sent} of ours",
        entries.len()
    );
    println!(
        "PROTOCOL our client has no words for {}",
        wordless.join(" ")
    );
    assert_eq!(entries.len(), 34);
    assert!(wordless.iter().all(|id| id.starts_with("bad_")));
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
