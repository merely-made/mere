use std::any::Any;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

use eidetic::schema::Hash;
use muniment::journal::Seq;
use oxrdf::{GraphName, NamedNode, NamedOrBlankNode, Term};
use quadstore::{Quad, QuadIndex, QuadMeta, TermId};

use super::{IndexedDataset, ReadView, intern};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DerivedKey {
    pub rule_digest: Hash,
    pub cursor: Seq,
}

#[derive(Clone, Debug)]
pub struct Derivation {
    key: DerivedKey,
    revision: Arc<()>,
}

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DerivedSupport {
    pub method: NamedNode,
    pub premises: Vec<oxrdf::Quad>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DerivedFact {
    pub quad: oxrdf::Quad,
    pub support: DerivedSupport,
}

/// The ways one fact can be derived, each by the held statements it needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Routes {
    pub supports: Vec<DerivedSupport>,
    /// `false` when the limit left some out.
    pub complete: bool,
}

/// Where a layer finds the premises of its facts when it does not store them.
pub(crate) trait Evidence: Any + fmt::Debug + Send + Sync {
    fn kept(&self, quad: &oxrdf::Quad) -> Option<DerivedSupport>;
    fn routes(&self, quad: &oxrdf::Quad, limit: usize) -> Result<Routes, String>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DerivedError {
    Unbound,
    StaleRevision,
    Unavailable,
    MissingPremise(Box<oxrdf::Quad>),
    Evidence(String),
}

impl fmt::Display for DerivedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unbound => f.write_str("the dataset has no bound journal cursor"),
            Self::StaleRevision => f.write_str("the derivation revision is stale"),
            Self::Unavailable => {
                f.write_str("the selected rules have no materialization at this revision")
            },
            Self::Evidence(error) => write!(f, "the evidence could not be worked out: {error}"),
            Self::MissingPremise(quad) => write!(f, "the held projection does not support {quad}"),
        }
    }
}

impl std::error::Error for DerivedError {}

#[derive(Clone, Debug)]
pub(super) struct Materialization {
    derivation: Derivation,
    entries: HashMap<Quad, Membership>,
    evidence: Option<Arc<dyn Evidence>>,
    /// Held statements that came (`true`) or went since the layer was laid down.
    since: HashMap<Quad, bool>,
}

