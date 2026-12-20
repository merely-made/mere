use std::fmt;

use uuid::Uuid;

use crate::profile::core;

#[path = "stored_nested.rs"]
pub mod nested;

pub fn predicate_uuid(predicate: &str) -> Uuid {
    Uuid::new_v5(&Uuid::NAMESPACE_URL, predicate.as_bytes())
}

pub fn stored_iri(predicate: &str) -> Option<&str> {
    core::terms()
        .entry(predicate)
        .is_none()
        .then_some(predicate)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoredPredicateError {
    Missing,
    Mismatch { uuid: Uuid, iri: String },
    Unresolved(Uuid),
    TextOnly(String),
}

impl fmt::Display for StoredPredicateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing => f.write_str("a stored relation names no predicate"),
            Self::Mismatch { uuid, iri } => {
                write!(f, "predicate_uuid {uuid} is not the UUIDv5 of {iri}")
            },
            Self::Unresolved(uuid) => write!(
                f,
                "predicate_uuid {uuid} names no core term and the record carries no IRI"
            ),
            Self::TextOnly(iri) => write!(
                f,
                "{}: {iri}",
                crate::model::old_form::message(crate::model::old_form::PREDICATE_TEXT)
            ),
        }
    }
}

impl std::error::Error for StoredPredicateError {}

pub fn read_predicate(
    uuid: Option<Uuid>,
    iri: Option<String>,
) -> Result<String, StoredPredicateError> {
    match (uuid, iri) {
        (None, None) => Err(StoredPredicateError::Missing),
        (None, Some(iri)) => Err(StoredPredicateError::TextOnly(iri)),
        (Some(uuid), Some(iri)) if predicate_uuid(&iri) != uuid => {
            Err(StoredPredicateError::Mismatch { uuid, iri })
        },
        (Some(_), Some(iri)) => Ok(iri),
        (Some(uuid), None) => {
            let terms = core::terms();
            terms
                .id_of_uuid(&uuid)
                .and_then(|id| terms.iri(id))
                .map(str::to_owned)
                .ok_or(StoredPredicateError::Unresolved(uuid))
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::core::ids;

    #[test]
    fn a_core_term_stores_its_uuid_alone_and_reads_back() {
        let cites = core::iri(ids::REL_CITES);
        assert_eq!(stored_iri(cites), None);
        assert_eq!(
            read_predicate(Some(predicate_uuid(cites)), None).unwrap(),
            cites
        );
        assert_eq!(
            core::terms().get(ids::REL_CITES).unwrap().uuid,
            predicate_uuid(cites)
        );
    }

    #[test]
    fn a_non_core_predicate_needs_its_iri() {
        let open = "urn:mere:test:open";
        assert_eq!(stored_iri(open), Some(open));
        assert_eq!(
            read_predicate(Some(predicate_uuid(open)), Some(open.into())).unwrap(),
            open
        );
        assert_eq!(
            read_predicate(Some(predicate_uuid(open)), None),
            Err(StoredPredicateError::Unresolved(predicate_uuid(open)))
        );
    }

    #[test]
    fn a_wrong_uuid_and_an_old_record_are_refused() {
        let cites = core::iri(ids::REL_CITES);
        let quotes = predicate_uuid(core::iri(ids::REL_QUOTES));
        assert!(matches!(
            read_predicate(Some(quotes), Some(cites.into())),
            Err(StoredPredicateError::Mismatch { .. })
        ));
        let old = read_predicate(None, Some(cites.into())).unwrap_err();
        assert_eq!(old, StoredPredicateError::TextOnly(cites.into()));
        assert_eq!(
            crate::model::old_form::form_in(&old.to_string()),
            Some(crate::model::old_form::PREDICATE_TEXT)
        );
        assert_eq!(
            read_predicate(None, None),
            Err(StoredPredicateError::Missing)
        );
    }
}
