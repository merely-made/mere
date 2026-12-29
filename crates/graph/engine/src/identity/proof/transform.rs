use oxrdf::Quad;
use serde::Serialize;
use serde_json::Value;

use crate::dataset::View;
use crate::{
    CanonHash, CanonOptions, ContextCache, JsonLdOptions, canonicalize_quads, parse_jsonld,
};

use super::{ProofError, ProofLimits};

pub(super) struct Transform<'a> {
    contexts: &'a ContextCache,
    work: CanonOptions,
    remaining_probes: usize,
    largest: usize,
    spent: (usize, usize),
}

impl<'a> Transform<'a> {
    pub fn new(contexts: &'a ContextCache, limits: ProofLimits) -> Self {
        Self {
            contexts,
            work: CanonOptions {
                hash: CanonHash::Sha256,
                max_hndq_calls: limits.max_hndq_calls,
                max_permutations: limits.max_permutations,
            },
            remaining_probes: limits.max_claims,
            largest: 0,
            spent: (0, 0),
        }
    }

    /// Without a base address, as Data Integrity 2.4.3 asks: a relative address means nothing here.
    pub fn rdf(&self, value: &impl Serialize) -> Result<Vec<Quad>, ProofError> {
        let bytes = serde_json::to_vec(value).map_err(ProofError::Json)?;
        parse_jsonld(
            &bytes,
            self.contexts.clone(),
            None,
            JsonLdOptions::default(),
        )
        .map(|dataset| dataset.quads(View::Live).collect())
        .map_err(ProofError::JsonLd)
    }

    pub fn canonicalize(&mut self, quads: &[Quad], hash: CanonHash) -> Result<String, ProofError> {
        self.work.hash = hash;
        // The same document is canonicalized again for each omission check. Do not
        // multiply the allowance by the number of proofs or claims.
        let mut nodes = std::collections::HashSet::new();
        for q in quads {
            if let oxrdf::NamedOrBlankNode::BlankNode(id) = &q.subject {
                nodes.insert(id);
            }
            if let oxrdf::Term::BlankNode(id) = &q.object {
                nodes.insert(id);
            }
            if let oxrdf::GraphName::BlankNode(id) = &q.graph_name {
                nodes.insert(id);
            }
        }
        self.largest = self.largest.max(nodes.len());
        let (calls, permutations) = self.work.limits(self.largest);
        let available = CanonOptions {
            hash,
            max_hndq_calls: Some(calls.saturating_sub(self.spent.0)),
            max_permutations: Some(permutations.saturating_sub(self.spent.1)),
        };
        let result = canonicalize_quads(quads, &available).map_err(ProofError::Canonical)?;
        self.spent.0 += result.hndq_calls;
        self.spent.1 += result.permutations;
        Ok(result.nquads)
    }

    /// Leaves out each member in turn, of the whole document or of one member. What changes nothing
    /// was never signed.
    pub fn claims(
        &mut self,
        document: &Value,
        within: Option<&str>,
        expected: &str,
        hash: CanonHash,
    ) -> Result<(), ProofError> {
        self.work.hash = hash;
        let (value, mut path) = match within {
            Some(member) => (&document[member], vec![Position::Key(member)]),
            None => (document, Vec::new()),
        };
        self.visit(document, value, expected, &mut path)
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
            Ok(quads) if self.canonicalize(&quads, self.work.hash)? == expected => {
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
            Ok(_) | Err(ProofError::JsonLd(_)) => Ok(()),
            Err(error) => Err(error),
        }
    }
}

enum Position<'a> {
    Key(&'a str),
    Index(usize),
}
