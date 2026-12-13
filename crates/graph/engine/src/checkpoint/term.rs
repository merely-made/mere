// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Checked RDF term boundaries shared by context encoding and import.
use super::*;
use oxrdf::{BaseDirection, Literal, Triple};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(super) enum Node {
    Iri(String),
    Blank(String),
}
impl From<&NamedOrBlankNode> for Node {
    fn from(s: &NamedOrBlankNode) -> Self {
        match s {
            NamedOrBlankNode::NamedNode(n) => Self::Iri(n.as_str().into()),
            NamedOrBlankNode::BlankNode(n) => Self::Blank(n.as_str().into()),
        }
    }
}
impl Node {
    pub(super) fn checked(self) -> Result<NamedOrBlankNode, String> {
        Ok(match self {
            Self::Iri(id) => NamedNode::new(id).map_err(err)?.into(),
            Self::Blank(id) => BlankNode::new(id).map_err(err)?.into(),
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(super) enum Object {
    Node(Node),
    Typed(String, String),
    Language(String, String, String),
    Quoted(Node, String, Box<Object>),
}
impl From<&Term> for Object {
    fn from(t: &Term) -> Self {
        match t {
            Term::NamedNode(n) => Self::Node(Node::Iri(n.as_str().into())),
            Term::BlankNode(n) => Self::Node(Node::Blank(n.as_str().into())),
            Term::Literal(l) => match l.language() {
                Some(tag) => Self::Language(
                    l.value().into(),
                    tag.into(),
                    l.direction().map(|d| d.to_string()).unwrap_or_default(),
                ),
                None => Self::Typed(l.value().into(), l.datatype().as_str().into()),
            },
            Term::Triple(t) => Self::Quoted(
                Node::from(&t.subject),
                t.predicate.as_str().into(),
                Box::new(Self::from(&t.object)),
            ),
        }
    }
}
impl Object {
    pub(super) fn checked(self, depth: usize) -> Result<Term, String> {
        if depth > MAX_DEPTH {
            return Err("excessive triple nesting".into());
        }
        Ok(match self {
            Self::Node(n) => n.checked()?.into(),
            Self::Typed(text, datatype) => {
                Literal::new_typed_literal(text, NamedNode::new(datatype).map_err(err)?).into()
            },
            Self::Language(text, tag, direction) => {
                if direction.is_empty() {
                    Literal::new_language_tagged_literal(text, tag)
                        .map_err(err)?
                        .into()
                } else {
                    let dir = match direction.as_str() {
                        "ltr" => BaseDirection::Ltr,
                        "rtl" => BaseDirection::Rtl,
                        _ => return Err("invalid language direction".into()),
                    };
                    Literal::new_directional_language_tagged_literal(text, tag, dir)
                        .map_err(err)?
                        .into()
                }
            },
            Self::Quoted(s, p, o) => Triple::new(
                s.checked()?,
                NamedNode::new(p).map_err(err)?,
                o.checked(depth + 1)?,
            )
            .into(),
        })
    }
}
