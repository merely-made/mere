//! The operations of the Graph Store Protocol.

use std::fmt::Write as _;

use oxrdf::{NamedNode, Triple};

use super::protocol::{encoded, graph_media_types};
use super::{Grant, Method, RemoteError, Request, Wants};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoredGraph {
    Default,
    /// The store's address names the graph.
    Named(NamedNode),
    /// The one at the granted address itself. When that is the store, statements that are added there make a new
    /// graph, and the store says where.
    Direct,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphChange<'a> {
    Replace(&'a [Triple]),
    Add(&'a [Triple]),
    Delete,
}

impl Grant {
    #[must_use]
    pub fn read_graph(&self, graph: &StoredGraph) -> Request {
        let request = self.on_graph(Method::Get, graph);
        Request {
            accept: Some(graph_media_types()),
            wants: Wants::Graph,
            ..request
        }
    }

    /// Asks whether the graph is there, without its statements.
    #[must_use]
    pub fn look_for_graph(&self, graph: &StoredGraph) -> Request {
        self.on_graph(Method::Head, graph)
    }

    pub fn change_graph(
        &self,
        graph: &StoredGraph,
        change: GraphChange<'_>,
    ) -> Result<Request, RemoteError> {
        self.check_writing()?;
        let (method, statements) = match change {
            GraphChange::Replace(statements) => (Method::Put, statements),
            GraphChange::Add(statements) => (Method::Post, statements),
            GraphChange::Delete => return Ok(self.on_graph(Method::Delete, graph)),
        };
        // N-Triples are Turtle too, which every store reads.
        let mut body = String::new();
        for statement in statements {
            writeln!(body, "{statement} .").expect("a string takes all text");
        }
        Ok(Request {
            content_type: Some("text/turtle; charset=utf-8"),
            body: body.into_bytes(),
            ..self.on_graph(method, graph)
        })
    }

    fn on_graph(&self, method: Method, graph: &StoredGraph) -> Request {
        let added = match graph {
            StoredGraph::Default => "default".to_owned(),
            StoredGraph::Named(name) => format!("graph={}", encoded(name.as_str())),
            StoredGraph::Direct => String::new(),
        };
        Request {
            endpoint: self.endpoint.clone(),
            method,
            url: self.address(&added),
            accept: None,
            content_type: None,
            body: Vec::new(),
            wants: Wants::Nothing,
        }
    }
}
