use std::any::Any;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

use eidetic::schema::Hash;
use muniment::journal::Seq;
use oxrdf::{GraphName, NamedNode, NamedOrBlankNode, Term};
use quadstore::{Quad, QuadMeta};

use super::{IndexedDataset, ReadView, Terms, intern, internal_quad};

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

/// What the rules worked out from a dataset. Its layer asks it for the premises of a fact.
#[cfg_attr(not(feature = "query"), allow(dead_code))]
pub(crate) trait Evidence: Any + fmt::Debug + Send + Sync {
    /// The derived quads that are not held too. `terms` are those of the dataset, still as they were, and get the
    /// new ones.
    fn quads<'a>(&'a self, terms: &'a mut Terms) -> Box<dyn Iterator<Item = Quad> + 'a>;
    /// Whether a quad is derived, held or not.
    fn derives(&self, quad: &oxrdf::Quad) -> bool;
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

/// The rules' part of the dataset. The index has the derived quads that are not held too.
#[derive(Clone, Debug)]
pub(super) struct Materialization {
    derivation: Derivation,
    /// All derived quads with their proofs, unless there is `evidence`.
    given: HashMap<Quad, HashSet<StoredSupport>>,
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

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct StoredSupport {
    method: NamedNode,
    premises: Vec<Quad>,
}

impl Materialization {
    /// Remembers that a held statement came or went, for a later run to carry forward.
    pub(super) fn note(&mut self, quad: Quad, held: bool) {
        if self.evidence.is_some() {
            self.since.insert(quad, held);
        }
    }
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
                            .filter(|ids| self.index.contains(ids, &QuadMeta::HELD))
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

        let mut given = HashMap::<Quad, HashSet<StoredSupport>>::new();
        for (quad, support) in prepared {
            let quad = intern(&mut self.terms, &quad);
            given.entry(quad).or_default().insert(support);
        }
        self.index.clear_derived();
        self.index.derive(given.keys().copied(), []);
        self.derived = Some(Materialization {
            derivation,
            given,
            evidence: None,
            since: HashMap::new(),
        });
        Ok(())
    }

    /// Lays down what was worked out from this dataset, as it is.
    #[cfg(feature = "query")]
    pub(crate) fn replace_derived_with(
        &mut self,
        derivation: Derivation,
        evidence: Arc<dyn Evidence>,
    ) -> Result<(), DerivedError> {
        self.check_revision(&derivation)?;
        self.index.clear_derived();
        self.index.derive(evidence.quads(&mut self.terms), []);
        self.derived = Some(Materialization {
            derivation,
            given: HashMap::new(),
            evidence: Some(evidence),
            since: HashMap::new(),
        });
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

    /// Moves the layer that [`Self::take_earlier`] read to the current revision. `removed` and `added` say what is
    /// derived no more or anew, held or not. What is `gone` was held, and can still be derived.
    #[cfg(feature = "query")]
    pub(crate) fn carry_derived(
        &mut self,
        derivation: Derivation,
        evidence: Arc<dyn Evidence>,
        gone: &[oxrdf::Quad],
        removed: &[oxrdf::Quad],
        added: &[oxrdf::Quad],
    ) -> Result<(), DerivedError> {
        self.check_revision(&derivation)?;
        let gone = gone.iter().filter(|quad| evidence.derives(quad));
        let added = added.iter().chain(gone);
        let added: Vec<_> = added.map(|quad| intern(&mut self.terms, quad)).collect();
        let removed = removed.iter().filter_map(|quad| self.lookup_quad(quad));
        let removed: Vec<_> = removed.collect();
        let layer = self.derived.as_mut().ok_or(DerivedError::Unavailable)?;
        self.index.derive(added, removed);
        layer.derivation = derivation;
        layer.evidence = Some(evidence);
        Ok(())
    }

    fn check_revision(&self, derivation: &Derivation) -> Result<(), DerivedError> {
        match &self.bound {
            Some(bound) if Arc::ptr_eq(&bound.identity, &derivation.revision) => Ok(()),
            _ => Err(DerivedError::StaleRevision),
        }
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
        self.index.clear_derived();
        self.derived = None;
    }

    fn lookup_quad(&self, quad: &oxrdf::Quad) -> Option<Quad> {
        internal_quad(quad, |term| self.terms.lookup(term))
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
            .and_then(|quad| self.layer.given.get(&quad))
            .into_iter()
            .flatten()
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
