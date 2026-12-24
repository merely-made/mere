//! Dramatis signs its documents with Insigne. Whoever gets one can check it here.

use std::convert::Infallible;

use ed25519_dalek::{Signer, SigningKey};
use insigne::document::device::DeviceDocument;
use insigne::document::persona::PersonaDocument;
use insigne::document::root::{RootRecord, SignedRoot};
use insigne::document::{self, Expectations, Role, SignedDocument, did_key};
use mere::identity::IdentityError;
use mere::identity::proof::{ProofError, ProofOptions, Suite};
use serde_json::{Map, Value, json};

use super::verify;

const CREATED: &str = "2026-12-24T00:00:00Z";
const PHONE: &str = "aaaaaaaaaaaaaaaa";
const LAPTOP: &str = "bbbbbbbbbbbbbbb2";
const ASSERTION: &str = "assertionMethod";
const PUBLISHED: &str = include_str!("../fixtures/data_integrity/eddsa-jcs-2022.json");

fn key(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

fn public(seed: u8) -> [u8; 32] {
    key(seed).verifying_key().to_bytes()
}

fn by(seed: u8) -> impl FnOnce(&[u8; 64]) -> Result<[u8; 64], Infallible> {
    move |data| Ok(key(seed).sign(data).to_bytes())
}

fn note() -> Map<String, Value> {
    let note = json!({"type": "Note", "content": "Meet at noon."});
    note.as_object().unwrap().clone()
}

/// What a proof by this controller covers, once it holds.
fn covered(
    signed: Map<String, Value>,
    controllers: &[Value],
    controller: &str,
) -> Result<Value, ProofError> {
    let options = ProofOptions::assertion(controller);
    let mut verified = verify(&signed.into(), controllers, &options)?;
    let proof = verified.proofs.remove(0);
    assert_eq!(proof.suite, Suite::EddsaJcs2022);
    Ok(proof.document)
}

fn persona() -> PersonaDocument {
    PersonaDocument::new(public(1))
        .with_device(PHONE, public(2))
        .unwrap()
}

fn phone(persona: &PersonaDocument) -> DeviceDocument {
    DeviceDocument::new(persona, PHONE)
        .and_then(|device| device.with_key(Role::Author, "mesh", public(3)))
        .and_then(|device| device.with_key(Role::Agree, "mesh", [9; 32]))
        .unwrap()
}

#[test]
fn what_insigne_signs_verifies_here() {
    let method = did_key::verification_method(&public(1));
    let mut options = document::ProofOptions::new(method.clone(), ASSERTION);
    options.created = Some(CREATED.into());
    options.domain = Some("a.example".into());
    options.challenge = Some("c".into());
    let signed = document::sign(note(), &options, by(1)).unwrap();

    let controller = did_key::did_key(&public(1));
    let expected = ProofOptions {
        domain: &["a.example"],
        challenge: Some("c"),
        ..ProofOptions::assertion(&controller)
    };
    let verified = verify(&signed.into(), &[], &expected).unwrap();
    let proof = &verified.proofs[0];
    assert_eq!(proof.document, Value::Object(note()));
    assert_eq!(proof.verification_method, method);
    assert_eq!(proof.created.as_deref(), Some(CREATED));
}

#[test]
fn insigne_reads_the_published_example_the_same_way() {
    let vector: Value = serde_json::from_str(PUBLISHED).unwrap();
    let signed = SignedDocument::parse(&vector["securedDocument"].to_string()).unwrap();
    let checked = signed.check(&Expectations::purpose(ASSERTION)).unwrap();
    let document = Value::Object(checked.into_document());
    assert_eq!(document, vector["unsecuredDocument"]);
}

#[test]
fn a_devices_key_is_found_through_its_personas_document() {
    let persona = persona();
    let device = phone(&persona);
    let owner = did_key::did_key(&public(1));
    let listing = covered(persona.sign(CREATED, by(1)).unwrap(), &[], &owner).unwrap();

    let signed = device.sign(CREATED, by(2)).unwrap();
    let refused = covered(signed.clone(), &[], &persona.id());
    assert!(matches!(refused, Err(ProofError::ControllerNeeded(id)) if id == persona.id()));
    let keys = covered(signed.clone(), &[listing], &persona.id()).unwrap();
    assert_eq!(keys["id"], device.id());

    // What the device publishes is signed under its own document's author key.
    let author = format!("{}#{PHONE}.author.mesh", device.id());
    let options = document::ProofOptions::new(author.clone(), ASSERTION);
    let post = document::sign_with_key(note(), &options, &public(3), by(3)).unwrap();
    let read = covered(post, std::slice::from_ref(&keys), &device.id()).unwrap();
    assert_eq!(read, Value::Object(note()));

    let agree = format!("{}#{PHONE}.agree.mesh", device.id());
    let options = document::ProofOptions::new(agree, ASSERTION);
    let post = document::sign_with_key(note(), &options, &public(3), by(3)).unwrap();
    let refused = covered(post, &[keys], &device.id());
    assert!(
        matches!(refused, Err(ProofError::Identity(_))),
        "{refused:?}"
    );

    // A later listing without the device ends what the device can sign.
    let later = PersonaDocument::new(public(1))
        .with_device(LAPTOP, public(4))
        .unwrap();
    let listing = covered(later.sign(CREATED, by(1)).unwrap(), &[], &owner).unwrap();
    let refused = covered(signed, &[listing], &persona.id());
    assert!(matches!(
        refused,
        Err(ProofError::Identity(
            IdentityError::VerificationMethodMissing
        ))
    ));
}

#[test]
fn a_persona_under_a_root_is_found_through_the_roots_record() {
    let record = RootRecord::new(public(1), public(5)).unwrap();
    let signed = record.sign(CREATED, by(1)).unwrap();
    let root = SignedRoot::from_object(signed.clone()).unwrap();
    let persona = PersonaDocument::under(&root)
        .with_device(PHONE, public(2))
        .unwrap();
    let listing = persona.sign(CREATED, by(5)).unwrap();

    let owner = did_key::did_key(&public(1));
    let record_document = covered(signed, &[], &owner).unwrap();
    let refused = covered(listing.clone(), &[], &owner);
    assert!(matches!(refused, Err(ProofError::NoProofBy(_))));
    let listing = covered(listing, &[record_document], &record.id()).unwrap();
    let device = phone(&persona).sign(CREATED, by(2)).unwrap();
    assert!(covered(device, &[listing], &persona.id()).is_ok());
}
