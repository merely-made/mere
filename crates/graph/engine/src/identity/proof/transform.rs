// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use oxrdf::Quad;
use serde_json::Value;

use crate::dataset::View;
use crate::{
    CanonError, CanonHash, CanonOptions, ContextCache, JsonLdOptions, canonicalize_quads,
    parse_jsonld,
};

use super::{ProofError, ProofLimits};

pub(super) struct Transform<'a> {
    contexts: &'a ContextCache,
    base: Option<&'a str>,
    work: CanonOptions,
    remaining_probes: usize,
}

impl<'a> Transform<'a> {
    pub fn new(contexts: &'a ContextCache, base: Option<&'a str>, limits: ProofLimits) -> Self {
        Self {
            contexts,
            base,
            work: CanonOptions {
                hash: CanonHash::Sha256,
                max_hndq_calls: Some(limits.max_hndq_calls),
                max_permutations: Some(limits.max_permutations),
            },
            remaining_probes: limits.max_claims,
        }
    }

    pub fn rdf(&self, value: &Value) -> Result<Vec<Quad>, ProofError> {
        let bytes = serde_json::to_vec(value).map_err(ProofError::Json)?;
        parse_jsonld(
            &bytes,
            self.contexts.clone(),
            self.base,
            JsonLdOptions::default(),
        )
        .map(|dataset| dataset.quads(View::Live).collect())
        .map_err(ProofError::JsonLd)
    }

    pub fn canonicalize(&mut self, quads: &[Quad]) -> Result<String, CanonError> {
        let result = canonicalize_quads(quads, &self.work)?;
        if let Some(bound) = &mut self.work.max_hndq_calls {
            *bound -= result.hndq_calls;
        }
        if let Some(bound) = &mut self.work.max_permutations {
            *bound -= result.permutations;
        }
        Ok(result.nquads)
    }

    /// JSON-LD silently drops terms it cannot expand. Reject any JSON member
    /// or array item removable without changing the authenticated RDF dataset.
    /// Contexts are processing metadata and are intentionally outside this check.
    pub fn claims(&mut self, document: &Value, expected: &str) -> Result<(), ProofError> {
        let mut path = Vec::new();
        self.visit(document, document, expected, &mut path)
    }

    fn visit<'v>(
        &mut self,
        document: &Value,
        value: &'v Value,
        expected: &str,
        path: &mut Vec<Position<'v>>,
    ) -> Result<(), ProofError> {
        match value {
            Value::Object(object) => {
                for (key, child) in object {
                    if key == "@context" {
                        continue;
                    }
                    path.push(Position::Key(key));
                    self.probe(document, expected, path)?;
                    self.visit(document, child, expected, path)?;
                    path.pop();
                }
            },
            Value::Array(array) => {
                for (index, child) in array.iter().enumerate() {
                    path.push(Position::Index(index));
                    self.probe(document, expected, path)?;
                    self.visit(document, child, expected, path)?;
                    path.pop();
                }
            },
            _ => {},
        }
        Ok(())
    }

    fn probe(
        &mut self,
        document: &Value,
        expected: &str,
        path: &[Position<'_>],
    ) -> Result<(), ProofError> {
        self.remaining_probes = self
            .remaining_probes
            .checked_sub(1)
            .ok_or(ProofError::ClaimLimit)?;
        let (last, parents) = path.split_last().expect("one member or item");
        let mut changed = document.clone();
        let mut parent = &mut changed;
        for part in parents {
            parent = match part {
                Position::Key(key) => &mut parent[*key],
                Position::Index(index) => &mut parent[*index],
            };
        }
        match last {
            Position::Key(key) => {
                parent
                    .as_object_mut()
                    .expect("member of object")
                    .remove(*key);
            },
            Position::Index(index) => {
                parent.as_array_mut().expect("item in array").remove(*index);
            },
        }
        match self.rdf(&changed) {
            Ok(quads) if self.canonicalize(&quads).map_err(ProofError::Canonical)? == expected => {
                let mut pointer = String::new();
                for part in path {
                    pointer.push('/');
                    match part {
                        Position::Key(key) => {
                            pointer.push_str(&key.replace('~', "~0").replace('/', "~1"))
                        },
                        Position::Index(index) => pointer.push_str(&index.to_string()),
                    }
                }
                Err(ProofError::UnmappedClaim(pointer))
            },
            // A member needed for the parser to accept the document is
            // structural, e.g. the @value of a typed value object.
            Ok(_) | Err(ProofError::JsonLd(_)) => Ok(()),
            Err(error) => Err(error),
        }
    }
}

enum Position<'a> {
    Key(&'a str),
    Index(usize),
}
