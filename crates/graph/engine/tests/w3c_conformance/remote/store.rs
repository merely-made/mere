//! A server that holds graphs. It can be changed by both protocols.

use std::collections::HashSet;

use mere::acquire::remote::Response;
use mere::query::{IndexedDataset, UpdateOptions, UpdateStep, View, sparql_update_on};
use oxrdf::{Dataset, GraphName, NamedNode, Quad};
use oxrdfio::{RdfFormat, RdfParser, RdfSerializer};
use sparesults::QueryResultsFormat;
use spareval::QueryEvaluator;
use spargebra::{GraphUpdateOperation, SparqlParser};
use url::Url;

use crate::stand_in::{Operation, Refused, Wire, answered, refused, response};

const TURTLE: &str = "text/turtle";

pub(super) struct Store {
    pub(super) quads: Dataset,
    /// Also those without a statement
    graphs: HashSet<GraphName>,
    /// The only one that it writes rows in
    format: QueryResultsFormat,
    made: usize,
}

fn done(status: u16) -> Response {
    Response {
        status,
        ..Response::default()
    }
}

fn node(iri: &str) -> Result<NamedNode, Refused> {
    NamedNode::new(iri).map_err(|error| (400, error.to_string()))
}

/// Whether the client reads this. One that says nothing about it reads everything.
fn accepts(wire: &Wire, media_type: &str) -> Result<(), Refused> {
    let accepted = wire.header("accept").unwrap_or("*/*");
    let name = |text: &str| text.split(';').next().unwrap().trim().to_owned();
    let mut ranges = accepted.split(',').map(name);
    if ranges.any(|range| range == "*/*" || range == name(media_type)) {
        return Ok(());
    }
    refused(406, accepted)
}

impl Store {
    pub(super) fn new(quads: Dataset, format: QueryResultsFormat) -> Self {
        let graphs = quads.iter().map(|quad| quad.graph_name.into_owned());
        Self {
            graphs: graphs.collect(),
            quads,
            format,
            made: 0,
        }
    }

    fn held(&self) -> IndexedDataset {
        IndexedDataset::from_quads(self.quads.iter().map(|quad| (quad.into_owned(), true)))
    }

    /// The SPARQL Protocol
    pub(super) fn operation(&mut self, wire: &Wire) -> Result<Response, Refused> {
        let operation = Operation::read(wire)?;
        let mut address = wire.url.clone();
        address.set_query(None);
        if operation.updates {
            self.update(&operation, &address)?;
            return Ok(done(204));
        }
        let query = operation.query(&address)?;
        let held = self.held();
        let results = QueryEvaluator::new()
            .prepare(&query)
            .execute(held.read(View::Live))
            .map_err(|error| (500, error.to_string()))?;
        let answer = answered(results, self.format);
        accepts(wire, answer.content_type.as_deref().unwrap())?;
        Ok(answer)
    }

    fn update(&mut self, operation: &Operation, address: &Url) -> Result<(), Refused> {
        let parser = SparqlParser::new().with_base_iri(address.as_str()).unwrap();
        let update = parser.parse_update(&operation.text);
        let mut update = update.map_err(|error| (400, error.to_string()))?;
        for part in &mut update.operations {
            if let (GraphUpdateOperation::DeleteInsert { using, .. }, Some(_)) =
                (part, &operation.dataset)
            {
                if using.is_some() {
                    return refused(400, "the text names its graphs too");
                }
                using.clone_from(&operation.dataset);
            }
        }
        let options = UpdateOptions::default();
        let step = sparql_update_on(self.held(), &update.to_string(), options);
        let UpdateStep::Ready(changes) = step.map_err(|error| (500, error.to_string()))? else {
            return refused(403, "it loads nothing");
        };
        for quad in &changes.withdrawn {
            self.quads.remove(quad);
        }
        self.quads.extend(&changes.asserted);
        let created = changes.graphs_created.into_iter();
        self.graphs.extend(created.map(GraphName::from));
        for name in changes.graphs_dropped {
            self.graphs.remove(&name.into());
        }
        Ok(())
    }

