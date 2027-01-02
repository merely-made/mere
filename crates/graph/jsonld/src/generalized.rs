// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! The optional generalized result of JSON-LD toRdf. Never coerce a blank predicate to an IRI.
use crate::{
    ContextSource, Document, Error, ErrorCode, Options, RdfDirection, error::invalid,
    processor::Processor,
};
use oxrdf::{
    BlankNode, GraphName, Literal, NamedNode, NamedOrBlankNode as Node, Term,
    vocab::{rdf, xsd},
};
use serde_json::Value;
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GeneralizedQuad {
    pub subject: Node,
    pub predicate: Node,
    pub object: Term,
    pub graph_name: GraphName,
}

/// The expansion algorithm retains references to ignored identifiers as `{"@id":null}`.
/// They identify no RDF resource. Leave JSON literal payloads entirely opaque.
pub fn omit_null_references(expanded: &mut Value) {
    match expanded {
        Value::Array(items) => {
            items.retain(|v| !v.get("@id").is_some_and(Value::is_null));
            for item in items {
                omit_null_references(item);
            }
        },
        Value::Object(map) if !map.contains_key("@value") => {
            for value in map.values_mut() {
                omit_null_references(value);
            }
        },
        _ => {},
    }
}

/// Expand with the supplied offline context source and keep blank predicates.
/// The node map issues one set of identifiers for the whole document, including graphs.
/// # Errors
/// Returns processing errors, limits and cancellation without a partial result.
pub fn generalized_rdf<'d>(
    document: impl Into<Document<'d>>,
    options: &Options,
    contexts: &dyn ContextSource,
) -> Result<Vec<GeneralizedQuad>, Error> {
    let mut processor = Processor::new(options, contexts);
    let mut expanded = processor.expand_document(document.into())?;
    omit_null_references(&mut expanded);
    let graphs = processor.node_map(expanded)?;
    let mut names = vec![None; graphs.graphs.len()];
    names[0] = Some(GraphName::DefaultGraph);
    for (name, i) in graphs.names {
        names[i] = node(&name).map(GraphName::from);
    }
    let mut writer = Writer {
        processor: &processor,
        options,
        graph: GraphName::DefaultGraph,
        fresh: 0,
        quads: Vec::new(),
    };
    for (graph, name) in graphs.graphs.into_iter().zip(names) {
        let Some(name) = name else { continue };
        writer.graph = name;
        for n in graph.nodes {
            processor.check_interrupted()?;
            let Some(subject) = node(n.id()) else {
                continue;
            };
            for (key, values) in n.entries {
                let Some(predicate) = (if key == "@type" {
                    Some(Node::from(rdf::TYPE))
                } else {
                    node(&key)
                }) else {
                    continue;
                };
                for value in crate::value::as_slice(&values) {
                    processor.check_interrupted()?;
                    let term = if key == "@type" {
                        value.as_str().and_then(node).map(Term::from)
                    } else {
                        writer.object(value)?
                    };
                    if let Some(term) = term {
                        writer.emit(subject.clone(), predicate.clone(), term);
                    }
                }
            }
        }
    }
    let mut seen = HashSet::new();
    writer.quads.retain(|q| seen.insert(q.clone()));
    Ok(writer.quads)
}

fn node(s: &str) -> Option<Node> {
    if let Some(id) = s.strip_prefix("_:") {
        BlankNode::new(id.to_owned()).ok().map(Node::from)
    } else {
        NamedNode::new(s.to_owned()).ok().map(Node::from)
    }
}

