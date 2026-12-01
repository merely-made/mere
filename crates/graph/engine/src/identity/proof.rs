// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Offline verification for a single eddsa-rdfc-2022 assertion proof.

mod json;
mod transform;

use std::fmt;

use ed25519_dalek::{Signature, VerifyingKey};
use insigne::TypedKey;
use oxrdf::{GraphName, Literal, NamedNode, Quad, Term, vocab::rdf};
use oxsdatatypes::DateTime;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

use crate::{CanonError, ContextCache, IngestError};

use super::{IdentityError, VerificationRelationship, resolve_verification_method};
use transform::Transform;

const SUITE: &str = "eddsa-rdfc-2022";
const TYPE: &str = "DataIntegrityProof";
const PURPOSE: &str = "assertionMethod";
const CREATED: &str = "http://purl.org/dc/terms/created";
const DATETIME: &str = "http://www.w3.org/2001/XMLSchema#dateTime";

/// The work bounds for one proof and the accompanying JSON-LD document.
#[derive(Clone, Copy, Debug)]
pub struct ProofLimits {
    pub max_document_bytes: usize,
    pub max_claims: usize,
    pub max_hndq_calls: usize,
    pub max_permutations: usize,
}

impl Default for ProofLimits {
    fn default() -> Self {
        Self {
            max_document_bytes: 256 * 1024,
            max_claims: 128,
            max_hndq_calls: crate::DEFAULT_MAX_HNDQ_CALLS,
            max_permutations: crate::DEFAULT_MAX_PERMUTATIONS,
        }
    }
}

/// The host's trust decision and optional base for offline JSON-LD expansion.
#[derive(Clone, Copy, Debug)]
pub struct ProofOptions<'a> {
    pub expected_controller: &'a str,
    pub base_iri: Option<&'a str>,
    pub limits: ProofLimits,
}

impl<'a> ProofOptions<'a> {
    /// Verify an assertion made by this controller.
    pub fn assertion(expected_controller: &'a str) -> Self {
        Self {
            expected_controller,
            base_iri: None,
            limits: ProofLimits::default(),
        }
    }
}

/// The successfully verified dataset and the input document with its proof removed.
#[derive(Debug)]
pub struct VerifiedAssertion {
    /// The unsecured JSON-LD representation. Its context controls expansion.
    /// A consumer making decisions about claims should read the authenticated RDF.
    pub unsecured_document: Value,
    pub document_nquads: String,
    pub proof_nquads: String,
    pub document_hash: [u8; 32],
    pub proof_hash: [u8; 32],
    pub signature: [u8; 64],
    pub controller: String,
    pub verification_method: String,
}

/// An assertion has no verified output when any stage fails.
#[derive(Debug)]
pub enum ProofError {
    DocumentLimit,
    ClaimLimit,
    Json(serde_json::Error),
    InvalidDocument,
    MissingContext,
    UnsupportedProof,
    UnsupportedProofOption(String),
    InvalidProofOption(&'static str),
    WrongPurpose,
    InvalidProofConfiguration,
    JsonLd(IngestError),
    Canonical(CanonError),
    Identity(IdentityError),
    InvalidKey,
    InvalidSignatureEncoding,
    SignatureMismatch,
    UnmappedClaim(String),
}

impl fmt::Display for ProofError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DocumentLimit => f.write_str("secured document exceeds its byte limit"),
            Self::ClaimLimit => f.write_str("secured document exceeds its claim check limit"),
            Self::Json(error) => write!(f, "invalid secured JSON: {error}"),
            Self::InvalidDocument => f.write_str("the secured document must be a JSON object"),
            Self::MissingContext => f.write_str("the secured document needs a JSON-LD context"),
            Self::UnsupportedProof => {
                f.write_str("expected one eddsa-rdfc-2022 DataIntegrityProof")
            },
            Self::UnsupportedProofOption(key) => write!(f, "unsupported proof option {key:?}"),
            Self::InvalidProofOption(key) => write!(f, "invalid proof option {key:?}"),
            Self::WrongPurpose => f.write_str("expected an assertionMethod proof"),
            Self::InvalidProofConfiguration => {
                f.write_str("proof context does not bind its options to the expected RDF terms")
            },
            Self::JsonLd(error) => write!(f, "JSON-LD transformation failed: {error:?}"),
            Self::Canonical(error) => write!(f, "RDF canonicalization failed: {error}"),
            Self::Identity(error) => write!(f, "verification method resolution failed: {error}"),
            Self::InvalidKey => f.write_str("the authorized method needs a valid Ed25519 key"),
            Self::InvalidSignatureEncoding => f.write_str("expected a 64-byte base58btc signature"),
            Self::SignatureMismatch => f.write_str("Ed25519 signature does not verify"),
            Self::UnmappedClaim(path) => {
                write!(f, "JSON member {path} has no distinct RDF contribution")
            },
        }
    }
}

impl std::error::Error for ProofError {}

