//! W3C's examples state neither a domain nor an end nor a number, and none of its chains is
//! canonical JSON. These documents do, and they are signed here.

use ed25519_dalek::SigningKey;
use mere::dataset::View;
use mere::identity::VerificationRelationship::Authentication;
use mere::identity::proof::{ProofError, ProofOptions, Verified};
use mere::{CanonOptions, JsonLdOptions, canonicalize_quads, parse_jsonld};
use p256::ecdsa::signature::Signer;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::{contexts, verify};

const NOON: u64 = 1_798_113_600_000;
const CREDENTIALS: &str = "https://www.w3.org/ns/credentials/v2";

type Sign = dyn Fn(&[u8]) -> Vec<u8>;

struct Signature {
    suite: String,
    controller: String,
    sign: Box<Sign>,
}

fn base58(bytes: &[u8]) -> String {
    let mut buffer = [0; 200];
    let length = bs58::encode(bytes).onto(buffer.as_mut_slice()).unwrap();
    format!("z{}", std::str::from_utf8(&buffer[..length]).unwrap())
}

fn did_key(codec: [u8; 2], key: &[u8]) -> String {
    format!("did:key:{}", base58(&[&codec, key].concat()))
}

fn eddsa(form: &str, seed: u8) -> Signature {
    let key = SigningKey::from_bytes(&[seed; 32]);
    Signature {
        suite: format!("eddsa-{form}-2022"),
        controller: did_key([0xed, 0x01], key.verifying_key().as_bytes()),
        sign: Box::new(move |data| {
            let signature: ed25519_dalek::Signature = key.sign(data);
            signature.to_bytes().to_vec()
        }),
    }
}

fn ecdsa(form: &str, seed: u8) -> Signature {
    let key = p256::ecdsa::SigningKey::from_slice(&[seed; 32]).unwrap();
    let public = key.verifying_key().to_sec1_point(true);
    Signature {
        suite: format!("ecdsa-{form}-2019"),
        controller: did_key([0x80, 0x24], public.as_bytes()),
        sign: Box::new(move |data| {
            let signature: p256::ecdsa::Signature = key.sign(data);
            signature.to_bytes().to_vec()
        }),
    }
}

fn hash(suite: &str, value: &Value) -> Vec<u8> {
    let text = if suite.contains("-jcs-") {
        serde_json_canonicalizer::to_string(value).unwrap()
    } else {
        let text = value.to_string();
        let options = JsonLdOptions::default();
        let dataset = parse_jsonld(text.as_bytes(), contexts(), None, options).unwrap();
        let quads: Vec<_> = dataset.quads(View::Live).collect();
        let canonical = canonicalize_quads(&quads, &CanonOptions::default()).unwrap();
        canonical.nquads
    };
    Sha256::digest(text.as_bytes()).to_vec()
}

/// Adds a proof over the document and over the proofs that `options` calls previous.
fn add(document: &mut Value, signature: &Signature, options: Value) {
    let (_, key) = signature.controller.rsplit_once(':').unwrap();
    let mut proof = json!({
        "type": "DataIntegrityProof",
        "cryptosuite": signature.suite,
        "verificationMethod": format!("{}#{key}", signature.controller),
        "proofPurpose": "assertionMethod",
    });
    let options = options.as_object().unwrap().clone();
    proof.as_object_mut().unwrap().extend(options);

    let mut covered = document.clone();
    let held = match covered.as_object_mut().unwrap().remove("proof") {
        Some(Value::Array(held)) => held,
        _ => Vec::new(),
    };
    let named: Vec<Value> = held
        .iter()
        .filter(|earlier| match proof.get("previousProof") {
            Some(Value::Array(ids)) => ids.contains(&earlier["id"]),
            Some(id) => *id == earlier["id"],
            None => false,
        })
        .cloned()
        .collect();
    if !named.is_empty() {
        covered["proof"] = json!(named);
    }
    let mut configuration = proof.clone();
    if signature.suite.contains("-rdfc-") {
        configuration["@context"] = document["@context"].clone();
    }
    let hashes = [&configuration, &covered].map(|value| hash(&signature.suite, value));
    proof["proofValue"] = json!(base58(&(signature.sign)(&hashes.concat())));
    document["proof"] = json!([held, vec![proof]].concat());
}

