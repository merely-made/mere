use std::fmt;

use super::Suite;
use crate::identity::IdentityError;
use crate::{CanonError, IngestError};

#[derive(Debug)]
pub enum ProofError {
    DocumentLimit,
    ProofLimit,
    ClaimLimit,
    Json(serde_json::Error),
    InvalidDocument,
    MissingProof,
    MissingContext,
    ContextMismatch,
    /// None of the document's proofs is by this controller.
    NoProofBy(String),
    /// A suite, or a type of proof, that is not checked here.
    UnsupportedProof(String),
    UnsupportedProofOption(String),
    InvalidProofOption(&'static str),
    WrongPurpose,
    WrongDomain,
    WrongChallenge,
    /// The proof runs out, and the caller gave no time to compare that with.
    TimeNeeded,
    Expired,
    RepeatedProofId(String),
    MissingPreviousProof(String),
    CircularProofs,
    /// A proof that another one was made over does not hold.
    Previous(String, Box<ProofError>),
    /// The caller gave no document for this controller.
    ControllerNeeded(String),
    Identity(IdentityError),
    WrongKey(Suite),
    InvalidSignatureEncoding,
    SignatureMismatch,
    InvalidProofConfiguration,
    JsonLd(IngestError),
    Canonical(CanonError),
    UnmappedClaim(String),
    InexactNumber(String),
}

impl fmt::Display for ProofError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DocumentLimit => f.write_str("secured document exceeds its byte limit"),
            Self::ProofLimit => f.write_str("secured document has more proofs than its limit"),
            Self::ClaimLimit => f.write_str("secured document exceeds its claim check limit"),
            Self::Json(error) => write!(f, "invalid secured JSON: {error}"),
            Self::InvalidDocument => f.write_str("the secured document must be a JSON object"),
            Self::MissingProof => f.write_str("the document has no proof"),
            Self::MissingContext => f.write_str("the secured document needs a JSON-LD context"),
            Self::ContextMismatch => {
                f.write_str("the proof states another context than the document")
            },
            Self::NoProofBy(controller) => write!(f, "the document has no proof by {controller}"),
            Self::UnsupportedProof(name) => write!(f, "{name:?} proofs are not supported"),
            Self::UnsupportedProofOption(key) => write!(f, "unsupported proof option {key:?}"),
            Self::InvalidProofOption(key) => write!(f, "invalid proof option {key:?}"),
            Self::WrongPurpose => f.write_str("the proof was made for another purpose"),
            Self::WrongDomain => f.write_str("the proof's domain is not the expected one"),
            Self::WrongChallenge => f.write_str("the proof's challenge is not the expected one"),
            Self::TimeNeeded => f.write_str("the proof runs out, and no time was given"),
            Self::Expired => f.write_str("the proof has expired"),
            Self::RepeatedProofId(id) => write!(f, "two proofs are called {id}"),
            Self::MissingPreviousProof(id) => write!(f, "the previous proof {id} is missing"),
            Self::CircularProofs => f.write_str("the proofs name each other in a circle"),
            Self::Previous(id, error) => write!(f, "the previous proof {id} fails: {error}"),
            Self::ControllerNeeded(controller) => {
                write!(f, "checking this proof needs the document of {controller}")
            },
            Self::Identity(error) => write!(f, "verification method resolution failed: {error}"),
            Self::WrongKey(suite) => {
                write!(f, "the authorized method has no key for {}", suite.name())
            },
            Self::InvalidSignatureEncoding => {
                f.write_str("expected a base58btc signature of the suite's length")
            },
            Self::SignatureMismatch => f.write_str("the signature does not verify"),
            Self::InvalidProofConfiguration => {
                f.write_str("proof context does not bind its options to the expected RDF terms")
            },
            Self::JsonLd(error) => write!(f, "JSON-LD transformation failed: {error:?}"),
            Self::Canonical(error) => write!(f, "RDF canonicalization failed: {error}"),
            Self::UnmappedClaim(path) => {
                write!(f, "JSON member {path} has no distinct RDF contribution")
            },
            Self::InexactNumber(number) => {
                write!(f, "{number} would be signed as another number")
            },
        }
    }
}

impl std::error::Error for ProofError {}
