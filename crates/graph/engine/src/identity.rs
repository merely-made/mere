// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Offline resolution of DID and WebID public identity data.
//!
//! This module never fetches a controller document. A host chooses and
//! supplies the document; these functions check its declared subject and
//! relationships before returning public key material.

pub mod did;
pub mod webid;

#[cfg(feature = "data-integrity")]
pub mod proof;

pub use did::{
    did_key_document, did_web_document_url, resolve_did_key, resolve_verification_method,
    validate_did_web_document,
};
pub use webid::verify_reciprocal_also_known_as;

/// A DID Document verification relationship used to authorize a method.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerificationRelationship {
    /// Authentication by the DID subject.
    Authentication,
    /// Assertion of claims by the DID subject.
    AssertionMethod,
    /// Agreement of a key with the DID subject.
    KeyAgreement,
    /// Invocation of a capability by the DID subject.
    CapabilityInvocation,
    /// Delegation of a capability by the DID subject.
    CapabilityDelegation,
}

impl VerificationRelationship {
    pub(super) const fn property(self) -> &'static str {
        match self {
            Self::Authentication => "authentication",
            Self::AssertionMethod => "assertionMethod",
            Self::KeyAgreement => "keyAgreement",
            Self::CapabilityInvocation => "capabilityInvocation",
            Self::CapabilityDelegation => "capabilityDelegation",
        }
    }
}

/// A public key authorized by a controller document for one purpose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedVerificationMethod {
    /// Absolute verification-method identifier.
    pub id: String,
    /// Controller identifier bound by the host-supplied document.
    pub controller: String,
    /// Public key decoded by Insigne's maintained multicodec codec.
    pub key: insigne::TypedKey,
}

/// A typed refusal while resolving or relating public identity documents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IdentityError {
    /// The DID or DID URL does not have the required method syntax.
    MalformedDid,
    /// The DID document uses a context outside the supported fixed contexts.
    UnsupportedDocumentContext,
    /// A DID method outside this supported slice was requested.
    UnsupportedDidMethod,
    /// Insigne refused the did:key key encoding.
    InvalidDidKey(insigne::KeyParseError),
    /// The did:web identifier cannot be mapped to a safe HTTPS URL.
    InvalidDidWebIdentifier,
    /// The caller supplied a document whose subject does not match the DID.
    ControllerSubjectMismatch,
    /// The verification method is absent or its identifier differs.
    VerificationMethodMissing,
    /// The method's declared controller does not match the expected subject.
    VerificationMethodControllerMismatch,
    /// The verification-method identifier is not an absolute DID URL.
    InvalidVerificationMethodId,
    /// The same method identifier has conflicting definitions in the document.
    ConflictingVerificationMethodDefinitions,
    /// Only Multikey methods with publicKeyMultibase are supported here.
    UnsupportedVerificationMethod,
    /// The Multikey multibase value is malformed or uses an unsupported codec.
    InvalidPublicKeyMultibase(insigne::KeyParseError),
    /// The method is not listed under the caller's requested relationship.
    VerificationRelationshipNotAuthorized,
    /// Caller-supplied did:key method material disagrees with the DID-derived key.
    DidKeyDocumentMismatch,
    /// The WebID profile subject differs from the supplied WebID.
    WebIdSubjectMismatch,
    /// The DID document subject differs from the supplied DID.
    DidSubjectMismatch,
    /// One of the reciprocal alsoKnownAs statements is absent.
    ReciprocalAlsoKnownAsMissing,
    /// An immutable did:key document attempts to add an alternate identifier.
    DidKeyCannotDeclareAlsoKnownAs,
}

impl core::fmt::Display for IdentityError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str(match self {
            Self::MalformedDid => "malformed DID or DID URL",
            Self::UnsupportedDocumentContext => "unsupported or rebinding DID document context",
            Self::UnsupportedDidMethod => "unsupported DID method",
            Self::InvalidDidKey(_) => "invalid did:key encoding",
            Self::InvalidDidWebIdentifier => "did:web cannot be mapped safely to HTTPS",
            Self::ControllerSubjectMismatch => "controller document subject mismatch",
            Self::VerificationMethodMissing => "verification method missing or mismatched",
            Self::VerificationMethodControllerMismatch => "verification method controller mismatch",
            Self::InvalidVerificationMethodId => {
                "verification method id is not an absolute DID URL"
            },
            Self::ConflictingVerificationMethodDefinitions => {
                "conflicting verification method definitions"
            },
            Self::UnsupportedVerificationMethod => "unsupported verification method type",
            Self::InvalidPublicKeyMultibase(_) => "invalid publicKeyMultibase",
            Self::VerificationRelationshipNotAuthorized => {
                "verification relationship does not authorize method"
            },
            Self::DidKeyDocumentMismatch => "did:key document material differs from its DID",
            Self::WebIdSubjectMismatch => "WebID profile subject mismatch",
            Self::DidSubjectMismatch => "DID document subject mismatch",
            Self::ReciprocalAlsoKnownAsMissing => "reciprocal alsoKnownAs link missing",
            Self::DidKeyCannotDeclareAlsoKnownAs => "immutable did:key cannot declare alsoKnownAs",
        })
    }
}

impl core::error::Error for IdentityError {}

#[cfg(test)]
mod tests;
