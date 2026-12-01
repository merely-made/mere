// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

#![cfg(feature = "data-integrity")]

use mere::identity::proof::{ProofError, ProofOptions, VerifiedAssertion, verify_eddsa_rdfc_2022};
use mere::{CanonError, ContextCache};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const B1: &str = include_str!("fixtures/data_integrity_eddsa/appendix-b1.json");
const B2: &str = include_str!("fixtures/data_integrity_eddsa/appendix-b2.json");
const CONTROLLER: &str = "did:key:z6MkrJVnaZkeFzdQyMZu1cgjg7k1pZZ6pvBQ7XJPt4swbTQ2";
const CONTEXTS: [(&str, &str, &str); 3] = [
    (
        "https://www.w3.org/ns/credentials/v2",
        include_str!("fixtures/data_integrity_eddsa/credentials-v2.jsonld"),
        "59955ced6697d61e03f2b2556febe5308ab16842846f5b586d7f1f7adec92734",
    ),
    (
        "https://www.w3.org/ns/credentials/examples/v2",
        include_str!("fixtures/data_integrity_eddsa/examples-v2.jsonld"),
        "57393fbc69d6efb9b9b5dc9cb6b9880b0944360abfe2eaf459c9e58cf2279d7c",
    ),
    (
        "https://w3id.org/citizenship/v4rc1",
        include_str!("fixtures/data_integrity_eddsa/citizenship-v4rc1.jsonld"),
        "5038c7383afd7ab2158f1b997913a8f60978a0abcf96e0b0d08e29f146d2db1e",
    ),
];

fn contexts() -> ContextCache {
    CONTEXTS
        .into_iter()
        .fold(ContextCache::new(), |cache, (iri, document, digest)| {
            let document = document.replace("\r\n", "\n");
            assert_eq!(hex(&Sha256::digest(document.as_bytes())), digest);
            cache.with(iri, document.into_bytes())
        })
}

fn controller(vector: &Value) -> Value {
    let method = &vector["securedDocument"]["proof"]["verificationMethod"];
    json!({
        "id": CONTROLLER,
        "verificationMethod": [{
            "id": method,
            "type": "Multikey",
            "controller": CONTROLLER,
            "publicKeyMultibase": vector["publicKeyMultibase"],
        }],
        "assertionMethod": [method],
    })
}

fn verify(document: &Value, controller: &Value) -> Result<VerifiedAssertion, ProofError> {
    verify_eddsa_rdfc_2022(
        &serde_json::to_vec(document).unwrap(),
        controller,
        &contexts(),
        &ProofOptions::assertion(CONTROLLER),
    )
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::new(), |mut result, byte| {
        write!(result, "{byte:02x}").unwrap();
        result
    })
}

#[test]
fn w3c_appendix_b1_and_b2_verify_through_the_public_path() {
    for example in [B1, B2] {
        let vector: Value = serde_json::from_str(example).unwrap();
        let secured = &vector["securedDocument"];
        let verified = verify(secured, &controller(&vector))
            .unwrap_or_else(|error| panic!("{}: {error}", vector["source"]));
        assert_eq!(verified.controller, CONTROLLER);
        assert_eq!(
            verified.verification_method,
            secured["proof"]["verificationMethod"]
        );
        assert_eq!(verified.unsecured_document, vector["unsecuredDocument"]);
        assert_eq!(verified.document_nquads, vector["canonicalDocument"]);
        assert_eq!(verified.proof_nquads, vector["canonicalProof"]);
        assert_eq!(hex(&verified.document_hash), vector["documentHash"]);
        assert_eq!(hex(&verified.proof_hash), vector["proofHash"]);
        assert_eq!(hex(&verified.signature), vector["signature"]);
    }
}

