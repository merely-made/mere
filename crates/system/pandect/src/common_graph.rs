//! The durable graph holds assertions, not copies of domain objects.
//! A read combines it with the current, independently admitted owner facts.
use catchment::{HomeId, MereId, SessionId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

/// A page occurrence and a resource may coexist, even at the same UUID.
/// Changing which page shows a resource cannot retarget its links.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Kind {
    #[default]
    Surface,
    Resource,
}

/// A domain record within a session. Store IDs already distinguish homes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    pub store: MereId,
    pub session: SessionId,
    #[serde(default)]
    pub kind: Kind,
    pub node: Uuid,
}

impl Reference {
    pub fn valid(&self) -> bool {
        !self.store.0.is_nil() && !self.session.0.is_nil() && !self.node.is_nil()
    }
}

/// The predicate is a relation-kind identity, never guest-controlled text
/// that could smuggle a protected endpoint's title into the graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assertion {
    pub id: Uuid,
    pub source: Reference,
    pub predicate: Uuid,
    pub target: Reference,
    pub via: String,
    pub created_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ledger {
    pub home: HomeId,
    assertions: BTreeMap<Uuid, Assertion>,
    withdrawn: BTreeSet<Uuid>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Edge {
    Visible(Assertion),
    /// No assertion handle, predicate, output slot, address, or shared
    /// pseudonym for the hidden end. This cannot be used for traversal.
    Restricted {
        source: Reference,
    },
}

impl Ledger {
    pub fn empty(home: HomeId) -> Self {
        Self {
            home,
            assertions: BTreeMap::new(),
            withdrawn: BTreeSet::new(),
        }
    }

    /// # Errors
    /// Reject foreign or malformed references and conflicting replay.
    /// The caller verifies that the source belongs to this home and that
    /// both endpoints are permitted at publication.
    pub fn assert(&mut self, value: Assertion) -> Result<bool, String> {
        if value.id.is_nil()
            || value.predicate.is_nil()
            || !value.source.valid()
            || !value.target.valid()
            || value.via.trim().is_empty()
            || value.via.len() > 256
            || value.via.chars().any(char::is_control)
        {
            return Err("invalid link assertion".into());
        }
        if let Some(old) = self.assertions.get(&value.id) {
            if old != &value {
                return Err("conflicting assertion identity".into());
            }
            return Ok(false);
        }
        self.assertions.insert(value.id, value);
        Ok(true)
    }

    pub fn held(&self, id: Uuid) -> Option<&Assertion> {
        self.assertions
            .get(&id)
            .filter(|_| !self.withdrawn.contains(&id))
    }

    /// A withdrawal never rewrites or deletes either owner's data.
    pub fn withdraw(&mut self, id: Uuid) -> bool {
        self.assertions.contains_key(&id) && self.withdrawn.insert(id)
    }

    /// # Errors
    /// Reject corrupted records and attempts to move links between homes.
    pub fn merge(&mut self, other: &Self, owns: impl Fn(MereId) -> bool) -> Result<bool, String> {
        if self.home != other.home
            || !other
                .withdrawn
                .iter()
                .all(|i| other.assertions.contains_key(i))
        {
            return Err("foreign or malformed link history".into());
        }
        let mut next = self.clone();
        for (&key, entry) in &other.assertions {
            if entry.id != key || !owns(entry.source.store) {
                return Err("foreign assertion source".into());
            }
            next.assert(entry.clone())?;
        }
        next.withdrawn.extend(&other.withdrawn);
        let changed = *self != next;
        *self = next;
        Ok(changed)
    }

    pub fn references(&self) -> impl Iterator<Item = Reference> + '_ {
        self.assertions
            .values()
            .filter(|a| !self.withdrawn.contains(&a.id))
            .flat_map(|a| [a.source, a.target])
    }

    /// Each endpoint must have been disclosed independently. No facts,
    /// counts or stubs survive when the source itself is not readable.
    pub fn project(&self, visible: impl Fn(Reference) -> bool) -> Vec<Edge> {
        self.assertions
            .values()
            .filter_map(|a| {
                if self.withdrawn.contains(&a.id) || !visible(a.source) {
                    return None;
                }
                Some(if visible(a.target) {
                    Edge::Visible(a.clone())
                } else {
                    Edge::Restricted { source: a.source }
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn edge() -> Assertion {
        let endpoint = || Reference {
            store: MereId(Uuid::new_v4()),
            session: SessionId::new(),
            kind: Kind::Surface,
            node: Uuid::new_v4(),
        };
        Assertion {
            id: Uuid::new_v4(),
            source: endpoint(),
            predicate: Uuid::new_v4(),
            target: endpoint(),
            via: "woodshed".into(),
            created_at_ms: 1,
        }
    }
    #[test]
    fn a_surface_never_substitutes_for_the_resource_it_shows() {
        let mut value = edge();
        value.target = Reference {
            kind: Kind::Resource,
            ..value.source
        };
        let mut ledger = Ledger::empty(HomeId(Uuid::new_v4()));
        ledger.assert(value.clone()).unwrap();
        assert_eq!(
            ledger.project(|r| r == value.source),
            [Edge::Restricted {
                source: value.source
            }]
        );
        assert!(ledger.project(|r| r == value.target).is_empty());
    }

    #[test]
    fn visibility_never_traverses_a_grant() {
        let mut ledger = Ledger::empty(HomeId(Uuid::new_v4()));
        let a = edge();
        assert!(ledger.assert(a.clone()).unwrap());
        assert!(ledger.project(|r| r != a.source).is_empty());
        let hidden = ledger.project(|r| r != a.target);
        let text = serde_json::to_string(&hidden).unwrap();
        for secret in [
            a.id,
            a.target.node,
            a.target.store.0,
            a.target.session.0,
            a.predicate,
        ] {
            assert!(!text.contains(&secret.to_string()))
        }
        assert_eq!(hidden, [Edge::Restricted { source: a.source }]);
        assert_eq!(ledger.project(|_| true), [Edge::Visible(a)]);
    }
    #[test]
    fn merge_preserves_identity_and_does_not_resurrect() {
        let mut a = Ledger::empty(HomeId(Uuid::new_v4()));
        let first = edge();
        a.assert(first.clone()).unwrap();
        let mut b = a.clone();
        assert!(b.withdraw(first.id));
        let mut foreign = b.clone();
        foreign.home = HomeId(Uuid::new_v4());
        let before = a.clone();
        assert!(a.merge(&foreign, |_| true).is_err());
        assert!(a.merge(&b, |_| false).is_err());
        assert_eq!(a, before);
        a.assert(edge()).unwrap();
        let old = a.clone();
        a.merge(&b, |_| true).unwrap();
        b.merge(&old, |_| true).unwrap();
        assert_eq!(a, b);
        assert!(!a.merge(&old, |_| true).unwrap());
        assert!(a.held(first.id).is_none());
        assert_eq!(a.project(|_| true).len(), 1);
        assert!(
            a.assert(Assertion {
                via: "changed".into(),
                ..first
            })
            .is_err()
        );
    }
}
