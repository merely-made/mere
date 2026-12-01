// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! WebID-to-DID reciprocal `alsoKnownAs` checks over engine-parsed RDF.

use oxrdf::{GraphName, NamedNode, NamedOrBlankNode, Term};
use serde_json::Value;

use crate::dataset::{IndexedDataset, View};

use super::{
    IdentityError, VerificationRelationship,
    did::{resolve_did_key, resolve_verification_method, validate_did_web_document},
};

/// The full ActivityStreams `alsoKnownAs` predicate used by the DID Core
/// vocabulary mapping. Similar predicates such as `owl:sameAs` do not count.
pub const ALSO_KNOWN_AS_IRI: &str = "https://www.w3.org/ns/activitystreams#alsoKnownAs";

/// Check reciprocal DID/WebID declarations using a host-supplied DID document
/// and a WebID profile parsed by Mere's RDF format layer.
///
/// `profile_graph` is an explicit scope selected by the caller. The check
/// reads only held quads from that graph, so a link in an unrelated named
/// graph cannot satisfy the profile side. The DID document is validated for
/// the supported method (`did:key` or `did:web`) before its `alsoKnownAs` is
/// considered. This function neither fetches nor proves control of either
/// identifier.
///
/// # Errors
/// Returns a typed [`IdentityError`] when the DID document is invalid, either
/// subject does not match, or either direction of the reciprocal link is
/// absent from the selected documents/graph.
pub fn verify_reciprocal_also_known_as(
    did_document: &Value,
    webid_profile: &IndexedDataset,
    profile_graph: &GraphName,
    did: &str,
    webid: &str,
) -> Result<(), IdentityError> {
    validate_did_document(did_document, did)?;

    let webid_node = NamedNode::new(webid).map_err(|_| IdentityError::WebIdSubjectMismatch)?;
    let did_node = NamedNode::new(did).map_err(|_| IdentityError::DidSubjectMismatch)?;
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
