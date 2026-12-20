use std::collections::{BTreeMap, BTreeSet, HashMap};

use oxrdf::{BlankNodeRef, GraphNameRef, NamedOrBlankNodeRef, Quad, TermRef};
use sha2::{Digest, Sha256, Sha384};

use crate::intern::{
    EncodedQuad, InternedBlankNode, InternedGraphName, InternedNamedOrBlankNode, InternedTerm,
    Interner,
};
use crate::{Canonicalized, Error, HashAlgorithm, Options};

struct Budget {
    calls: usize,
    permutations: usize,
    max_calls: Option<usize>,
    max_permutations: Option<usize>,
}

impl Budget {
    fn call(&mut self) -> Result<(), Error> {
        self.calls += 1;
        match self.max_calls {
            Some(limit) if self.calls > limit => Err(Error::HndqCallLimitExceeded(limit)),
            _ => Ok(()),
        }
    }

    fn permutation(&mut self) -> Result<(), Error> {
        self.permutations += 1;
        match self.max_permutations {
            Some(limit) if self.permutations > limit => Err(Error::PermutationLimitExceeded(limit)),
            _ => Ok(()),
        }
    }
}

#[derive(Clone)]
struct IdentifierIssuer {
    identifier_prefix: &'static str,
    identifier_counter: u32,
    issued_identifier_map: HashMap<InternedBlankNode, String>,
    issued_identifier_order: Vec<InternedBlankNode>,
}

impl IdentifierIssuer {
    fn new(identifier_prefix: &'static str) -> Self {
        Self {
            identifier_prefix,
            identifier_counter: 0,
            issued_identifier_map: HashMap::new(),
            issued_identifier_order: Vec::new(),
        }
    }

    fn issue(&mut self, blank_node: InternedBlankNode) -> String {
        if let Some(id) = self.issued_identifier_map.get(&blank_node) {
            return id.clone();
        }
        let issued = format!("{}{}", self.identifier_prefix, self.identifier_counter);
        self.issued_identifier_map
            .insert(blank_node, issued.clone());
        self.issued_identifier_order.push(blank_node);
        self.identifier_counter += 1;
        issued
    }
}

struct Permutations {
    items: Vec<InternedBlankNode>,
    started: bool,
}

impl Permutations {
    fn new(mut items: Vec<InternedBlankNode>) -> Self {
        items.sort_unstable();
        Self {
            items,
            started: false,
        }
    }
}

impl Iterator for Permutations {
    type Item = Vec<InternedBlankNode>;

    fn next(&mut self) -> Option<Self::Item> {
        if !self.started {
            self.started = true;
            return Some(self.items.clone());
        }
        let a = &mut self.items;
        let i = (0..a.len().checked_sub(1)?)
            .rev()
            .find(|&i| a[i] < a[i + 1])?;
        let j = (i + 1..a.len()).rev().find(|&j| a[j] > a[i])?;
        a.swap(i, j);
        a[i + 1..].reverse();
        Some(a.clone())
    }
}

struct Canonicalizer {
    interner: Interner,
    quads: Vec<EncodedQuad>,
    hash: HashAlgorithm,
    blank_node_to_quads: BTreeMap<InternedBlankNode, Vec<usize>>,
    hash_to_blank_nodes: BTreeMap<String, Vec<InternedBlankNode>>,
    canonical_issuer: IdentifierIssuer,
}

pub(crate) fn canonicalize(quads: &[Quad], options: &Options) -> Result<Canonicalized, Error> {
    let mut interner = Interner::default();
    let mut set = BTreeSet::new();
    for q in quads {
        set.insert((
            interner.subject(q.subject.as_ref()),
            interner.named(q.predicate.as_ref()),
            interner.term(q.object.as_ref())?,
            interner.graph(q.graph_name.as_ref()),
        ));
    }
    let mut state = Canonicalizer {
        interner,
        quads: set.into_iter().collect(),
        hash: options.hash,
        blank_node_to_quads: BTreeMap::new(),
        hash_to_blank_nodes: BTreeMap::new(),
        canonical_issuer: IdentifierIssuer::new("c14n"),
    };
    let mut budget = Budget {
        calls: 0,
        permutations: 0,
        max_calls: options.max_hndq_calls,
        max_permutations: options.max_permutations,
    };
    state.run(&mut budget)?;
    Ok(state.output(&budget))
}

