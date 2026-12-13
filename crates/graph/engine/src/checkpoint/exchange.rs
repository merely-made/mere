// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Dataset exchange for disclosed checkpoint selections. The TriG profile
//! emits one complete block per line (including an empty inventory block).
//! Reading only that profile avoids guessing declarations from arbitrary TriG.
use super::*;
use std::fmt::Write;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Syntax {
    TriG,
    NQuads,
}

impl Context {
    pub fn export_rdf(&self, syntax: Syntax) -> Result<String, String> {
        let mut out = String::new();
        let occupied: HashSet<_> = self.rows.iter().map(|q| &q.graph_name).collect();
        for g in &self.graphs {
            if !g.is_default_graph() && !occupied.contains(g) {
                if syntax == Syntax::NQuads {
                    return Err("N-Quads cannot preserve an empty named graph; use TriG".into());
                }
                writeln!(out, "{g} {{ }}").unwrap();
            }
        }
        for q in &self.rows {
            if syntax == Syntax::TriG && !q.graph_name.is_default_graph() {
                writeln!(
                    out,
                    "{} {{ {} {} {} . }}",
                    q.graph_name, q.subject, q.predicate, q.object
                )
                .unwrap();
            } else {
                writeln!(out, "{q} .").unwrap();
            }
        }
        Ok(out)
    }

    /// Import this writer's standard RDF profile, apart from the graph-contribution
    /// importer. One fresh blank-node scope covers the entire document.
    pub fn import_rdf(input: &str, syntax: Syntax, scope: Scope) -> Result<Self, String> {
        if input.len() > MAX_BYTES {
            return Err("oversized RDF context".into());
        }
        let mut graphs = Vec::new();
        let mut rows = Vec::new();
        for line in input.split_terminator('\n') {
            if line.trim().is_empty() {
                continue;
            }
            if rows.len() + graphs.len() >= MAX_ROWS {
                return Err("context row limit".into());
            }
            let row = match syntax {
                Syntax::TriG => {
                    if let Some(name) = line.strip_suffix(" { }") {
                        let g = if let Some(label) = name.strip_prefix("_:") {
                            GraphName::BlankNode(BlankNode::new(label).map_err(err)?)
                        } else {
                            let iri = name
                                .strip_prefix('<')
                                .and_then(|s| s.strip_suffix('>'))
                                .ok_or("invalid graph name")?;
                            GraphName::NamedNode(NamedNode::new(iri).map_err(err)?)
                        };
                        if g.is_default_graph() || g.to_string() != name {
                            return Err("invalid graph declaration".into());
                        }
                        graphs.push(g);
                        continue;
                    }
                    let mut parser = oxttl::TriGParser::new().for_slice(line.as_bytes());
                    let q = parser.next().ok_or("expected one TriG row")?.map_err(err)?;
                    if parser.next().is_some() {
                        return Err("expected one TriG row".into());
                    }
                    q
                },
                Syntax::NQuads => {
                    let mut parser = oxttl::NQuadsParser::new().for_slice(line.as_bytes());
                    let q = parser
                        .next()
                        .ok_or("expected one N-Quads row")?
                        .map_err(err)?;
                    if parser.next().is_some() {
                        return Err("expected one N-Quads row".into());
                    }
                    q
                },
            };
            rows.push(row);
        }
        let mut blanks = HashMap::new();
        for graph in &mut graphs {
            fresh_graph(graph, &mut blanks);
        }
        for q in &mut rows {
            fresh_graph(&mut q.graph_name, &mut blanks);
            fresh_subject(&mut q.subject, &mut blanks);
            fresh_term(&mut q.object, &mut blanks, 0)?;
        }
        Self::new(scope, graphs, rows)
    }
}

fn fresh_graph(g: &mut GraphName, ids: &mut HashMap<BlankNode, BlankNode>) {
    if let GraphName::BlankNode(id) = g {
        *id = ids.entry(id.clone()).or_default().clone()
    }
}
fn fresh_subject(s: &mut NamedOrBlankNode, ids: &mut HashMap<BlankNode, BlankNode>) {
    if let NamedOrBlankNode::BlankNode(id) = s {
        *id = ids.entry(id.clone()).or_default().clone()
    }
}
fn fresh_term(
    t: &mut Term,
    ids: &mut HashMap<BlankNode, BlankNode>,
    depth: usize,
) -> Result<(), String> {
    if depth > MAX_DEPTH {
        return Err("excessive triple nesting".into());
    }
    match t {
        Term::BlankNode(id) => *id = ids.entry(id.clone()).or_default().clone(),
        Term::Triple(triple) => {
            fresh_subject(&mut triple.subject, ids);
            fresh_term(&mut triple.object, ids, depth + 1)?;
        },
        _ => {},
    }
    Ok(())
}
