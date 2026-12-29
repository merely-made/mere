mod chain;
mod error;
mod json;
mod stated;
mod suite;
mod transform;

use serde_json::Value;

use super::VerificationRelationship;
use crate::ContextCache;
use chain::Proofs;

pub use error::ProofError;
pub use suite::Suite;

#[derive(Clone, Copy, Debug)]
pub struct ProofLimits {
    pub max_document_bytes: usize,
    pub max_proofs: usize,
    pub max_claims: usize,
    /// Absolute limit shared by all proofs and omission checks. None scales once by the largest input.
    pub max_hndq_calls: Option<usize>,
    /// Absolute limit shared by all proofs and omission checks. None scales once by the largest input.
    pub max_permutations: Option<usize>,
}

impl Default for ProofLimits {
    fn default() -> Self {
        Self {
            max_document_bytes: 256 * 1024,
            max_proofs: 16,
            max_claims: 128,
            max_hndq_calls: None,
            max_permutations: None,
        }
    }
}

/// Whose proofs the caller asks for, and what they have to say.
#[derive(Clone, Copy, Debug)]
pub struct ProofOptions<'a> {
    pub expected_controller: &'a str,
    pub purpose: VerificationRelationship,
    /// What the caller asked the signer to state. A proof for another domain or challenge is
    /// refused, and so is one that names either when the caller expects none.
    pub domain: &'a [&'a str],
    pub challenge: Option<&'a str>,
    /// Milliseconds since 1970 began. Without it, a proof or a key that runs out is refused.
    pub now_ms: Option<u64>,
    pub limits: ProofLimits,
}

impl<'a> ProofOptions<'a> {
    pub fn new(expected_controller: &'a str, purpose: VerificationRelationship) -> Self {
        Self {
            expected_controller,
            purpose,
            domain: &[],
            challenge: None,
            now_ms: None,
            limits: ProofLimits::default(),
        }
    }

    pub fn assertion(expected_controller: &'a str) -> Self {
        Self::new(
            expected_controller,
            VerificationRelationship::AssertionMethod,
        )
    }
}

#[derive(Clone, Debug)]
pub struct Verified {
    /// The expected controller's proofs. There is at least one, and all of them hold.
    pub proofs: Vec<VerifiedProof>,
    /// Those that they were made over, by whomever. They hold too.
    pub previous: Vec<VerifiedProof>,
    /// Where the proofs stand that nobody checked: someone else's, one for another purpose, or
    /// one in a suite that is not a [`Suite`].
    pub unchecked: Vec<usize>,
}

#[derive(Clone, Debug)]
pub struct VerifiedProof {
    /// Its place among the document's proofs.
    pub place: usize,
    pub id: Option<String>,
    pub suite: Suite,
    pub purpose: VerificationRelationship,
    pub controller: String,
    pub verification_method: String,
    pub created: Option<String>,
    pub expires: Option<String>,
    pub previous: Vec<String>,
    /// What was signed. The document that came in can hold more: other proofs, and under canonical
    /// JSON also contexts that were added later.
    pub document: Value,
    pub canonical_document: String,
    pub canonical_proof: String,
    pub document_hash: Vec<u8>,
    pub proof_hash: Vec<u8>,
    pub signature: Vec<u8>,
}

/// Checks a document's proofs as Data Integrity 1.0 says, for one controller and one purpose.
///
/// The caller vouches for the controllers' documents and for the contexts. A `did:key` is its own
/// document and need not be given.
pub fn verify(
    secured_document: &[u8],
    controllers: &[Value],
    contexts: &ContextCache,
    options: &ProofOptions<'_>,
) -> Result<Verified, ProofError> {
    Proofs::read(secured_document, controllers, contexts, options)?.verify()
}