fn signed(document: &Value, signature: &Signature, options: Value) -> Value {
    let mut document = document.clone();
    add(&mut document, signature, options);
    document
}

fn check(document: &Value, options: &ProofOptions<'_>) -> Result<Verified, ProofError> {
    verify(document, &[], options)
}

#[test]
fn a_domain_and_a_challenge_are_what_the_caller_asked_for() {
    let signature = eddsa("jcs", 1);
    let expect = |domain, challenge| ProofOptions {
        domain,
        challenge,
        ..ProofOptions::new(&signature.controller, Authentication)
    };
    let bound = |options: Value| {
        let mut options = options;
        options["proofPurpose"] = json!("authentication");
        signed(&json!({"holder": "me"}), &signature, options)
    };

    let one = bound(json!({"domain": "a.example", "challenge": "c"}));
    assert!(check(&one, &expect(&["a.example"], Some("c"))).is_ok());
    let wrong_domain = [&[][..], &["b.example"], &["a.example", "b.example"]];
    for domain in wrong_domain {
        let refused = check(&one, &expect(domain, Some("c")));
        assert!(matches!(refused, Err(ProofError::WrongDomain)));
    }
    for challenge in [None, Some("d")] {
        let refused = check(&one, &expect(&["a.example"], challenge));
        assert!(matches!(refused, Err(ProofError::WrongChallenge)));
    }

    // A set of domains has no order.
    let two = bound(json!({"domain": ["b.example", "a.example"]}));
    assert!(check(&two, &expect(&["a.example", "b.example"], None)).is_ok());
    let refused = check(&two, &expect(&["a.example"], None));
    assert!(matches!(refused, Err(ProofError::WrongDomain)));

    let silent = bound(json!({}));
    let refused = check(&silent, &expect(&["a.example"], None));
    assert!(matches!(refused, Err(ProofError::WrongDomain)));
    let refused = check(&silent, &expect(&[], Some("c")));
    assert!(matches!(refused, Err(ProofError::WrongChallenge)));
}

#[test]
fn a_proof_ends_when_it_says() {
    let signature = ecdsa("jcs", 1);
    for end in [
        "2026-12-24T12:00:00Z",
        "2026-12-24T14:00:00+02:00",
        "2026-12-24T12:00:00",
    ] {
        let document = signed(&json!({"a": 1}), &signature, json!({"expires": end}));
        let mut options = ProofOptions::assertion(&signature.controller);
        let refused = check(&document, &options);
        assert!(matches!(refused, Err(ProofError::TimeNeeded)), "{end}");
        options.now_ms = Some(NOON - 1);
        let proof = check(&document, &options).unwrap().proofs.remove(0);
        assert_eq!(proof.expires.as_deref(), Some(end));
        options.now_ms = Some(NOON);
        let refused = check(&document, &options);
        assert!(matches!(refused, Err(ProofError::Expired)), "{end}");
    }
}

