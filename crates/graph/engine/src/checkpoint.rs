// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Immutable checkpoint selection. Keep the engine's RDF terms and assertion
//! metadata. A quoted triple is never projected as an extra assertion.
use crate::dataset::{IndexedDataset, View};
use crate::{ASSERTION_HISTORY_GRAPH_IRI, PROV_WAS_ATTRIBUTED_TO, RDF_REIFIES};
use oxrdf::{BlankNode, GraphName, NamedNode, NamedOrBlankNode, Quad, Term};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet};

mod codec;
mod exchange;
mod term;
pub use exchange::Syntax;

const MAX_DEPTH: usize = 32;
const MAX_BYTES: usize = 32 * 1024 * 1024;
const MAX_ROWS: usize = 250_000;
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scope {
    pub domain: String,
    pub revision: String,
    pub selection: String,
    pub history: bool,
    pub vocabularies: BTreeSet<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Context {
    scope: Scope,
    graphs: Vec<GraphName>,
    rows: Vec<Quad>,
}

fn historical(g: &GraphName) -> bool {
    matches!(g,GraphName::NamedNode(n) if n.as_str()==ASSERTION_HISTORY_GRAPH_IRI)
}

fn statement(s: &NamedOrBlankNode) -> Result<Option<String>, String> {
    match s {
        NamedOrBlankNode::NamedNode(n) => {
            crate::reifier::statement_id_from_reifier(n.as_str()).map_err(err)
        },
        _ => Ok(None),
    }
}

impl Context {
    pub fn scope(&self) -> &Scope {
        &self.scope
    }
    pub fn graphs(&self) -> &[GraphName] {
        &self.graphs
    }
    pub fn quads(&self) -> &[Quad] {
        &self.rows
    }

    pub fn new(
        scope: Scope,
        inventory: impl IntoIterator<Item = GraphName>,
        rows: impl IntoIterator<Item = Quad>,
    ) -> Result<Self, String> {
        if [&scope.domain, &scope.revision, &scope.selection]
            .iter()
            .any(|x| x.is_empty())
        {
            return Err("missing selection or revision".into());
        }
        let mut graphs = HashSet::from([GraphName::DefaultGraph]);
        for graph in inventory {
            graphs.insert(graph);
            if graphs.len() > MAX_ROWS {
                return Err("graph inventory limit".into());
            }
        }
        let mut set = HashSet::new();
        for row in rows {
            let mut term = &row.object;
            for _ in 0..MAX_DEPTH {
                let Term::Triple(t) = term else { break };
                term = &t.object;
            }
            if matches!(term, Term::Triple(_)) {
                return Err("excessive triple nesting".into());
            }
            graphs.insert(row.graph_name.clone());
            set.insert(row);
            if set.len() + graphs.len() > MAX_ROWS {
                return Err("context row limit".into());
            }
        }
        if !scope.history && graphs.iter().any(historical) {
            return Err("history in current selection".into());
        }
        let mut assertions = HashMap::new();
        let mut actors = HashMap::new();
        for q in &set {
            if let Some(id) = statement(&q.subject)? {
                match q.predicate.as_str() {
                    RDF_REIFIES => {
                        let Term::Triple(t) = &q.object else {
                            return Err("invalid statement target".into());
                        };
                        if id.is_empty() || assertions.insert(id, &q.graph_name).is_some() {
                            return Err("conflicting statement identity".into());
                        }
                        if !historical(&q.graph_name)
                            && !set.contains(&Quad::new(
                                t.subject.clone(),
                                t.predicate.clone(),
                                t.object.clone(),
                                q.graph_name.clone(),
                            ))
                        {
                            return Err("missing held assertion".into());
                        }
                    },
                    PROV_WAS_ATTRIBUTED_TO => {
                        if !matches!(q.object, Term::NamedNode(_))
                            || actors.insert(id, &q.graph_name).is_some()
                        {
                            return Err("conflicting statement attribution".into());
                        }
                    },
                    _ => {},
                }
            }
        }
        for (id, g) in actors {
            if assertions.get(&id) != Some(&g) {
                return Err("dangling attribution".into());
            }
        }
        let mut graphs: Vec<_> = graphs.into_iter().collect();
        let mut rows: Vec<_> = set.into_iter().collect();
        graphs.sort_by_cached_key(ToString::to_string);
        rows.sort_by_cached_key(ToString::to_string);
        Ok(Self {
            scope,
            graphs,
            rows,
        })
    }
    pub fn dataset(&self) -> IndexedDataset {
        let mut index = IndexedDataset::from_quads(
            self.rows
                .iter()
                .map(|q| (q.clone(), !historical(&q.graph_name))),
        );
        let occupied: HashSet<_> = self.rows.iter().map(|q| &q.graph_name).collect();
        for graph in &self.graphs {
            if !occupied.contains(graph) && !historical(graph) {
                index.declare_empty(graph);
            }
        }
        index
    }
}
mod select;
pub use select::Selection;

#[cfg(test)]
mod tests;