struct Writer<'a> {
    processor: &'a Processor<'a>,
    options: &'a Options,
    graph: GraphName,
    fresh: usize,
    quads: Vec<GeneralizedQuad>,
}
impl Writer<'_> {
    fn emit(&mut self, subject: Node, predicate: Node, object: Term) {
        self.quads.push(GeneralizedQuad {
            subject,
            predicate,
            object,
            graph_name: self.graph.clone(),
        });
    }

    // The node map uses bN; collection and compound nodes have a disjoint space.
    fn blank(&mut self) -> Node {
        self.fresh += 1;
        BlankNode::new_unchecked(format!("g{}", self.fresh)).into()
    }

    fn object(&mut self, v: &Value) -> Result<Option<Term>, Error> {
        if let Some(id) = v.get("@id").and_then(Value::as_str) {
            return Ok(node(id).map(Term::from));
        }
        if let Some(list) = v.get("@list").and_then(Value::as_array) {
            let mut tail = Term::from(rdf::NIL);
            for item in list.iter().rev() {
                self.processor.check_interrupted()?;
                let head = self.blank();
                if let Some(value) = self.object(item)? {
                    self.emit(head.clone(), rdf::FIRST.into(), value);
                }
                self.emit(head.clone(), rdf::REST.into(), tail);
                tail = head.into();
            }
            return Ok(Some(tail));
        }
        let value = &v["@value"];
        let kind = v["@type"].as_str();
        if kind == Some("@json") {
            let text = serde_json_canonicalizer::to_string(value)
                .map_err(|e| invalid(ErrorCode::InvalidJsonLiteral, e.to_string()))?;
            return Ok(Some(
                Literal::new_typed_unchecked(
                    text,
                    NamedNode::new_const_unchecked(
                        "http://www.w3.org/1999/02/22-rdf-syntax-ns#JSON",
                    ),
                )
                .into(),
            ));
        }
        let Some((lex, datatype)) = lexical(value, kind) else {
            return Ok(None);
        };
        let language = v["@language"].as_str();
        if let (Some(direction), Some(mode)) =
            (v["@direction"].as_str(), self.options.rdf_direction)
        {
            return Ok(Some(match mode {
                RdfDirection::I18nDatatype => {
                    let lang = language.unwrap_or("").to_ascii_lowercase();
                    let datatype = NamedNode::new_unchecked(format!(
                        "https://www.w3.org/ns/i18n#{lang}_{direction}"
                    ));
                    Literal::new_typed_unchecked(lex, datatype).into()
                },
                RdfDirection::CompoundLiteral => {
                    let id = self.blank();
                    for (key, text) in [
                        ("value", Some(lex.as_str())),
                        ("language", language),
                        ("direction", Some(direction)),
                    ] {
                        if let Some(text) = text {
                            let predicate = NamedNode::new_unchecked(format!(
                                "http://www.w3.org/1999/02/22-rdf-syntax-ns#{key}"
                            ));
                            self.emit(
                                id.clone(),
                                predicate.into(),
                                Literal::from(text.to_owned()).into(),
                            );
                        }
                    }
                    id.into()
                },
            }));
        }
        if let Some(language) = language {
            return Ok(Literal::new_language_tagged(lex, language.to_owned())
                .ok()
                .map(Term::from));
        }
        let datatype = match kind {
            Some(iri) => match NamedNode::new(iri.to_owned()) {
                Ok(n) => n,
                Err(_) => return Ok(None),
            },
            None => datatype,
        };
        Ok(Some(
            Literal::new_typed(lex.clone(), datatype)
                .unwrap_or_else(|_| Literal::from(lex))
                .into(),
        ))
    }
}

fn lexical(value: &Value, kind: Option<&str>) -> Option<(String, NamedNode)> {
    Some(match value {
        Value::String(s) => (s.clone(), xsd::STRING),
        Value::Bool(b) => (b.to_string(), xsd::BOOLEAN),
        Value::Number(n) => {
            let f = n.as_f64()?;
            if f.fract() == 0.0 && f.abs() < 1e21 && kind != Some(xsd::DOUBLE.as_str()) {
                let text = if n.is_i64() || n.is_u64() {
                    n.to_string()
                } else if f == 0.0 {
                    "0".to_owned()
                } else {
                    format!("{f:.0}")
                };
                (text, xsd::INTEGER)
            } else {
                let s = format!("{:E}", if f == 0.0 { 0.0 } else { f });
                (
                    if s.contains('.') {
                        s
                    } else {
                        s.replace('E', ".0E")
                    },
                    xsd::DOUBLE,
                )
            }
        },
        _ => return None,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::HashMap;
    #[test]
    fn one_label_in_all_positions_and_reverse() {
        let doc = json!({"@id":"_:z","@graph":[{"@id":"_:z","_:z":{"@id":"_:z"},"@reverse":{"_:z":{"@id":"urn:s"}}}]});
        let rows = generalized_rdf(&doc, &Options::default(), &HashMap::new()).unwrap();
        assert_eq!(rows.len(), 2);
        let p = rows[0].predicate.clone();
        assert!(matches!(p, Node::BlankNode(_)));
        assert!(rows.iter().all(|r| r.predicate == p
            && r.graph_name == GraphName::from(p.clone())
            && r.object == Term::from(p.clone())));
        assert!(rows.iter().any(|r| r.subject == p));
    }
    #[test]
    fn ignored_references_are_not_anonymous_nodes_or_json_content() {
        let doc = json!({"urn:bad":{"@id":"@ignored"},"urn:good":{"@value":[{"@id":null}],"@type":"@json"}});
        let rows = generalized_rdf(&doc, &Options::default(), &HashMap::new()).unwrap();
        assert_eq!(rows.len(), 1);
        assert!(matches!(&rows[0].object,Term::Literal(l) if l.value()==r#"[{"@id":null}]"#));
    }
}