#[test]
fn a_chain_can_hold_several_keys_and_suites() {
    let (author, editor, reader) = (eddsa("jcs", 1), ecdsa("jcs", 2), eddsa("jcs", 3));
    let mut document = json!({"title": "Notes", "pages": 12});
    add(
        &mut document,
        &author,
        json!({"id": "urn:proof:1", "domain": "a.example"}),
    );
    add(
        &mut document,
        &editor,
        json!({"id": "urn:proof:2", "previousProof": "urn:proof:1"}),
    );
    add(
        &mut document,
        &reader,
        json!({"previousProof": ["urn:proof:2", "urn:proof:1"]}),
    );

    // The first proof names a domain that its reader has to expect, also as part of a chain.
    let options = ProofOptions::assertion(&reader.controller);
    let refused = check(&document, &options);
    assert!(
        matches!(refused, Err(ProofError::Previous(..))),
        "{refused:?}"
    );

    let mut document = json!({"title": "Notes", "pages": 12});
    add(&mut document, &author, json!({"id": "urn:proof:1"}));
    add(
        &mut document,
        &editor,
        json!({"id": "urn:proof:2", "previousProof": "urn:proof:1"}),
    );
    add(
        &mut document,
        &reader,
        json!({"previousProof": ["urn:proof:2", "urn:proof:1"]}),
    );
    let verified = check(&document, &options).unwrap();
    assert_eq!(verified.proofs[0].place, 2);
    let before: Vec<_> = verified
        .previous
        .iter()
        .map(|proof| &proof.controller)
        .collect();
    assert_eq!(before, [&author.controller, &editor.controller]);

    let mut altered = document.clone();
    altered["proof"][0]["created"] = json!("2026-12-24T00:00:00Z");
    let refused = check(&altered, &options);
    assert!(matches!(refused, Err(ProofError::Previous(id, _)) if id.ends_with('1')));
    let refused = check(&altered, &ProofOptions::assertion(&editor.controller));
    assert!(matches!(refused, Err(ProofError::Previous(..))));
}

#[test]
fn canonical_json_covers_the_contexts_that_the_proof_states() {
    let signature = eddsa("jcs", 1);
    let options = ProofOptions::assertion(&signature.controller);
    let document = json!({"@context": ["https://a.example"], "type": "Note"});
    let stated = json!({"@context": ["https://a.example"]});
    let mut document = signed(&document, &signature, stated);
    let covered = &check(&document, &options).unwrap().proofs[0].document;
    assert_eq!(covered["@context"], json!(["https://a.example"]));

    // Someone can add a context later. It is not part of what was signed.
    document["@context"] = json!(["https://a.example", "https://b.example"]);
    let covered = &check(&document, &options).unwrap().proofs[0].document;
    assert_eq!(covered["@context"], json!(["https://a.example"]));
    for other in [
        json!(["https://b.example", "https://a.example"]),
        json!([]),
        json!(null),
    ] {
        document["@context"] = other;
        let refused = check(&document, &options);
        assert!(matches!(refused, Err(ProofError::ContextMismatch)));
    }
}

#[test]
fn a_number_that_would_be_signed_as_another_is_refused() {
    let signature = eddsa("jcs", 1);
    let options = ProofOptions::assertion(&signature.controller);
    for exact in [
        json!(0),
        json!(-1),
        json!(1.5),
        json!(1_u64 << 60),
        json!(9_007_199_254_740_992_u64),
    ] {
        let document = signed(&json!({"n": [exact]}), &signature, json!({}));
        assert!(check(&document, &options).is_ok(), "{document}");
    }
    for inexact in [
        json!(9_007_199_254_740_993_u64),
        json!(u64::MAX),
        json!(i64::MIN + 1),
    ] {
        let document = signed(&json!({"n": {"m": inexact}}), &signature, json!({}));
        let refused = check(&document, &options);
        let Err(ProofError::InexactNumber(number)) = refused else {
            panic!("{refused:?}");
        };
        assert_eq!(number, inexact.to_string());
    }
}

fn credential() -> Value {
    json!({
        "@context": CREDENTIALS,
        "type": "VerifiableCredential",
        "issuer": "https://vc.example/issuers/5678",
        "credentialSubject": {"id": "did:example:abcdefgh", "name": "Ada"},
    })
}

