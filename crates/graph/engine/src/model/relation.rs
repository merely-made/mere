use std::fmt;

use crate::profile::core::{self, ids};
use crate::profile::intern::{Durability, TermId, TermTable};

#[path = "relation/legacy.rs"]
pub mod legacy;
#[path = "relation/stored.rs"]
pub mod stored;

#[derive(Clone, Copy)]
pub struct Vocabulary(&'static TermTable);

impl Vocabulary {
    pub fn core() -> Self {
        Self(core::terms())
    }

    pub fn new(terms: &'static TermTable) -> Self {
        Self(terms)
    }

    pub fn terms(self) -> &'static TermTable {
        self.0
    }

    pub fn family(self, predicate: &str) -> Option<TermId> {
        self.0.family(predicate)
    }

    pub fn relation_family(self, predicate: &str) -> TermId {
        self.family(predicate).unwrap_or(ids::FAMILY_SEMANTIC)
    }

    pub fn is_semantic(self, predicate: &str) -> bool {
        self.relation_family(predicate) == ids::FAMILY_SEMANTIC
    }

    pub fn is_session_only(self, predicate: &str) -> bool {
        self.0.row(predicate).durability == Durability::Session
    }
}

impl Default for Vocabulary {
    fn default() -> Self {
        Self::core()
    }
}

impl PartialEq for Vocabulary {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Vocabulary {}

impl fmt::Debug for Vocabulary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Vocabulary({} terms)", self.0.len())
    }
}

#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    serde::Serialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub enum RelationSelector {
    Family(String),
    Predicate(String),
}

impl RelationSelector {
    pub fn family(family: TermId) -> Self {
        Self::Family(core::iri(family).to_owned())
    }

    pub fn predicate(predicate: impl Into<String>) -> Self {
        Self::Predicate(predicate.into())
    }

    pub fn matches(&self, predicate: &str, vocabulary: Vocabulary) -> bool {
        match self {
            Self::Family(family) => {
                vocabulary
                    .terms()
                    .iri(vocabulary.relation_family(predicate))
                    == Some(family)
            },
            Self::Predicate(iri) => iri == predicate,
        }
    }
}

impl<'de> serde::Deserialize<'de> for RelationSelector {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error as _;
        let map = std::collections::BTreeMap::<String, String>::deserialize(deserializer)?;
        let mut entries = map.into_iter();
        let (Some((key, value)), None) = (entries.next(), entries.next()) else {
            return Err(D::Error::custom("a selector holds exactly one entry"));
        };
        match key.as_str() {
            "Predicate" => Ok(Self::Predicate(value)),
            "Family" if legacy::is_iri(&value) => Ok(Self::Family(value)),
            _ => Err(crate::model::old_form::refuse(
                crate::model::old_form::FAMILY_NAMES,
            )),
        }
    }
}