/// A layer from an earlier revision that can be carried forward instead of worked out again.
#[cfg(feature = "query")]
pub(crate) struct Earlier {
    pub evidence: Arc<dyn Evidence>,
    pub removed: Vec<oxrdf::Quad>,
    pub added: Vec<oxrdf::Quad>,
}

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

    /// Remembers that a held statement came or went, for a later run to carry forward.
    pub(super) fn note(&mut self, quad: Quad, held: bool) {
        if self.evidence.is_some() {
            self.since.insert(quad, held);
        }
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

    pub fn replace_derived(
        &mut self,
        derivation: Derivation,
        facts: impl IntoIterator<Item = DerivedFact>,
    ) -> Result<(), DerivedError> {
        self.check_revision(&derivation)?;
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
        self.lay(derivation, entries, None);
        Ok(())
    }

    /// Lays down facts whose premises `evidence` answers for. It was worked out from this dataset, so
    /// its premises are held here.
    #[cfg(feature = "query")]
    pub(crate) fn replace_derived_with(
        &mut self,
        derivation: Derivation,
        quads: impl IntoIterator<Item = oxrdf::Quad>,
        evidence: Arc<dyn Evidence>,
    ) -> Result<(), DerivedError> {
        self.check_revision(&derivation)?;
        let entries = quads
            .into_iter()
            .map(|quad| {
                let quad = intern(&mut self.terms, quad);
                let membership = Membership {
                    asserted: held_assertion(&self.index, self.derived.as_ref(), &quad),
                    supports: HashSet::new(),
                };
                (quad, membership)
            })
            .collect();
        self.lay(derivation, entries, Some(evidence));
        Ok(())
    }

    /// Takes the evidence of a layer that an edit has left behind, when `key` asks for the same rules.
    #[cfg(feature = "query")]
    pub(crate) fn take_earlier(&mut self, key: &DerivedKey) -> Option<Earlier> {
        let bound = self.bound.as_ref()?;
        let layer = self.derived.as_mut()?;
        if layer.derivation.key.rule_digest != key.rule_digest
            || Arc::ptr_eq(&layer.derivation.revision, &bound.identity)
        {
            return None;
        }
        let evidence = layer.evidence.take()?;
        let (added, removed): (Vec<_>, Vec<_>) = std::mem::take(&mut layer.since)
            .into_iter()
            .partition(|(_, held)| *held);
        let quads = |rows: Vec<(Quad, bool)>| {
            rows.iter()
                .map(|(quad, _)| self.externalize_quad(quad))
                .collect()
        };
        Some(Earlier {
            evidence,
            removed: quads(removed),
            added: quads(added),
        })
    }

    /// Moves the layer that [`Self::take_earlier`] read to the current revision.
    #[cfg(feature = "query")]
    pub(crate) fn carry_derived(
        &mut self,
        derivation: Derivation,
        removed: Vec<oxrdf::Quad>,
        added: Vec<oxrdf::Quad>,
        evidence: Arc<dyn Evidence>,
    ) -> Result<(), DerivedError> {
        self.check_revision(&derivation)?;
        let mut layer = self.derived.take().ok_or(DerivedError::Unavailable)?;
        let (mut came, mut went) = (Vec::new(), Vec::new());
        for quad in removed {
            let quad = intern(&mut self.terms, quad);
            if layer
                .entries
                .remove(&quad)
                .is_some_and(|entry| !entry.asserted)
            {
                went.push((quad, QuadMeta::HELD));
            }
        }
        for quad in added {
            let quad = intern(&mut self.terms, quad);
            let asserted = self.index.contains(&quad, &QuadMeta::HELD);
            if !asserted {
                came.push((quad, QuadMeta::HELD));
            }
            let supports = HashSet::new();
            layer
                .entries
                .insert(quad, Membership { asserted, supports });
        }
        self.index.apply(came, [], went);
        self.derived = Some(Materialization {
            derivation,
            evidence: Some(evidence),
            ..layer
        });
        Ok(())
    }

    fn check_revision(&self, derivation: &Derivation) -> Result<(), DerivedError> {
        match &self.bound {
            Some(bound) if Arc::ptr_eq(&bound.identity, &derivation.revision) => Ok(()),
            _ => Err(DerivedError::StaleRevision),
        }
    }

    fn lay(
        &mut self,
        derivation: Derivation,
        entries: HashMap<Quad, Membership>,
        evidence: Option<Arc<dyn Evidence>>,
    ) {
        self.update_derived_rows(&entries);
        self.derived = Some(Materialization {
            derivation,
            entries,
            evidence,
            since: HashMap::new(),
        });
    }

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

#[derive(Clone, Copy, Debug)]
pub struct DerivedView<'a> {
    pub(crate) dataset: &'a IndexedDataset,
    layer: &'a Materialization,
}

impl<'a> DerivedView<'a> {
    pub fn quads(self) -> impl Iterator<Item = oxrdf::Quad> + 'a {
        self.dataset.read_quads(ReadView::Combined)
    }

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

    /// What is kept for a fact: the proofs given to [`IndexedDataset::replace_derived`], or the one a
    /// rule run keeps. [`Self::routes`] finds the others.
    pub fn supports(self, quad: &oxrdf::Quad) -> Vec<DerivedSupport> {
        if let Some(evidence) = &self.layer.evidence {
            return evidence.kept(quad).into_iter().collect();
        }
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

    /// Every way a fact can be derived, worked out now. `limit` bounds how many are followed for any
    /// one statement on the way.
    pub fn routes(self, quad: &oxrdf::Quad, limit: usize) -> Result<Routes, DerivedError> {
        match &self.layer.evidence {
            Some(evidence) => evidence.routes(quad, limit).map_err(DerivedError::Evidence),
            None => Ok(Routes {
                supports: self.supports(quad),
                complete: true,
            }),
        }
    }
}