#[test]
fn every_suite_covers_every_option() {
    for signature in [
        eddsa("rdfc", 1),
        ecdsa("rdfc", 1),
        eddsa("jcs", 1),
        ecdsa("jcs", 1),
    ] {
        let mut document = credential();
        add(&mut document, &signature, json!({"id": "urn:proof:1"}));
        add(
            &mut document,
            &signature,
            json!({
                "id": "urn:proof:2",
                "created": "2026-12-24T00:00:00Z",
                "expires": "2026-12-25T00:00:00+01:00",
                "domain": ["a.example", "b.example"],
                "challenge": "c",
                "nonce": "n",
                "previousProof": "urn:proof:1",
                "proofPurpose": "authentication",
            }),
        );
        let options = ProofOptions {
            domain: &["b.example", "a.example"],
            challenge: Some("c"),
            now_ms: Some(NOON),
            ..ProofOptions::new(&signature.controller, Authentication)
        };
        let verified = check(&document, &options);
        let verified = verified.unwrap_or_else(|error| panic!("{}: {error}", signature.suite));
        assert_eq!(verified.proofs[0].id.as_deref(), Some("urn:proof:2"));
        assert_eq!(verified.previous[0].id.as_deref(), Some("urn:proof:1"));

        for (option, value) in [
            ("id", json!("urn:proof:3")),
            ("created", json!("2026-12-24T00:00:01Z")),
            ("expires", json!("2026-12-26T00:00:00Z")),
            ("nonce", json!("m")),
        ] {
            let mut altered = document.clone();
            altered["proof"][1][option] = value;
            let refused = check(&altered, &options);
            assert!(
                matches!(refused, Err(ProofError::SignatureMismatch)),
                "{} {option}: {refused:?}",
                signature.suite
            );
        }
    }
}

#[test]
fn statements_say_only_what_the_context_makes_of_the_text() {
    let signature = eddsa("rdfc", 1);
    let options = ProofOptions::assertion(&signature.controller);
    assert!(check(&signed(&credential(), &signature, json!({})), &options).is_ok());

    // A relative address means nothing without a base, so nothing said about it was signed.
    let mut relative = credential();
    relative["credentialSubject"]["id"] = json!("/abcdefgh");
    let refused = check(&signed(&relative, &signature, json!({})), &options);
    assert!(
        matches!(refused, Err(ProofError::UnmappedClaim(_))),
        "{refused:?}"
    );

    // Under this context the proof's own terms mean something else.
    let mut other = credential();
    other["@context"] = json!({"@vocab": "https://attacker.example/"});
    let refused = check(&signed(&other, &signature, json!({})), &options);
    assert!(matches!(
        refused,
        Err(ProofError::InvalidProofConfiguration)
    ));
}

#[test]
fn a_later_proof_covers_the_earlier_ones_whole() {
    let signature = eddsa("rdfc", 1);
    let options = ProofOptions::assertion(&signature.controller);
    let mut context = json!({
        "id": "@id",
        "type": "@type",
        "name": "https://schema.org/name",
        "sec": "https://w3id.org/security#",
        "DataIntegrityProof": "sec:DataIntegrityProof",
        "assertionMethod": "sec:assertionMethod",
        "cryptosuite": {"@id": "sec:cryptosuite", "@type": "sec:cryptosuiteString"},
        "previousProof": {"@id": "sec:previousProof", "@type": "@id"},
        "proof": {"@id": "sec:proof", "@type": "@id", "@container": "@graph"},
        "proofPurpose": {"@id": "sec:proofPurpose", "@type": "@vocab"},
        "proofValue": {"@id": "sec:proofValue", "@type": "sec:multibase"},
        "verificationMethod": {"@id": "sec:verificationMethod", "@type": "@id"},
    });
    let chained = |context: &Value| {
        let mut document = json!({"@context": context, "name": "Ada"});
        add(&mut document, &signature, json!({"id": "urn:proof:1"}));
        add(
            &mut document,
            &signature,
            json!({"previousProof": "urn:proof:1"}),
        );
        check(&document, &options)
    };
    assert_eq!(chained(&context).unwrap().proofs.len(), 2);

    // Inside another proof this context drops the signature, so anyone could replace it.
    context["proof"]["@context"] = json!({"proofValue": null});
    let refused = chained(&context);
    assert!(
        matches!(&refused, Err(ProofError::UnmappedClaim(path)) if path == "/proof/0/proofValue"),
        "{refused:?}"
    );
}
