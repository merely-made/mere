// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Local rule results in the same quad index as asserted facts (D275).

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

use eidetic::schema::Hash;
use muniment::journal::Seq;
use oxrdf::{GraphName, NamedNode, NamedOrBlankNode, Term};
use quadstore::{Quad, QuadIndex, QuadMeta, TermId};

use super::{IndexedDataset, ReadView, intern};

/// The rules and journal position selected for one complete materialization.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DerivedKey {
    pub rule_digest: Hash,
    pub cursor: Seq,
}

/// A rule evaluation's input identity, captured before the evaluator reads
/// the asserted projection. It is also bound to that projection's identity.
#[derive(Clone, Debug)]
pub struct Derivation {
    key: DerivedKey,
    revision: Arc<()>,
}

/// An evaluation must originate from this bound revision or its clone, even
/// when independently built datasets name the same cursor.
#[derive(Clone, Debug)]
pub(super) struct BoundRevision {
    pub(super) cursor: Seq,
    identity: Arc<()>,
}

impl BoundRevision {
    pub(super) fn new(cursor: Seq) -> Self {
        Self {
            cursor,
            identity: Arc::new(()),
        }
    }
}

/// An independent support for a conclusion. Its premises name held quads in
/// the input projection, including reifier quads when statement identity matters.
/// An evaluator can flatten chains of rules into their held premises.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DerivedSupport {
    pub method: NamedNode,
    pub premises: Vec<oxrdf::Quad>,
}

/// One conclusion and its support. Repeat its quad for another support.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DerivedFact {
    pub quad: oxrdf::Quad,
    pub support: DerivedSupport,
}

/// Why a materialization could not be admitted or read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DerivedError {
    /// The caller must bind the graph's journal cursor before deriving.
    Unbound,
    /// The requested cursor or the evaluation's projection is stale.
    StaleRevision,
    /// The requested rules have no complete materialization at this revision.
    Unavailable,
    /// An evaluation's support requires a quad absent from the held projection.
    MissingPremise(Box<oxrdf::Quad>),
}

impl fmt::Display for DerivedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unbound => f.write_str("the dataset has no bound journal cursor"),
            Self::StaleRevision => f.write_str("the derivation revision is stale"),
            Self::Unavailable => {
                f.write_str("the selected rules have no materialization at this revision")
            },
            Self::MissingPremise(quad) => write!(f, "the held projection does not support {quad}"),
        }
    }
}

impl std::error::Error for DerivedError {}

#[derive(Clone, Debug)]
pub(super) struct Materialization {
    derivation: Derivation,
    entries: HashMap<Quad, Membership>,
}

/// One physical held row serves either membership. A withdrawn assertion
/// still owns its separate history row. This ledger holds the support records
/// and membership, while all pattern reads use the same sorted quad index.
#[derive(Clone, Debug)]
struct Membership {
    asserted: bool,
    supports: HashSet<StoredSupport>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct StoredSupport {
    method: NamedNode,
    premises: Vec<Quad>,
}

impl Materialization {
    pub(super) fn asserted(&self, quad: &Quad) -> Option<bool> {
        self.entries.get(quad).map(|entry| entry.asserted)
    }

    pub(super) fn set_asserted(&mut self, quad: &Quad, asserted: bool) -> bool {
        let Some(entry) = self.entries.get_mut(quad) else {
            return false;
        };
        entry.asserted = asserted;
        true
    }
}

pub(super) fn held_assertion(
    index: &QuadIndex,
    layer: Option<&Materialization>,
    quad: &Quad,
) -> bool {
    layer
        .and_then(|layer| layer.asserted(quad))
        .unwrap_or_else(|| index.contains(quad, &QuadMeta::HELD))
}

impl IndexedDataset {
    /// Capture the input identity before evaluating rules over `View::Live`.
    ///
    /// # Errors
    /// Returns an error if the dataset has no cursor or `key` names another cursor.
    pub fn begin_derivation(&self, key: DerivedKey) -> Result<Derivation, DerivedError> {
        let bound = self.bound.as_ref().ok_or(DerivedError::Unbound)?;
        if key.cursor != bound.cursor {
            return Err(DerivedError::StaleRevision);
        }
        Ok(Derivation {
            key,
            revision: bound.identity.clone(),
        })
    }