    /// The Graph Store Protocol, for a store at this address
    pub(super) fn graph(&mut self, address: &Url, wire: &Wire) -> Result<Response, Refused> {
        let pairs: Vec<_> = wire.url.query_pairs().collect();
        let graph = match &pairs[..] {
            [] if wire.url == *address && wire.method == "POST" => {
                self.made += 1;
                let name = node(&format!("{address}/new/{}", self.made))?;
                self.change(wire, &name.clone().into())?;
                return Ok(Response {
                    location: Some(name.into_string()),
                    ..done(201)
                });
            },
            [] => node(wire.url.as_str())?.into(),
            [(key, value)] if key == "default" && value.is_empty() => GraphName::DefaultGraph,
            [(key, value)] if key == "graph" => node(value)?.into(),
            _ => return refused(400, "not one graph"),
        };
        let there = graph.is_default_graph() || self.graphs.contains(&graph);
        match wire.method.as_str() {
            "GET" | "HEAD" | "DELETE" if !there => refused(404, "no such graph"),
            "GET" | "HEAD" => {
                accepts(wire, TURTLE)?;
                let mut body = Vec::new();
                if wire.method == "GET" {
                    let mut writer = RdfSerializer::from_format(RdfFormat::Turtle).for_writer(body);
                    for quad in self.quads.quads_for_graph_name(&graph) {
                        writer
                            .serialize_triple(oxrdf::TripleRef::from(quad))
                            .unwrap();
                    }
                    body = writer.finish().unwrap();
                }
                Ok(response(200, "text/turtle; charset=utf-8", body))
            },
            "DELETE" => {
                self.clear(&graph);
                self.graphs.remove(&graph);
                Ok(done(204))
            },
            "PUT" | "POST" => {
                self.change(wire, &graph)?;
                Ok(done(if there { 204 } else { 201 }))
            },
            other => refused(405, other),
        }
    }

    fn change(&mut self, wire: &Wire, graph: &GraphName) -> Result<(), Refused> {
        let quads = statements(wire, graph)?;
        if wire.method == "PUT" {
            self.clear(graph);
        }
        self.quads.extend(quads);
        self.graphs.insert(graph.clone());
        Ok(())
    }

    fn clear(&mut self, graph: &GraphName) {
        let quads = self.quads.iter();
        let rest = quads.filter(|quad| quad.graph_name != graph.as_ref());
        self.quads = rest.collect();
    }
}

pub(super) fn statements(wire: &Wire, graph: &GraphName) -> Result<Vec<Quad>, Refused> {
    let media_type = wire.media_type()?;
    let text = wire.text()?;
    if media_type != "multipart/form-data" {
        return parsed(media_type, text, graph);
    }
    let content_type = wire.header("content-type").unwrap();
    let Some((_, boundary)) = content_type.split_once("boundary=") else {
        return refused(400, "no boundary");
    };
    let mut quads = Vec::new();
    for part in text.split(&format!("--{boundary}")) {
        let Some((headers, body)) = part.split_once("\r\n\r\n") else {
            continue;
        };
        let mut lines = headers.lines();
        let Some(content_type) = lines.find_map(|line| line.strip_prefix("Content-Type: ")) else {
            return refused(415, "a part without a content type");
        };
        quads.extend(parsed(content_type, body, graph)?);
    }
    Ok(quads)
}

fn parsed(media_type: &str, text: &str, graph: &GraphName) -> Result<Vec<Quad>, Refused> {
    let Some(format) = RdfFormat::from_media_type(media_type) else {
        return refused(415, media_type);
    };
    let mut parser = RdfParser::from_format(format);
    if let GraphName::NamedNode(name) = graph {
        parser = parser.with_base_iri(name.as_str()).unwrap();
    }
    let parser = parser
        .rename_blank_nodes()
        .with_default_graph(graph.clone());
    let quads = parser.for_slice(text).collect::<Result<_, _>>();
    quads.map_err(|error| (400, error.to_string()))
}
