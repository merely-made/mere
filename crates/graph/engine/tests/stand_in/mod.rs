//! SPARQL servers for the tests. They read a request by the rules of its protocol alone, and nothing goes over a
//! network.

use std::collections::BTreeMap;
use std::io;
use std::sync::{Arc, Mutex};

use mere::acquire::remote::{Request, Response};
use mere::query::{Federated, FederatedError, FederatedStep, IndexedDataset, View};
use oxiri::Iri;
use oxrdf::NamedNode;
use oxrdfio::{RdfFormat, RdfSerializer};
use sparesults::{QueryResultsFormat, QueryResultsSerializer};
use spareval::{DefaultServiceHandler, QueryEvaluator, QueryResults, QuerySolutionIter};
use spargebra::algebra::{QueryDatasetSpecification, QueryExpression};
use spargebra::{Query, SparqlParser};
use url::Url;

/// Goes through all steps of a query.
pub fn carried_out(
    mut step: FederatedStep,
    send: &mut dyn FnMut(&Request) -> Result<Response, String>,
) -> Result<Federated, FederatedError> {
    loop {
        match step {
            FederatedStep::Ready(ready) => return Ok(ready),
            FederatedStep::Needs(paused) => {
                let responses: Vec<_> = paused.requests().map(&mut *send).collect();
                step = paused.resume(responses)?;
            },
        }
    }
}

/// A request as a server sees it.
#[derive(Clone, Debug)]
pub struct Wire {
    pub method: String,
    pub url: Url,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl From<&Request> for Wire {
    fn from(request: &Request) -> Self {
        let content_type = request.content_type.map(str::to_owned);
        let headers = [
            ("accept", request.accept.clone()),
            ("content-type", content_type),
        ];
        Self {
            method: request.method.as_str().to_owned(),
            url: Url::parse(&request.url).unwrap(),
            headers: headers
                .into_iter()
                .filter_map(|(name, value)| Some((name.to_owned(), value?)))
                .collect(),
            body: request.body.clone(),
        }
    }
}

/// An HTTP status, and why.
pub type Refused = (u16, String);

pub fn refused<T>(status: u16, reason: &str) -> Result<T, Refused> {
    Err((status, reason.to_owned()))
}

impl Wire {
    pub fn header(&self, name: &str) -> Option<&str> {
        let mut headers = self.headers.iter();
        let (_, value) = headers.find(|(n, _)| n.eq_ignore_ascii_case(name))?;
        Some(value)
    }

    /// The media type of the body, for text in UTF-8.
    pub fn media_type(&self) -> Result<&str, Refused> {
        let Some(value) = self.header("content-type") else {
            return refused(415, "no content type");
        };
        let mut parts = value.split(';').map(str::trim);
        let media_type = parts.next().unwrap_or_default();
        let charset = parts.find_map(|part| part.strip_prefix("charset="));
        if charset.is_some_and(|charset| !charset.eq_ignore_ascii_case("utf-8")) {
            return refused(415, "not UTF-8");
        }
        Ok(media_type)
    }

    pub fn text(&self) -> Result<&str, Refused> {
        std::str::from_utf8(&self.body).map_err(|error| (400, error.to_string()))
    }
}

/// What a request asks a SPARQL server to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Operation {
    pub updates: bool,
    pub text: String,
    /// The graphs that the request names.
    pub dataset: Option<QueryDatasetSpecification>,
}

impl Operation {
    pub fn read(wire: &Wire) -> Result<Self, Refused> {
        let mut pairs: Vec<(String, String)> = wire.url.query_pairs().into_owned().collect();
        let mut direct = None;
        match wire.method.as_str() {
            "GET" => {},
            "POST" => match wire.media_type()? {
                "application/x-www-form-urlencoded" => {
                    let text = wire.text()?;
                    pairs.extend(url::form_urlencoded::parse(text.as_bytes()).into_owned());
                },
                "application/sparql-query" => direct = Some(false),
                "application/sparql-update" => direct = Some(true),
                other => return refused(415, other),
            },
            other => return refused(405, other),
        }
        let values = |name: &str| -> Vec<&str> {
            let pairs = pairs.iter().filter(|(n, _)| n == name);
            pairs.map(|(_, value)| value.as_str()).collect()
        };
        let (queries, updates) = (values("query"), values("update"));
        let (updates, text) = match (direct, &queries[..], &updates[..]) {
            (Some(updates), [], []) => (updates, wire.text()?),
            (None, [query], []) => (false, *query),
            (None, [], [update]) if wire.method == "POST" => (true, *update),
            _ => return refused(400, "not one query, and not one update"),
        };
        let names = match updates {
            false => ["default-graph-uri", "named-graph-uri"],
            true => ["using-graph-uri", "using-named-graph-uri"],
        };
        let [default, named] = names.map(|name| {
            let names = values(name)
                .into_iter()
                .map(|n| NamedNode::new(n.to_owned()));
            names.collect::<Result<Vec<_>, _>>()
        });
        let default = default.map_err(|error| (400, error.to_string()))?;
        let named = named.map_err(|error| (400, error.to_string()))?;
        let dataset = QueryDatasetSpecification {
            default,
            named: Some(named),
        };
        let given = names.iter().any(|name| !values(name).is_empty());
        Ok(Self {
            updates,
            text: text.to_owned(),
            dataset: given.then_some(dataset),
        })
    }