#[test]
fn altered_claim_signature_controller_and_purpose_fail() {
    let vector: Value = serde_json::from_str(B1).unwrap();
    let authorized = controller(&vector);
    let signed = &vector["securedDocument"];
    let mut altered = signed.clone();
    altered["credentialSubject"]["alumniOf"] = json!("Other school");
    assert!(matches!(
        verify(&altered, &authorized),
        Err(ProofError::SignatureMismatch)
    ));

    let mut altered = signed.clone();
    let valid = verify(signed, &authorized).unwrap();
    let mut signature = valid.signature;
    signature[0] ^= 1;
    let mut buffer = [0; 88];
    let encoded = bs58::encode(signature).onto(buffer.as_mut_slice()).unwrap();
    let encoded = std::str::from_utf8(&buffer[..encoded]).unwrap();
    altered["proof"]["proofValue"] = json!(format!("z{encoded}"));
    assert!(matches!(
        verify(&altered, &authorized),
        Err(ProofError::SignatureMismatch)
    ));

    let mut wrong_controller = authorized.clone();
    wrong_controller["verificationMethod"][0]["controller"] = json!("did:example:substitute");
    assert!(matches!(
        verify(signed, &wrong_controller),
        Err(ProofError::Identity(_))
    ));

    let mut wrong_relationship = authorized.clone();
    wrong_relationship["authentication"] = wrong_relationship
        .as_object_mut()
        .unwrap()
        .remove("assertionMethod")
        .unwrap();
    assert!(matches!(
        verify(signed, &wrong_relationship),
        Err(ProofError::Identity(_))
    ));

    let mut wrong_method_type = authorized.clone();
    wrong_method_type["verificationMethod"][0]["type"] = json!("Ed25519VerificationKey2020");
    assert!(matches!(
        verify(signed, &wrong_method_type),
        Err(ProofError::Identity(_))
    ));

    let mut altered = signed.clone();
    altered["proof"]["cryptosuite"] = json!("eddsa-jcs-2022");
    assert!(matches!(
        verify(&altered, &authorized),
        Err(ProofError::UnsupportedProof)
    ));

    let mut altered = signed.clone();
    altered["proof"]["created"] = json!("2023-02-24T23:36:39Z");
    assert!(matches!(
        verify(&altered, &authorized),
        Err(ProofError::SignatureMismatch)
    ));
    altered["proof"]["created"] = json!("2023-02-31T23:36:39Z");
    assert!(matches!(
        verify(&altered, &authorized),
        Err(ProofError::InvalidProofOption("created"))
    ));

    let mut altered = signed.clone();
    altered["proof"]["proofPurpose"] = json!("authentication");
    assert!(matches!(
        verify(&altered, &authorized),
        Err(ProofError::WrongPurpose)
    ));
    altered["proof"]["type"] = json!("Ed25519Signature2020");
    assert!(matches!(
        verify(&altered, &authorized),
        Err(ProofError::UnsupportedProof)
    ));
}

#[test]
fn unavailable_context_unmapped_claim_and_budget_fail() {
    let vector: Value = serde_json::from_str(B2).unwrap();
    let resolved = controller(&vector);
    let signed = &vector["securedDocument"];
    let bytes = serde_json::to_vec(signed).unwrap();
    let options = ProofOptions::assertion(CONTROLLER);
    assert!(matches!(
        verify_eddsa_rdfc_2022(&bytes, &resolved, &ContextCache::new(), &options),
        Err(ProofError::JsonLd(_))
    ));

    let mut altered = signed.clone();
    altered["credentialSubject"]["unauthorizedRawClaim"] = json!(true);
    assert!(matches!(
        verify(&altered, &resolved),
        Err(ProofError::UnmappedClaim(pointer)) if pointer == "/credentialSubject/unauthorizedRawClaim"
    ));

    let mut tiny = options;
    tiny.limits.max_claims = 0;
    assert!(matches!(
        verify_eddsa_rdfc_2022(&bytes, &resolved, &contexts(), &tiny),
        Err(ProofError::ClaimLimit)
    ));
    tiny.limits.max_document_bytes = 1;
    assert!(matches!(
        verify_eddsa_rdfc_2022(&bytes, &resolved, &contexts(), &tiny),
        Err(ProofError::DocumentLimit)
    ));

    let mut altered = signed.clone();
    altered["credentialSubject"]["https://example.com/duplicates"] = json!([
        {"https://example.com/value": true}, {"https://example.com/value": true},
    ]);
    let repeated_blanks = serde_json::to_vec(&altered).unwrap();
    let mut tiny = options;
    tiny.limits.max_hndq_calls = 0;
    assert!(matches!(
        verify_eddsa_rdfc_2022(&repeated_blanks, &resolved, &contexts(), &tiny),
        Err(ProofError::Canonical(CanonError::HndqCallLimitExceeded(0)))
    ));
}

#[test]
fn ambiguous_json_fails_before_expansion() {
    let vector: Value = serde_json::from_str(B1).unwrap();
    let controller = controller(&vector);
    let document = r#"{"proof":{"type":"A","type":"B"}}"#;
    assert!(matches!(
        verify_eddsa_rdfc_2022(
            document.as_bytes(), &controller, &contexts(), &ProofOptions::assertion(CONTROLLER),
        ),
        Err(ProofError::Json(error)) if error.to_string().contains("duplicate JSON member")
    ));
}
