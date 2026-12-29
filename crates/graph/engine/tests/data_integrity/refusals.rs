use mere::identity::IdentityError;
use mere::identity::proof::{self, ProofError, ProofOptions, Suite, Verified};
use mere::{CanonError, ContextCache};
use serde_json::{Value, json};

use super::{contexts, verify};

const EDDSA: &str = include_str!("../fixtures/data_integrity/eddsa-rdfc-2022.json");
const EDDSA_JCS: &str = include_str!("../fixtures/data_integrity/eddsa-jcs-2022.json");
const ECDSA: &str = include_str!("../fixtures/data_integrity/ecdsa-rdfc-2019-p256.json");
const ECDSA_JCS: &str = include_str!("../fixtures/data_integrity/ecdsa-jcs-2019-p256.json");
const EMPLOYMENT: &str = include_str!("../fixtures/data_integrity/eddsa-rdfc-2022-employment.json");
const CONTROLLER: &str = "did:key:z6MkrJVnaZkeFzdQyMZu1cgjg7k1pZZ6pvBQ7XJPt4swbTQ2";

fn vector(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn method(vector: &Value) -> &str {
    let method = &vector["securedDocument"]["proof"]["verificationMethod"];
    method.as_str().unwrap()
}

/// The document of the key that signed, as its controller would publish it.
fn controller(vector: &Value) -> Value {
    let method = method(vector);
    let id = method.split_once('#').unwrap().0;
    json!({
        "id": id,
        "verificationMethod": [{
            "id": method,
            "type": "Multikey",
            "controller": id,
            "publicKeyMultibase": vector["publicKeyMultibase"],
        }],
        "assertionMethod": [method],
    })
}

fn check(document: &Value, controller: &Value) -> Result<Verified, ProofError> {
    let expected = controller["id"].as_str().unwrap();
    let options = ProofOptions::assertion(expected);
    verify(document, std::slice::from_ref(controller), &options)
}

#[test]
fn every_suite_refuses_a_change_of_the_document_of_an_option_and_of_the_signature() {
    for text in [EDDSA, EDDSA_JCS, ECDSA, ECDSA_JCS] {
        let vector = vector(text);
        let authorized = controller(&vector);
        let signed = &vector["securedDocument"];
        let valid = check(signed, &authorized).unwrap();

        let mut altered = signed.clone();
        altered["credentialSubject"]["alumniOf"] = json!("Other school");
        assert!(mismatch(check(&altered, &authorized)));

        let mut altered = signed.clone();
        altered["proof"]["created"] = json!("2023-02-24T23:36:39Z");
        assert!(mismatch(check(&altered, &authorized)));
        let mut altered = signed.clone();
        altered["proof"].as_object_mut().unwrap().remove("created");
        assert!(mismatch(check(&altered, &authorized)));
        let mut altered = signed.clone();
        altered["proof"]["nonce"] = json!("added");
        assert!(mismatch(check(&altered, &authorized)));

        let mut signature = valid.proofs[0].signature.clone();
        signature[1] ^= 1;
        let mut altered = signed.clone();
        altered["proof"]["proofValue"] = json!(multibase(&signature));
        assert!(mismatch(check(&altered, &authorized)));
        for wrong in [&signature[1..], &[], &[signature.as_slice(), &[0]].concat()] {
            altered["proof"]["proofValue"] = json!(multibase(wrong));
            assert!(unreadable(check(&altered, &authorized)));
        }
        let hex = json!(format!("f{}", super::hex(&signature)));
        for wrong in [hex, json!("z0OIl"), json!("z".repeat(10_000)), json!(7)] {
            altered["proof"]["proofValue"] = wrong;
            assert!(unreadable(check(&altered, &authorized)));
        }
    }
}

fn mismatch(refused: Result<Verified, ProofError>) -> bool {
    matches!(refused, Err(ProofError::SignatureMismatch))
}

fn unreadable(refused: Result<Verified, ProofError>) -> bool {
    matches!(refused, Err(ProofError::InvalidSignatureEncoding))
}

fn multibase(bytes: &[u8]) -> String {
    let mut buffer = [0; 200];
    let length = bs58::encode(bytes).onto(buffer.as_mut_slice()).unwrap();
    format!("z{}", std::str::from_utf8(&buffer[..length]).unwrap())
}

#[test]
fn a_signature_counts_only_in_the_suite_that_it_was_made_in() {
    let vector = vector(EDDSA);
    let authorized = controller(&vector);
    let mut altered = vector["securedDocument"].clone();
    altered["proof"]["cryptosuite"] = json!("eddsa-jcs-2022");
    assert!(mismatch(check(&altered, &authorized)));

    for name in ["ecdsa-rdfc-2019", "ecdsa-jcs-2019"] {
        altered["proof"]["cryptosuite"] = json!(name);
        let refused = check(&altered, &authorized);
        assert!(matches!(refused, Err(ProofError::WrongKey(suite)) if suite.name() == name));
    }
    let mut altered = self::vector(ECDSA)["securedDocument"].clone();
    altered["proof"]["cryptosuite"] = json!("eddsa-rdfc-2022");
    let refused = check(&altered, &controller(&self::vector(ECDSA)));
    assert!(matches!(
        refused,
        Err(ProofError::WrongKey(Suite::EddsaRdfc2022))
    ));

    for (kind, suite) in [
        ("DataIntegrityProof", "bbs-2023"),
        ("Ed25519Signature2020", "eddsa-rdfc-2022"),
    ] {
        let mut altered = vector["securedDocument"].clone();
        altered["proof"]["type"] = json!(kind);
        altered["proof"]["cryptosuite"] = json!(suite);
        let refused = check(&altered, &authorized);
        assert!(matches!(refused, Err(ProofError::UnsupportedProof(_))));
    }
}

#[test]
fn the_controllers_document_decides_about_the_key() {
    let vector = vector(EDDSA);
    let authorized = controller(&vector);
    let signed = &vector["securedDocument"];

    let mut wrong = authorized.clone();
    wrong["verificationMethod"][0]["controller"] = json!("did:example:substitute");
    assert!(matches!(
        check(signed, &wrong),
        Err(ProofError::Identity(_))
    ));

    let mut wrong = authorized.clone();
    let methods = wrong
        .as_object_mut()
        .unwrap()
        .remove("assertionMethod")
        .unwrap();
    wrong["authentication"] = methods;
    assert!(matches!(
        check(signed, &wrong),
        Err(ProofError::Identity(
            IdentityError::VerificationRelationshipNotAuthorized
        ))
    ));

    let mut wrong = authorized.clone();
    wrong["verificationMethod"][0]["type"] = json!("Ed25519VerificationKey2020");
    assert!(matches!(
        check(signed, &wrong),
        Err(ProofError::Identity(_))
    ));

    // A key that was revoked verifies nothing, whatever the proof says about when it was made.
    for end in ["revoked", "expires"] {
        let mut ended = authorized.clone();
        ended["verificationMethod"][0][end] = json!("2023-06-01T00:00:00Z");
        assert!(matches!(
            check(signed, &ended),
            Err(ProofError::Identity(IdentityError::TimeNeeded))
        ));
        let mut options = ProofOptions::assertion(CONTROLLER);
        options.now_ms = Some(1_685_577_599_999);
        assert!(verify(signed, std::slice::from_ref(&ended), &options).is_ok());
        options.now_ms = Some(1_685_577_600_000);
        assert!(matches!(
            verify(signed, std::slice::from_ref(&ended), &options),
            Err(ProofError::Identity(IdentityError::VerificationMethodEnded))
        ));
    }
}

#[test]
fn the_nearest_proof_says_why_there_is_none() {
    let vector = vector(EDDSA);
    let authorized = controller(&vector);
    let signed = &vector["securedDocument"];

    let mut altered = signed.clone();
    altered["proof"]["proofPurpose"] = json!("authentication");
    let refused = check(&altered, &authorized);
    assert!(matches!(refused, Err(ProofError::WrongPurpose)));

    let other = verify(signed, &[], &ProofOptions::assertion("did:web:vc.example"));
    assert!(matches!(other, Err(ProofError::NoProofBy(who)) if who == "did:web:vc.example"));

    for none in [json!([]), json!(null)] {
        altered["proof"] = none;
        let refused = check(&altered, &authorized);
        assert!(matches!(refused, Err(ProofError::MissingProof)));
    }
    let refused = check(&vector["unsecuredDocument"], &authorized);
    assert!(matches!(refused, Err(ProofError::MissingProof)));
    for wrong in [json!("proof"), json!([7])] {
        altered["proof"] = wrong;
        let refused = check(&altered, &authorized);
        assert!(matches!(
            refused,
            Err(ProofError::InvalidProofOption("proof"))
        ));
    }

    let mut altered = signed.clone();
    altered["proof"]["verificationMethod"] = json!("https://vc.example/issuers/5678#key");
    let options = ProofOptions::assertion("https://vc.example/issuers/5678");
    let refused = verify(&altered, &[], &options);
    assert!(matches!(refused, Err(ProofError::ControllerNeeded(id))
        if id == "https://vc.example/issuers/5678"));
}

#[test]
fn malformed_and_unknown_options_are_refused_by_name() {
    let vector = vector(EDDSA);
    let authorized = controller(&vector);
    let wrong = [
        ("created", json!("2023-02-31T23:36:39Z")),
        ("created", json!(1_677_281_798)),
        ("expires", json!("soon")),
        ("id", json!("not an address")),
        ("domain", json!([7])),
        ("challenge", json!(["a", "b"])),
        ("nonce", json!({})),
        ("previousProof", json!("not an address")),
    ];
    for (key, value) in wrong {
        let mut altered = vector["securedDocument"].clone();
        altered["proof"][key] = value;
        let refused = check(&altered, &authorized);
        assert!(
            matches!(refused, Err(ProofError::InvalidProofOption(name)) if name == key),
            "{key}: {refused:?}"
        );
    }
    let mut altered = vector["securedDocument"].clone();
    altered["proof"]["jws"] = json!("..");
    let refused = check(&altered, &authorized);
    assert!(matches!(refused, Err(ProofError::UnsupportedProofOption(key)) if key == "jws"));
}

#[test]
fn what_the_context_drops_was_not_signed() {
    let vector = vector(EMPLOYMENT);
    let authorized = controller(&vector);
    let signed = &vector["securedDocument"];
    let bytes = serde_json::to_vec(signed).unwrap();
    let options = ProofOptions::assertion(CONTROLLER);
    assert!(matches!(
        proof::verify(&bytes, &[], &ContextCache::new(), &options),
        Err(ProofError::JsonLd(_))
    ));

    let mut altered = signed.clone();
    altered["credentialSubject"]["unauthorizedRawClaim"] = json!(true);
    assert!(matches!(
        check(&altered, &authorized),
        Err(ProofError::UnmappedClaim(pointer))
            if pointer == "/credentialSubject/unauthorizedRawClaim"
    ));

    // A context of the proof's own would be read by nobody.
    let mut altered = signed.clone();
    altered["proof"]["@context"] = signed["@context"].clone();
    assert!(check(&altered, &authorized).is_ok());
    altered["proof"]["@context"] = json!("https://www.w3.org/ns/credentials/v2");
    let refused = check(&altered, &authorized);
    assert!(matches!(refused, Err(ProofError::ContextMismatch)));

    let mut altered = signed.clone();
    altered.as_object_mut().unwrap().remove("@context");
    let refused = check(&altered, &authorized);
    assert!(matches!(refused, Err(ProofError::MissingContext)));
}

#[test]
fn limits_end_the_work() {
    let vector = vector(EMPLOYMENT);
    let signed = &vector["securedDocument"];
    let options = ProofOptions::assertion(CONTROLLER);

    let mut tiny = options;
    tiny.limits.max_claims = 0;
    let refused = verify(signed, &[], &tiny);
    assert!(matches!(refused, Err(ProofError::ClaimLimit)));
    tiny.limits.max_document_bytes = 1;
    let refused = verify(signed, &[], &tiny);
    assert!(matches!(refused, Err(ProofError::DocumentLimit)));

    let mut repeated = signed.clone();
    repeated["credentialSubject"]["https://example.com/duplicates"] = json!([
        {"https://example.com/value": true}, {"https://example.com/value": true},
    ]);
    let mut tiny = options;
    tiny.limits.max_hndq_calls = Some(0);
    assert!(matches!(
        verify(&repeated, &[], &tiny),
        Err(ProofError::Canonical(CanonError::HndqCallLimitExceeded(0)))
    ));
}

#[test]
fn ambiguous_json_fails_before_expansion() {
    let document = br#"{"proof":{"type":"A","type":"B"}}"#;
    let options = ProofOptions::assertion(CONTROLLER);
    assert!(matches!(
        proof::verify(document, &[], &contexts(), &options),
        Err(ProofError::Json(error)) if error.to_string().contains("duplicate JSON member")
    ));
}
