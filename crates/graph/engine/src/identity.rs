pub mod credential;
pub mod did;
mod moment;
pub mod webid;

#[cfg(feature = "data-integrity")]
pub mod proof;

pub use did::{
    did_key_document, did_web_document_url, resolve_did_key, resolve_verification_method,
    validate_did_web_document,
};
pub use webid::verify_reciprocal_also_known_as;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerificationRelationship {
    Authentication,
    AssertionMethod,
    KeyAgreement,
    CapabilityInvocation,
    CapabilityDelegation,
}

impl VerificationRelationship {
    const ALL: [Self; 5] = [
        Self::Authentication,
        Self::AssertionMethod,
        Self::KeyAgreement,
        Self::CapabilityInvocation,
        Self::CapabilityDelegation,
    ];

    pub(super) const fn property(self) -> &'static str {
        match self {
            Self::Authentication => "authentication",
            Self::AssertionMethod => "assertionMethod",
            Self::KeyAgreement => "keyAgreement",
            Self::CapabilityInvocation => "capabilityInvocation",
            Self::CapabilityDelegation => "capabilityDelegation",
        }
    }

    #[cfg_attr(not(feature = "data-integrity"), allow(dead_code))]
    pub(super) fn named(property: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|relationship| relationship.property() == property)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedVerificationMethod {
    pub id: String,
    pub controller: String,
    pub key: insigne::TypedKey,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IdentityError {
    MalformedDid,
    UnsupportedDocumentContext,
    UnsupportedDidMethod,
    InvalidControllerId,
    InvalidDidKey(insigne::KeyParseError),
    InvalidDidWebIdentifier,
    ControllerSubjectMismatch,
    VerificationMethodMissing,
    VerificationMethodControllerMismatch,
    InvalidVerificationMethodId,
    ConflictingVerificationMethodDefinitions,
    UnsupportedVerificationMethod,
    InvalidPublicKeyMultibase(insigne::KeyParseError),
    VerificationRelationshipNotAuthorized,
    InvalidVerificationMethodEnd,
    VerificationMethodEnded,
    TimeNeeded,
    DidKeyDocumentMismatch,
    WebIdSubjectMismatch,
    DidSubjectMismatch,
    ReciprocalAlsoKnownAsMissing,
    DidKeyCannotDeclareAlsoKnownAs,
}

impl core::fmt::Display for IdentityError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str(match self {
            Self::MalformedDid => "malformed DID or DID URL",
            Self::UnsupportedDocumentContext => "unsupported or rebinding DID document context",
            Self::UnsupportedDidMethod => "unsupported DID method",
            Self::InvalidControllerId => "a controller's id must be an absolute URL",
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
            Self::InvalidVerificationMethodEnd => {
                "a verification method's expires and revoked must be dates with times"
            },
            Self::VerificationMethodEnded => "verification method was revoked or has expired",
            Self::TimeNeeded => "verification method runs out, and no time was given",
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