impl Canonicalizer {
    fn run(&mut self, budget: &mut Budget) -> Result<(), Error> {
        for (index, quad) in self.quads.iter().enumerate() {
            let components = [
                match quad.0 {
                    InternedNamedOrBlankNode::BlankNode(b) => Some(b),
                    InternedNamedOrBlankNode::NamedNode(_) => None,
                },
                match quad.2 {
                    InternedTerm::BlankNode(b) => Some(b),
                    _ => None,
                },
                match quad.3 {
                    InternedGraphName::BlankNode(b) => Some(b),
                    _ => None,
                },
            ];
            for b in components.into_iter().flatten() {
                let entry = self.blank_node_to_quads.entry(b).or_default();
                if entry.last() != Some(&index) {
                    entry.push(index);
                }
            }
        }
        let blank_nodes: Vec<InternedBlankNode> =
            self.blank_node_to_quads.keys().copied().collect();
        for n in blank_nodes {
            let hash = self.hash_first_degree_quads(n);
            self.hash_to_blank_nodes.entry(hash).or_default().push(n);
        }
        let singles: Vec<(String, InternedBlankNode)> = self
            .hash_to_blank_nodes
            .iter()
            .filter(|(_, list)| list.len() == 1)
            .map(|(h, list)| (h.clone(), list[0]))
            .collect();
        for (hash, n) in singles {
            self.canonical_issuer.issue(n);
            self.hash_to_blank_nodes.remove(&hash);
        }
        let remaining = std::mem::take(&mut self.hash_to_blank_nodes);
        for (_, identifier_list) in remaining {
            let mut hash_path_list = Vec::new();
            for n in identifier_list {
                if self.canonical_issuer.issued_identifier_map.contains_key(&n) {
                    continue;
                }
                let mut temporary_issuer = IdentifierIssuer::new("b");
                temporary_issuer.issue(n);
                hash_path_list.push(self.hash_n_degree_quads(n, &temporary_issuer, budget)?);
            }
            hash_path_list.sort_by(|(_, l), (_, r)| l.cmp(r));
            for (result_issuer, _) in hash_path_list {
                for existing in result_issuer.issued_identifier_order {
                    self.canonical_issuer.issue(existing);
                }
            }
        }
        Ok(())
    }

    fn output(&self, budget: &Budget) -> Canonicalized {
        let label = |b: InternedBlankNode| -> &str {
            self.canonical_issuer
                .issued_identifier_map
                .get(&b)
                .map_or("", String::as_str)
        };
        let mut lines: Vec<String> = self
            .quads
            .iter()
            .map(|(s, p, o, g)| {
                let subject = match s {
                    InternedNamedOrBlankNode::NamedNode(n) => {
                        NamedOrBlankNodeRef::NamedNode(self.interner.named_ref(*n))
                    },
                    InternedNamedOrBlankNode::BlankNode(b) => {
                        NamedOrBlankNodeRef::BlankNode(BlankNodeRef::new_unchecked(label(*b)))
                    },
                };
                let predicate = self.interner.named_ref(*p);
                let object = match o {
                    InternedTerm::NamedNode(n) => TermRef::NamedNode(self.interner.named_ref(*n)),
                    InternedTerm::BlankNode(b) => {
                        TermRef::BlankNode(BlankNodeRef::new_unchecked(label(*b)))
                    },
                    InternedTerm::Literal(l) => TermRef::Literal(self.interner.literal_ref(*l)),
                };
                match g {
                    InternedGraphName::DefaultGraph => {
                        format!("{subject} {predicate} {object} .\n")
                    },
                    InternedGraphName::NamedNode(n) => {
                        let g = GraphNameRef::NamedNode(self.interner.named_ref(*n));
                        format!("{subject} {predicate} {object} {g} .\n")
                    },
                    InternedGraphName::BlankNode(b) => {
                        let g = GraphNameRef::BlankNode(BlankNodeRef::new_unchecked(label(*b)));
                        format!("{subject} {predicate} {object} {g} .\n")
                    },
                }
            })
            .collect();
        lines.sort_unstable();
        let issued = self
            .canonical_issuer
            .issued_identifier_map
            .iter()
            .map(|(b, c)| (self.interner.blank_ref(*b).as_str().to_owned(), c.clone()))
            .collect();
        Canonicalized {
            nquads: lines.concat(),
            issued,
            hndq_calls: budget.calls,
            permutations: budget.permutations,
        }
    }

    fn hash_first_degree_quads(&self, reference: InternedBlankNode) -> String {
        let mut nquads = Vec::new();
        let quads = &self.blank_node_to_quads[&reference];
        for &index in quads {
            let (s, p, o, g) = &self.quads[index];
            let special = |b: InternedBlankNode| {
                BlankNodeRef::new_unchecked(if b == reference { "a" } else { "z" })
            };
            let subject = match s {
                InternedNamedOrBlankNode::NamedNode(n) => {
                    NamedOrBlankNodeRef::NamedNode(self.interner.named_ref(*n))
                },
                InternedNamedOrBlankNode::BlankNode(b) => {
                    NamedOrBlankNodeRef::BlankNode(special(*b))
                },
            };
            let predicate = self.interner.named_ref(*p);
            let object = match o {
                InternedTerm::NamedNode(n) => TermRef::NamedNode(self.interner.named_ref(*n)),
                InternedTerm::BlankNode(b) => TermRef::BlankNode(special(*b)),
                InternedTerm::Literal(l) => TermRef::Literal(self.interner.literal_ref(*l)),
            };
            nquads.push(match g {
                InternedGraphName::DefaultGraph => format!("{subject} {predicate} {object} .\n"),
                InternedGraphName::NamedNode(n) => {
                    let g = GraphNameRef::NamedNode(self.interner.named_ref(*n));
                    format!("{subject} {predicate} {object} {g} .\n")
                },
                InternedGraphName::BlankNode(b) => {
                    let g = GraphNameRef::BlankNode(special(*b));
                    format!("{subject} {predicate} {object} {g} .\n")
                },
            });
        }
        nquads.sort();
        self.hash_function(&nquads.concat())
    }

