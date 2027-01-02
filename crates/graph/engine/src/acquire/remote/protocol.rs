//! The two operations of the SPARQL Protocol.

use oxrdf::NamedNode;
use oxrdfio::JsonLdProfileSet;
use spargebra::SparqlParser;
use spargebra::update::UpdateOperation;
use url::form_urlencoded::byte_serialize;

use super::{Grant, Method, RemoteError, Request, Wants};
use crate::acquire::negotiate::{AcceptEntry, AcceptPolicy};
use crate::formats::RdfFormat;

/// CSV has no types, so it is not asked for.
const RESULTS: &str = "application/sparql-results+json, application/sparql-results+xml;q=0.9, \
                       text/tab-separated-values;q=0.5";

/// How a query travels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Via {
    /// As a form. Every server reads it, and no value ends up in an address that somebody logs.
    #[default]
    Form,
    /// As the body itself.
    Body,
    /// In the address. An update goes as a form then.
    Address,
}

/// The graphs of the server that a query is about. They replace the ones that its text names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RemoteDataset {
    pub default: Vec<NamedNode>,
    pub named: Vec<NamedNode>,
}

struct Operation {
    /// The names of the parameters: the text, the default graphs and the named ones.
    parameters: [&'static str; 3],
    media_type: &'static str,
}

const QUERY: Operation = Operation {
    parameters: ["query", "default-graph-uri", "named-graph-uri"],
    media_type: "application/sparql-query",
};

const UPDATE: Operation = Operation {
    parameters: ["update", "using-graph-uri", "using-named-graph-uri"],
    media_type: "application/sparql-update",
};

impl Grant {
    /// Sends all of the text. It may have words that only this server knows.
    #[must_use]
    pub fn query(&self, query: &str, dataset: &RemoteDataset) -> Request {
        let wants = wants(query);
        let graph = graph_media_types();
        let accept = match wants {
            Wants::Results => RESULTS.to_owned(),
            Wants::Graph => graph,
            _ => format!("{RESULTS}, {graph}"),
        };
        self.operation(&QUERY, query, dataset, self.via, Some(accept), wants)
    }

    pub fn update(&self, update: &str, dataset: &RemoteDataset) -> Result<Request, RemoteError> {
        self.check_writing()?;
        if *dataset != RemoteDataset::default() && names_graphs(update) {
            return Err(RemoteError::DatasetTwice);
        }
        let via = match self.via {
            Via::Address => Via::Form,
            via => via,
        };
        Ok(self.operation(&UPDATE, update, dataset, via, None, Wants::Nothing))
    }

    fn operation(
        &self,
        operation: &Operation,
        text: &str,
        dataset: &RemoteDataset,
        via: Via,
        accept: Option<String>,
        wants: Wants,
    ) -> Request {
        let [name, default, named] = operation.parameters;
        let default = dataset.default.iter().map(|graph| (default, graph));
        let named = dataset.named.iter().map(|graph| (named, graph));
        let graphs = default
            .chain(named)
            .map(|(name, graph)| (name, graph.as_str()));
        let all = [(name, text)].into_iter().chain(graphs.clone());
        let (method, added, content_type, body) = match via {
            Via::Form => (
                Method::Post,
                String::new(),
                Some("application/x-www-form-urlencoded"),
                pairs(all).into_bytes(),
            ),
            Via::Body => (
                Method::Post,
                pairs(graphs),
                Some(operation.media_type),
                text.as_bytes().to_vec(),
            ),
            Via::Address => (Method::Get, pairs(all), None, Vec::new()),
        };
        Request {
            endpoint: self.endpoint.clone(),
            method,
            url: self.address(&added),
            accept,
            content_type,
            body,
            wants,
        }
    }
}

/// JSON-LD comes last, since its contexts may be somewhere else.
pub(super) fn graph_media_types() -> String {
    let json_ld = RdfFormat::JsonLd {
        profile: JsonLdProfileSet::empty(),
    };
    let entries = [
        (RdfFormat::Turtle, 1000),
        (RdfFormat::NTriples, 900),
        (RdfFormat::RdfXml, 800),
        (json_ld, 500),
    ];
    let entries = entries.map(|(format, q_milli)| AcceptEntry { format, q_milli });
    AcceptPolicy {
        entries: entries.into(),
    }
    .header_value()
}

/// A space is `%20` in an address and in a form. `+` only is one in a form.
pub(super) fn encoded(text: &str) -> String {
    byte_serialize(text.as_bytes())
        .collect::<String>()
        .replace('+', "%20")
}

fn pairs<'a>(pairs: impl Iterator<Item = (&'a str, &'a str)>) -> String {
    pairs
        .map(|(name, value)| format!("{name}={}", encoded(value)))
        .collect::<Vec<_>>()
        .join("&")
}

/// What the first word after the declarations asks for. A server's own prefixes and functions are no error here.
fn wants(query: &str) -> Wants {
    let mut rest = query;
    loop {
        rest = rest.trim_start();
        if let Some(comment) = rest.strip_prefix('#') {
            rest = comment
                .split_once(['\n', '\r'])
                .map_or("", |(_, after)| after);
            continue;
        }
        let end = rest
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(rest.len());
        let (word, after) = rest.split_at(end);
        let declared = match word.to_ascii_uppercase().as_str() {
            "SELECT" | "ASK" => return Wants::Results,
            "CONSTRUCT" | "DESCRIBE" => return Wants::Graph,
            "BASE" | "PREFIX" => after.split_once('>'),
            "VERSION" => after
                .trim_start()
                .strip_prefix(['"', '\''])
                .and_then(|version| version.split_once(['"', '\''])),
            _ => None,
        };
        match declared {
            Some((_, after)) => rest = after,
            None => return Wants::Either,
        }
    }
}

fn names_graphs(update: &str) -> bool {
    SparqlParser::new()
        .parse_update(update)
        .is_ok_and(|update| {
            update.operations.iter().any(|operation| {
                matches!(
                    operation,
                    UpdateOperation::DeleteInsert(op) if op.using.is_some()
                )
            })
        })
}