    /// Replace this index's local materialization with a complete evaluation.
    /// Each distinct support is retained. Removing the last support leaves any
    /// assertion in place. Journal edits and ordinary RDF exports remain
    /// the asserted graph's responsibility.
    ///
    /// # Errors
    /// Refuses stale evaluation identities or missing held premises before
    /// interning conclusions or changing the current materialization.
    pub fn replace_derived(
        &mut self,
        derivation: Derivation,
        facts: impl IntoIterator<Item = DerivedFact>,
    ) -> Result<(), DerivedError> {
        if self
            .bound
            .as_ref()
            .is_none_or(|bound| !Arc::ptr_eq(&bound.identity, &derivation.revision))
        {
            return Err(DerivedError::StaleRevision);
        }
        let prepared: Vec<_> = facts
            .into_iter()
            .map(|DerivedFact { quad, support }| {
                let mut premises = support
                    .premises
                    .into_iter()
                    .map(|premise| {
                        self.lookup_quad(&premise)
                            .filter(|ids| held_assertion(&self.index, self.derived.as_ref(), ids))
                            .ok_or_else(|| DerivedError::MissingPremise(Box::new(premise)))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                premises.sort_unstable();
                premises.dedup();
                Ok((
                    quad,
                    StoredSupport {
                        method: support.method,
                        premises,
                    },
                ))
            })
            .collect::<Result<_, DerivedError>>()?;

        let mut entries = HashMap::<Quad, Membership>::new();
        for (quad, support) in prepared {
            let quad = intern(&mut self.terms, quad);
            let entry = entries.entry(quad).or_insert_with(|| Membership {
                asserted: held_assertion(&self.index, self.derived.as_ref(), &quad),
                supports: HashSet::new(),
            });
            entry.supports.insert(support);
        }
        self.update_derived_rows(&entries);
        self.derived = Some(Materialization {
            derivation,
            entries,
        });
        Ok(())
    }

    /// Read held assertions and derived facts together at this exact key.
    ///
    /// # Errors
    /// Refuses a stale cursor or a missing materialization for the exact rule
    /// digest and projection. A complete evaluation can have zero derived quads.
    pub fn derived_view(&self, key: &DerivedKey) -> Result<DerivedView<'_>, DerivedError> {
        let bound = self.bound.as_ref().ok_or(DerivedError::Unbound)?;
        if key.cursor != bound.cursor {
            return Err(DerivedError::StaleRevision);
        }
        let layer = self.derived.as_ref().ok_or(DerivedError::Unavailable)?;
        if layer.derivation.key != *key || !Arc::ptr_eq(&layer.derivation.revision, &bound.identity)
        {
            return Err(DerivedError::Unavailable);
        }
        Ok(DerivedView {
            dataset: self,
            layer,
        })
    }

    pub(super) fn clear_derived(&mut self) {
        if self.derived.is_some() {
            self.update_derived_rows(&HashMap::new());
            self.derived = None;
        }
    }

    fn update_derived_rows(&mut self, entries: &HashMap<Quad, Membership>) {
        let previous = self.derived.as_ref();
        let added: Vec<_> = entries
            .iter()
            .filter(|(quad, entry)| {
                !entry.asserted && previous.is_none_or(|old| !old.entries.contains_key(quad))
            })
            .map(|(&quad, _)| (quad, QuadMeta::HELD))
            .collect();
        let removed: Vec<_> = previous
            .into_iter()
            .flat_map(|old| &old.entries)
            .filter(|(quad, entry)| !entry.asserted && !entries.contains_key(quad))
            .map(|(&quad, _)| (quad, QuadMeta::HELD))
            .collect();
        if !added.is_empty() || !removed.is_empty() {
            self.index.apply(added, [], removed);
        }
    }

    fn lookup_quad(&self, quad: &oxrdf::Quad) -> Option<Quad> {
        let graph = match &quad.graph_name {
            GraphName::DefaultGraph => TermId::DEFAULT_GRAPH,
            GraphName::NamedNode(name) => self.terms.lookup(&name.clone().into())?,
            GraphName::BlankNode(name) => self.terms.lookup(&name.clone().into())?,
        };
        Some(Quad {
            subject: self.terms.lookup(&quad.subject.clone().into())?,
            predicate: self.terms.lookup(&quad.predicate.clone().into())?,
            object: self.terms.lookup(&quad.object)?,
            graph,
        })
    }
}

/// The combined RDF read for one checked materialization. It borrows the
/// dataset so that refresh or replacement cannot change a read in progress.
#[derive(Clone, Copy, Debug)]
pub struct DerivedView<'a> {
    pub(crate) dataset: &'a IndexedDataset,
    layer: &'a Materialization,
}

impl<'a> DerivedView<'a> {
    /// Held assertions and derived quads, each yielded once.
    pub fn quads(self) -> impl Iterator<Item = oxrdf::Quad> + 'a {
        self.dataset.read_quads(ReadView::Combined)
    }

    /// Indexed pattern reads through the combined view. `None` is a wildcard.
    pub fn quads_matching(
        self,
        subject: Option<&NamedOrBlankNode>,
        predicate: Option<&NamedNode>,
        object: Option<&Term>,
        graph: Option<&GraphName>,
    ) -> impl Iterator<Item = oxrdf::Quad> + use<'a> {
        self.dataset
            .read_matching(ReadView::Combined, subject, predicate, object, graph)
    }

    /// The independent supports for `quad`, in no promised order.
    pub fn supports(self, quad: &oxrdf::Quad) -> Vec<DerivedSupport> {
        self.dataset
            .lookup_quad(quad)
            .and_then(|quad| self.layer.entries.get(&quad))
            .into_iter()
            .flat_map(|entry| &entry.supports)
            .map(|support| DerivedSupport {
                method: support.method.clone(),
                premises: support
                    .premises
                    .iter()
                    .map(|quad| self.dataset.externalize_quad(quad))
                    .collect(),
            })
            .collect()
    }
}