/// Verify a single assertion proof using a controller document and contexts
/// supplied by the host. The host chooses the controller and supplies any
/// application checks on issuer, status, or time. The authenticated object
/// is the RDF dataset, with bounded checks for raw JSON members dropped by
/// JSON-LD expansion.
///
/// # Errors
///
/// Returns a refusal if the proof is unsupported, the method is unauthorized,
/// an input cannot be transformed within its bounds, or the signature fails.
pub fn verify_eddsa_rdfc_2022(
    secured_document: &[u8],
    controller_document: &Value,
    contexts: &ContextCache,
    options: &ProofOptions<'_>,
) -> Result<VerifiedAssertion, ProofError> {
    if secured_document.len() > options.limits.max_document_bytes {
        return Err(ProofError::DocumentLimit);
    }
    let mut unsecured_document = json::parse(secured_document).map_err(ProofError::Json)?;
    let document = unsecured_document
        .as_object_mut()
        .ok_or(ProofError::InvalidDocument)?;
    let proof = document
        .remove("proof")
        .ok_or(ProofError::UnsupportedProof)?;
    let Value::Object(mut proof) = proof else {
        return Err(ProofError::UnsupportedProof);
    };
    let context = document
        .get("@context")
        .filter(|context| !context.is_null())
        .ok_or(ProofError::MissingContext)?;
    let signature = decode_signature(proof.get("proofValue").and_then(Value::as_str))?;
    let _ = proof.remove("proofValue");
    let (method, created) = proof_options(&proof)?;
    let resolved = resolve_verification_method(
        controller_document,
        options.expected_controller,
        method.as_str(),
        VerificationRelationship::AssertionMethod,
    )
    .map_err(ProofError::Identity)?;
    let TypedKey::Ed25519(public_key) = resolved.key else {
        return Err(ProofError::InvalidKey);
    };
    let key = VerifyingKey::from_bytes(&public_key).map_err(|_| ProofError::InvalidKey)?;

    let mut transform = Transform::new(contexts, options.base_iri, options.limits);
    proof.insert("@context".into(), context.clone());
    let proof_quads = transform.rdf(&Value::Object(proof))?;
    check_configuration(&proof_quads, &method, created.as_deref())?;
    let proof_nquads = transform
        .canonicalize(&proof_quads)
        .map_err(ProofError::Canonical)?;
    let document_quads = transform.rdf(&unsecured_document)?;
    let document_nquads = transform
        .canonicalize(&document_quads)
        .map_err(ProofError::Canonical)?;
    let proof_hash: [u8; 32] = Sha256::digest(proof_nquads.as_bytes()).into();
    let document_hash: [u8; 32] = Sha256::digest(document_nquads.as_bytes()).into();
    let mut hash_data = [0; 64];
    hash_data[..32].copy_from_slice(&proof_hash);
    hash_data[32..].copy_from_slice(&document_hash);
    key.verify_strict(&hash_data, &Signature::from_bytes(&signature))
        .map_err(|_| ProofError::SignatureMismatch)?;

    transform.claims(&unsecured_document, &document_nquads)?;
    Ok(VerifiedAssertion {
        unsecured_document,
        document_nquads,
        proof_nquads,
        document_hash,
        proof_hash,
        signature,
        controller: resolved.controller,
        verification_method: resolved.id,
    })
}

fn decode_signature(value: Option<&str>) -> Result<[u8; 64], ProofError> {
    let encoded = value
        .and_then(|value| value.strip_prefix('z'))
        .filter(|payload| payload.len() <= 88)
        .ok_or(ProofError::InvalidSignatureEncoding)?;
    let mut bytes = [0; 64];
    match bs58::decode(encoded).onto(&mut bytes) {
        Ok(64) => Ok(bytes),
        _ => Err(ProofError::InvalidSignatureEncoding),
    }
}

fn proof_options(proof: &Map<String, Value>) -> Result<(NamedNode, Option<String>), ProofError> {
    let field = |key| proof.get(key).and_then(Value::as_str);
    if field("type") != Some(TYPE) || field("cryptosuite") != Some(SUITE) {
        return Err(ProofError::UnsupportedProof);
    }
    if field("proofPurpose") != Some(PURPOSE) {
        return Err(ProofError::WrongPurpose);
    }
    if let Some(extra) = proof.keys().find(|key| {
        !matches!(
            key.as_str(),
            "type" | "cryptosuite" | "created" | "verificationMethod" | "proofPurpose"
        )
    }) {
        return Err(ProofError::UnsupportedProofOption(extra.clone()));
    }
    let method = field("verificationMethod")
        .and_then(|text| NamedNode::new(text).ok())
        .ok_or(ProofError::InvalidProofOption("verificationMethod"))?;
    let created = if proof.contains_key("created") {
        let value = field("created")
            .filter(|value| value.parse::<DateTime>().is_ok())
            .ok_or(ProofError::InvalidProofOption("created"))?;
        Some(value.to_owned())
    } else {
        None
    };
    Ok((method, created))
}

fn check_configuration(
    quads: &[Quad],
    method: &NamedNode,
    created: Option<&str>,
) -> Result<(), ProofError> {
    let node = NamedNode::new_unchecked;
    let security = |term| node(format!("https://w3id.org/security#{term}"));
    let mut expected: Vec<(NamedNode, Term)> = vec![
        (rdf::TYPE.into_owned(), security(TYPE).into()),
        (
            security("cryptosuite"),
            Literal::new_typed_literal(SUITE, security("cryptosuiteString")).into(),
        ),
        (security("proofPurpose"), security(PURPOSE).into()),
        (security("verificationMethod"), method.clone().into()),
    ];
    if let Some(created) = created {
        expected.push((
            node(CREATED.into()),
            Literal::new_typed_literal(created, node(DATETIME.into())).into(),
        ));
    }
    let Some(first) = quads.first() else {
        return Err(ProofError::InvalidProofConfiguration);
    };
    if quads.len() != expected.len()
        || !first.subject.is_blank_node()
        || quads
            .iter()
            .any(|quad| quad.subject != first.subject || quad.graph_name != GraphName::DefaultGraph)
        || expected.iter().any(|(predicate, value)| {
            !quads
                .iter()
                .any(|quad| &quad.predicate == predicate && &quad.object == value)
        })
    {
        return Err(ProofError::InvalidProofConfiguration);
    }
    Ok(())
}
