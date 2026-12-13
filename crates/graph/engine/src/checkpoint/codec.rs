// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Version 1. Graph inventory entries are sorted by their RDF spelling,
//! then rows by their N-Quads rendering. Blank labels are capture-local.
//! The context digest is not a dataset canonicalization or signature.
use super::term::{Node, Object};
use super::*;

#[derive(Serialize, Deserialize)]
enum Graph {
    Default,
    Named(Node),
}
impl Graph {
    fn from_name(g: &GraphName) -> Self {
        match g {
            GraphName::DefaultGraph => Self::Default,
            GraphName::NamedNode(n) => Self::Named(Node::Iri(n.as_str().into())),
            GraphName::BlankNode(n) => Self::Named(Node::Blank(n.as_str().into())),
        }
    }
    fn checked(self) -> Result<GraphName, String> {
        Ok(match self {
            Self::Default => GraphName::DefaultGraph,
            Self::Named(n) => match n.checked()? {
                NamedOrBlankNode::NamedNode(n) => GraphName::NamedNode(n),
                NamedOrBlankNode::BlankNode(n) => GraphName::BlankNode(n),
            },
        })
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Wire {
    version: u8,
    scope: Scope,
    graphs: Vec<Graph>,
    rows: Vec<(Node, String, Object, Graph)>,
}

impl Context {
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        let wire = Wire {
            version: 1,
            scope: self.scope.clone(),
            graphs: self.graphs.iter().map(Graph::from_name).collect(),
            rows: self
                .rows
                .iter()
                .map(|r| {
                    (
                        Node::from(&r.subject),
                        r.predicate.as_str().into(),
                        Object::from(&r.object),
                        Graph::from_name(&r.graph_name),
                    )
                })
                .collect(),
        };
        let bytes = eidetic::pack::to_canonical(&wire).map_err(err)?;
        if bytes.len() > MAX_BYTES {
            return Err("oversized context".into());
        }
        Ok(bytes)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_BYTES {
            return Err("oversized context".into());
        }
        let wire: Wire = eidetic::pack::from_canonical(bytes).map_err(err)?;
        if wire.version != 1 || wire.graphs.len() + wire.rows.len() > MAX_ROWS {
            return Err("unsupported or oversized context".into());
        }
        let graphs = wire
            .graphs
            .into_iter()
            .map(Graph::checked)
            .collect::<Result<Vec<_>, _>>()?;
        let mut rows = Vec::with_capacity(wire.rows.len());
        for (subject, predicate, object, graph) in wire.rows {
            rows.push(Quad::new(
                subject.checked()?,
                NamedNode::new(predicate).map_err(err)?,
                object.checked(0)?,
                graph.checked()?,
            ));
        }
        let context = Self::new(wire.scope, graphs, rows)?;
        if context.encode()? != bytes {
            return Err("incomplete inventory or noncanonical RDF set".into());
        }
        Ok(context)
    }
}
