use oxrdf::{GraphName, NamedNode, NamedOrBlankNode, Term};
use serde_json::Value;

use crate::dataset::{IndexedDataset, View};

use super::{
    IdentityError, VerificationRelationship,
    did::{resolve_did_key, resolve_verification_method, validate_did_web_document},
};

pub const ALSO_KNOWN_AS_IRI: &str = "https://www.w3.org/ns/activitystreams#alsoKnownAs";

pub fn verify_reciprocal_also_known_as(
    did_document: &Value,
    webid_profile: &IndexedDataset,
    profile_graph: &GraphName,
    did: &str,
    webid: &str,
) -> Result<(), IdentityError> {
    validate_did_document(did_document, did)?;

    let webid_node =
        NamedNode::new(webid.to_owned()).map_err(|_| IdentityError::WebIdSubjectMismatch)?;
    let did_node = NamedNode::new(did.to_owned()).map_err(|_| IdentityError::DidSubjectMismatch)?;
    let predicate = NamedNode::new_unchecked(ALSO_KNOWN_AS_IRI);
    let did_to_webid = did_document
        .get("alsoKnownAs")
        .and_then(Value::as_array)
        .is_some_and(|values| values.iter().any(|value| value.as_str() == Some(webid)));
    if !did_to_webid {
        return Err(IdentityError::ReciprocalAlsoKnownAsMissing);
    }

    let webid_subject = NamedOrBlankNode::from(webid_node);
    let did_object = Term::NamedNode(did_node);
    let exact_relation = webid_profile
        .quads_matching(
            View::Live,
            Some(&webid_subject),
            Some(&predicate),
            Some(&did_object),
            Some(profile_graph),
        )
        .next()
        .is_some();
    if !exact_relation {
        let another_subject_has_relation = webid_profile
            .quads_matching(
                View::Live,
                None,
                Some(&predicate),
                Some(&did_object),
                Some(profile_graph),
            )
            .next()
            .is_some();
        if another_subject_has_relation {
            return Err(IdentityError::WebIdSubjectMismatch);
        }
        return Err(IdentityError::ReciprocalAlsoKnownAsMissing);
    }
    Ok(())
}

fn validate_did_document(document: &Value, did: &str) -> Result<(), IdentityError> {
    if document.get("id").and_then(Value::as_str) != Some(did) {
        return Err(IdentityError::DidSubjectMismatch);
    }
    if did.starts_with("did:key:") {
        let resolved = resolve_did_key(did)?;
        resolve_verification_method(
            document,
            did,
            &resolved.id,
            VerificationRelationship::AssertionMethod,
            None,
        )?;
        if document.get("alsoKnownAs").is_some() {
            return Err(IdentityError::DidKeyCannotDeclareAlsoKnownAs);
        }
        return Ok(());
    }
    if did.starts_with("did:web:") {
        return validate_did_web_document(did, document);
    }
    Err(IdentityError::UnsupportedDidMethod)
}