    pub fn query(&self, address: &Url) -> Result<Query, Refused> {
        let parser = SparqlParser::new().with_base_iri(address.as_str()).unwrap();
        let query = parser.parse_query(&self.text);
        let mut query = query.map_err(|error| (400, error.to_string()))?;
        if self.dataset.is_some() {
            let dataset = match &mut query {
                Query::Select(q) => &mut q.dataset,
                Query::Construct(q) => &mut q.dataset,
                Query::Ask(q) => &mut q.dataset,
                Query::Describe(q) => &mut q.dataset,
            };
            dataset.clone_from(&self.dataset);
        }
        Ok(query)
    }
}

pub fn response(status: u16, content_type: &str, body: Vec<u8>) -> Response {
    Response {
        status,
        content_type: Some(content_type.to_owned()),
        location: None,
        body,
    }
}

pub fn answered(results: QueryResults<'_>, format: QueryResultsFormat) -> Response {
    let serializer = QueryResultsSerializer::from_format(format);
    let body = match results {
        QueryResults::Boolean(value) => serializer
            .serialize_boolean_to_writer(Vec::new(), value)
            .unwrap(),
        QueryResults::Solutions(solutions) => {
            let variables = solutions.variables().to_vec();
            let mut writer = serializer
                .serialize_solutions_to_writer(Vec::new(), variables)
                .unwrap();
            for solution in solutions {
                writer.serialize(&solution.unwrap()).unwrap();
            }
            writer.finish().unwrap()
        },
        QueryResults::Graph(triples) => {
            let mut writer = RdfSerializer::from_format(RdfFormat::Turtle).for_writer(Vec::new());
            for triple in triples {
                writer.serialize_triple(&triple.unwrap()).unwrap();
            }
            return response(
                200,
                &RdfFormat::Turtle.media_type(),
                writer.finish().unwrap(),
            );
        },
    };
    response(200, format.media_type(), body)
}

/// Some servers that can only be asked. The evaluator can also ask them by itself, which gives an answer to compare
/// with.
#[derive(Clone)]
pub struct World {
    servers: Arc<BTreeMap<String, IndexedDataset>>,
    format: QueryResultsFormat,
    /// Every request, and those that had no server.
    pub asked: Arc<Mutex<Vec<Wire>>>,
}

impl World {
    pub fn new(
        servers: impl IntoIterator<Item = (String, IndexedDataset)>,
        format: QueryResultsFormat,
    ) -> Self {
        Self {
            servers: Arc::new(servers.into_iter().collect()),
            format,
            asked: Arc::default(),
        }
    }

    pub fn send(&self, request: &Request) -> Result<Response, String> {
        let wire = Wire::from(request);
        self.asked.lock().unwrap().push(wire.clone());
        let mut address = wire.url.clone();
        address.set_query(None);
        let Some(dataset) = self.servers.get(address.as_str()) else {
            return Err("no such host".to_owned());
        };
        let answer = Operation::read(&wire).and_then(|operation| {
            if operation.updates {
                return refused(403, "read only");
            }
            let query = operation.query(&address)?;
            let results = self
                .evaluator()
                .prepare(&query)
                .execute(dataset.read(View::Live));
            let results = results.map_err(|error| (500, error.to_string()))?;
            Ok(answered(results, self.format))
        });
        Ok(answer
            .unwrap_or_else(|(status, reason)| response(status, "text/plain", reason.into_bytes())))
    }

    pub fn evaluator(&self) -> QueryEvaluator {
        QueryEvaluator::new().with_default_service_handler(self.clone())
    }
}

impl DefaultServiceHandler for World {
    type Error = io::Error;

    fn handle(
        &self,
        server: &NamedNode,
        pattern: &QueryExpression,
        base_iri: Option<&Iri<oxstr::OxString>>,
    ) -> io::Result<QuerySolutionIter<'static>> {
        let Some(dataset) = self.servers.get(server.as_str()) else {
            return Err(io::Error::other("no such host"));
        };
        let query = Query::Select(spargebra::query::SelectQuery {
            dataset: None,
            expression: pattern.clone(),
            base_iri: base_iri.cloned(),
        });
        let results = self
            .evaluator()
            .prepare(&query)
            .execute(dataset.read(View::Live));
        let QueryResults::Solutions(solutions) = results.map_err(io::Error::other)? else {
            unreachable!("it is a SELECT");
        };
        let variables = solutions.variables().into();
        let rows: Vec<_> = solutions
            .collect::<Result<_, _>>()
            .map_err(io::Error::other)?;
        Ok(QuerySolutionIter::new(variables, rows.into_iter().map(Ok)))
    }
}