    fn hash_related_blank_node(
        &self,
        related: InternedBlankNode,
        predicate: &str,
        issuer: &IdentifierIssuer,
        position: &str,
    ) -> String {
        let mut input = position.to_owned();
        if position != "g" {
            input.push('<');
            input.push_str(predicate);
            input.push('>');
        }
        if let Some(id) = self
            .canonical_issuer
            .issued_identifier_map
            .get(&related)
            .or_else(|| issuer.issued_identifier_map.get(&related))
        {
            input.push_str("_:");
            input.push_str(id);
        } else {
            input.push_str(&self.hash_first_degree_quads(related));
        }
        self.hash_function(&input)
    }

    fn hash_n_degree_quads(
        &self,
        identifier: InternedBlankNode,
        issuer: &IdentifierIssuer,
        budget: &mut Budget,
    ) -> Result<(IdentifierIssuer, String), Error> {
        budget.call()?;
        let mut issuer = issuer.clone();
        let mut h_n = BTreeMap::<String, Vec<InternedBlankNode>>::new();
        let quads = &self.blank_node_to_quads[&identifier];
        for &index in quads {
            let (s, p, o, g) = &self.quads[index];
            let predicate = self.interner.named_ref(*p).as_str();
            let components = [
                (
                    match s {
                        InternedNamedOrBlankNode::BlankNode(b) => Some(*b),
                        InternedNamedOrBlankNode::NamedNode(_) => None,
                    },
                    "s",
                ),
                (
                    match o {
                        InternedTerm::BlankNode(b) => Some(*b),
                        _ => None,
                    },
                    "o",
                ),
                (
                    match g {
                        InternedGraphName::BlankNode(b) => Some(*b),
                        _ => None,
                    },
                    "g",
                ),
            ];
            for (component, position) in components {
                let Some(component) = component.filter(|c| *c != identifier) else {
                    continue;
                };
                let hash = self.hash_related_blank_node(component, predicate, &issuer, position);
                h_n.entry(hash).or_default().push(component);
            }
        }
        let mut data_to_hash = String::new();
        for (related_hash, blank_node_list) in h_n {
            data_to_hash.push_str(&related_hash);
            let mut chosen_path = String::new();
            let mut chosen_issuer = IdentifierIssuer::new("");
            'perm: for p in Permutations::new(blank_node_list) {
                budget.permutation()?;
                let mut issuer_copy = issuer.clone();
                let mut path = String::new();
                let mut recursion_list = Vec::new();
                for related in p {
                    if let Some(id) = self.canonical_issuer.issued_identifier_map.get(&related) {
                        path.push_str("_:");
                        path.push_str(id);
                    } else {
                        if !issuer_copy.issued_identifier_map.contains_key(&related) {
                            recursion_list.push(related);
                        }
                        let id = issuer_copy.issue(related);
                        path.push_str("_:");
                        path.push_str(&id);
                    }
                    if !chosen_path.is_empty()
                        && path.len() >= chosen_path.len()
                        && path > chosen_path
                    {
                        continue 'perm;
                    }
                }
                for related in recursion_list {
                    let (result_issuer, result_hash) =
                        self.hash_n_degree_quads(related, &issuer_copy, budget)?;
                    let id = issuer_copy.issue(related);
                    path.push_str("_:");
                    path.push_str(&id);
                    path.push('<');
                    path.push_str(&result_hash);
                    path.push('>');
                    issuer_copy = result_issuer;
                    if !chosen_path.is_empty()
                        && path.len() >= chosen_path.len()
                        && path > chosen_path
                    {
                        continue 'perm;
                    }
                }
                if chosen_path.is_empty() || path < chosen_path {
                    chosen_path = path;
                    chosen_issuer = issuer_copy;
                }
            }
            data_to_hash.push_str(&chosen_path);
            issuer = chosen_issuer;
        }
        Ok((issuer, self.hash_function(&data_to_hash)))
    }

    fn hash_function(&self, input: &str) -> String {
        let bytes: Vec<u8> = match self.hash {
            HashAlgorithm::Sha256 => Sha256::digest(input.as_bytes()).to_vec(),
            HashAlgorithm::Sha384 => Sha384::digest(input.as_bytes()).to_vec(),
        };
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }
}

#[cfg(test)]
mod tests;
