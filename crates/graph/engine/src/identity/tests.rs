use insigne::{KeyAlgorithm, KeyParseError, TypedKey};
use oxrdf::{GraphName, NamedNode};
use serde_json::{Value, json};

use super::{
    IdentityError, VerificationRelationship, did_key_document, did_web_document_url,
    resolve_did_key, resolve_verification_method, validate_did_web_document,
    verify_reciprocal_also_known_as,
};

const DID_KEY: &str = "did:key:z6Mkf5rGMoatrSj1f4CyvuHBeXJELe9RPdzo2PKGNCKVtZxP";
const MULTIBASE: &str = "z6Mkf5rGMoatrSj1f4CyvuHBeXJELe9RPdzo2PKGNCKVtZxP";
const DID_WEB: &str = "did:web:example.com";
const WEBID: &str = "https://alice.example/profile#me";
const METHOD_ID: &str = "did:web:example.com#key-1";

fn did_web_document() -> Value {
    json!({
        "@context": [
            "https://www.w3.org/ns/did/v1",
            "https://w3id.org/security/multikey/v1"
        ],
        "id": DID_WEB,
        "verificationMethod": [{
            "id": METHOD_ID,
            "type": "Multikey",
            "controller": DID_WEB,
            "publicKeyMultibase": MULTIBASE,
        }],
        "assertionMethod": [METHOD_ID],
    })
}

#[test]
fn did_key_resolves_from_its_insigne_encoded_identifier() {
    let resolved = resolve_did_key(DID_KEY).unwrap();
    assert_eq!(resolved.controller, DID_KEY);
    assert_eq!(resolved.id, format!("{DID_KEY}#{MULTIBASE}"));
    assert_eq!(resolved.key.algorithm(), KeyAlgorithm::Ed25519);

    let document = did_key_document(DID_KEY).unwrap();
    let through_relationship = resolve_verification_method(
        &document,
        DID_KEY,
        &resolved.id,
        VerificationRelationship::AssertionMethod,
        None,
    )
    .unwrap();
    assert_eq!(through_relationship, resolved);
}

#[test]
fn did_key_resolves_compressed_secp256k1_and_p256_vectors() {
    let cases = [
        (
            "did:key:zQ3shokFTS3brHcDQrn82RUDfCZESWL1ZdCEJwekUDPQiYBme",
            KeyAlgorithm::Secp256k1,
        ),
        (
            "did:key:zDnaerx9CtbPJ1q36T5Ln5wYt3MQYeGRG5ehnPAmxcf5mDZpv",
            KeyAlgorithm::P256,
        ),
    ];
    for (did, algorithm) in cases {
        let resolved = resolve_did_key(did).unwrap();
        assert_eq!(resolved.key.algorithm(), algorithm, "{did}");
        assert_eq!(
            resolved.id,
            format!("{did}#{}", did.trim_start_matches("did:key:"))
        );
    }
}

#[test]
fn did_key_resolution_refuses_reticulum_identity_text() {
    let reticulum = TypedKey::reticulum([0x42; 64]).to_text();
    assert_eq!(reticulum.len(), 128);
    assert_eq!(
        resolve_did_key(&reticulum),
        Err(IdentityError::UnsupportedDidMethod)
    );
    assert_eq!(
        resolve_verification_method(
            &json!({}),
            &reticulum,
            "did:reticulum:identity#key",
            VerificationRelationship::AssertionMethod,
            None,
        ),
        Err(IdentityError::InvalidControllerId)
    );
}

#[test]
fn did_key_document_cannot_reassign_the_immutable_key() {
    let mut document = did_key_document(DID_KEY).unwrap();
    document["verificationMethod"][0]["publicKeyMultibase"] =
        json!("z6MkmM42vxfqZQsv4ehtTjFFxQ4sQKS2w6WR7emozFAn5cxu");
    let resolved = resolve_did_key(DID_KEY).unwrap();
    assert_eq!(
        resolve_verification_method(
            &document,
            DID_KEY,
            &resolved.id,
            VerificationRelationship::AssertionMethod,
            None,
        ),
        Err(IdentityError::DidKeyDocumentMismatch)
    );
}

#[test]
fn did_key_rejects_bad_method_ids_and_unsupported_relationships() {
    assert!(matches!(
        resolve_did_key("did:key:f00"),
        Err(IdentityError::InvalidDidKey(KeyParseError::Multibase))
    ));
    let document = did_key_document(DID_KEY).unwrap();
    let resolved = resolve_did_key(DID_KEY).unwrap();
    assert_eq!(
        resolve_verification_method(
            &document,
            DID_KEY,
            "did:key:else#wrong",
            VerificationRelationship::AssertionMethod,
            None,
        ),
        Err(IdentityError::InvalidVerificationMethodId)
    );
    assert_eq!(
        resolve_verification_method(
            &document,
            DID_KEY,
            &resolved.id,
            VerificationRelationship::KeyAgreement,
            None,
        ),
        Err(IdentityError::VerificationRelationshipNotAuthorized)
    );
}

#[test]
fn did_web_maps_standard_https_document_locations() {
    let cases = [
        (
            "did:web:example.com",
            "https://example.com/.well-known/did.json",
        ),
        (
            "did:web:example.com:user:alice",
            "https://example.com/user/alice/did.json",
        ),
        (
            "did:web:example.com%3A3000:user:alice",
            "https://example.com:3000/user/alice/did.json",
        ),
    ];
    for (did, expected) in cases {
        let mapped = did_web_document_url(did).unwrap();
        assert_eq!(mapped.as_str(), expected, "{did}");
        assert_eq!(mapped.scheme(), "https");
    }
}

#[test]
fn did_web_refuses_malformed_or_unsafe_method_paths() {
    assert_eq!(
        did_web_document_url("did:Web:example.com"),
        Err(IdentityError::MalformedDid)
    );
    let cases = [
        "did:web:",
        "did:web:127.0.0.1",
        "did:web:user@example.com",
        "did:web:example.com%3A99999",
        "did:web:example.com:%2e%2e:private",
        "did:web:example.com:user%2Fadmin",
        "did:web:example.com:user%5cadmin",
        "did:web:example.com:user@alice",
        "did:web:example.com:user;admin",
        "did:web:example.com:usér",
        "did:web:example;com",
        "did:web:example.com:%GG",
        "did:web:example.com?query",
        "did:web:example.com#fragment",
    ];
    for did in cases {
        assert_eq!(
            did_web_document_url(did),
            Err(IdentityError::InvalidDidWebIdentifier),
            "{did}"
        );
    }
}

#[test]
fn did_web_accepts_matching_host_supplied_controller_and_method() {
    let document = did_web_document();
    validate_did_web_document(DID_WEB, &document).unwrap();
    let resolved = resolve_verification_method(
        &document,
        DID_WEB,
        METHOD_ID,
        VerificationRelationship::AssertionMethod,
        None,
    )
    .unwrap();
    assert_eq!(resolved.id, METHOD_ID);
    assert_eq!(resolved.controller, DID_WEB);
    assert_eq!(resolved.key.algorithm(), KeyAlgorithm::Ed25519);
}

#[test]
fn did_web_rejects_subject_controller_method_and_purpose_mismatches() {
    let mut document = did_web_document();
    document["id"] = json!("did:web:other.example");
    assert_eq!(
        resolve_verification_method(
            &document,
            DID_WEB,
            METHOD_ID,
            VerificationRelationship::AssertionMethod,
            None,
        ),
        Err(IdentityError::ControllerSubjectMismatch)
    );

    let mut document = did_web_document();
    document["verificationMethod"][0]["controller"] = json!("did:web:other.example");
    assert_eq!(
        resolve_verification_method(
            &document,
            DID_WEB,
            METHOD_ID,
            VerificationRelationship::AssertionMethod,
            None,
        ),
        Err(IdentityError::VerificationMethodControllerMismatch)
    );

    let mut document = did_web_document();
    document["assertionMethod"] = json!([]);
    assert_eq!(
        resolve_verification_method(
            &document,
            DID_WEB,
            METHOD_ID,
            VerificationRelationship::AssertionMethod,
            None,
        ),
        Err(IdentityError::VerificationRelationshipNotAuthorized)
    );
}

#[test]
fn did_web_rejects_wrong_method_type_and_malformed_multibase() {
    let mut document = did_web_document();
    document["verificationMethod"][0]["type"] = json!("JsonWebKey2020");
    assert_eq!(
        resolve_verification_method(
            &document,
            DID_WEB,
            METHOD_ID,
            VerificationRelationship::AssertionMethod,
            None,
        ),
        Err(IdentityError::UnsupportedVerificationMethod)
    );

    let mut document = did_web_document();
    document["verificationMethod"][0]["publicKeyMultibase"] = json!("z0OIl");
    assert!(matches!(
        resolve_verification_method(
            &document,
            DID_WEB,
            METHOD_ID,
            VerificationRelationship::AssertionMethod,
            None,
        ),
        Err(IdentityError::InvalidPublicKeyMultibase(_))
    ));
}

#[test]
fn resolver_rejects_relative_and_conflicting_method_definitions() {
    let document = did_web_document();
    assert_eq!(
        resolve_verification_method(
            &document,
            DID_WEB,
            "#key-1",
            VerificationRelationship::AssertionMethod,
            None,
        ),
        Err(IdentityError::InvalidVerificationMethodId)
    );

    let mut conflicting = did_web_document();
    conflicting["verificationMethod"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "id": METHOD_ID,
            "type": "Multikey",
            "controller": DID_WEB,
            "publicKeyMultibase": "z6MkmM42vxfqZQsv4ehtTjFFxQ4sQKS2w6WR7emozFAn5cxu",
        }));
    assert_eq!(
        resolve_verification_method(
            &conflicting,
            DID_WEB,
            METHOD_ID,
            VerificationRelationship::AssertionMethod,
            None,
        ),
        Err(IdentityError::ConflictingVerificationMethodDefinitions)
    );
}

#[test]
fn resolver_rejects_unknown_or_inline_context_rebinding() {
    let mut rebound = did_web_document();
    rebound["@context"] = json!([
        "https://www.w3.org/ns/did/v1",
        {"assertionMethod": "https://attacker.example/rebound"}
    ]);
    assert_eq!(
        resolve_verification_method(
            &rebound,
            DID_WEB,
            METHOD_ID,
            VerificationRelationship::AssertionMethod,
            None,
        ),
        Err(IdentityError::UnsupportedDocumentContext)
    );

    let mut nested = did_web_document();
    nested.as_object_mut().unwrap().remove("@context");
    nested["verificationMethod"][0]["@context"] =
        json!({"assertionMethod": "https://attacker.example/rebound"});
    assert_eq!(
        resolve_verification_method(
            &nested,
            DID_WEB,
            METHOD_ID,
            VerificationRelationship::AssertionMethod,
            None,
        ),
        Err(IdentityError::UnsupportedDocumentContext)
    );

    let mut no_base = did_web_document();
    no_base["@context"] = json!("https://w3id.org/security/multikey/v1");
    assert_eq!(
        resolve_verification_method(
            &no_base,
            DID_WEB,
            METHOD_ID,
            VerificationRelationship::AssertionMethod,
            None,
        ),
        Err(IdentityError::UnsupportedDocumentContext)
    );
}

#[test]
fn webid_and_did_link_only_with_matching_subjects_and_reciprocal_also_known_as() {
    let did_document = json!({
        "@context": "https://www.w3.org/ns/cid/v1",
        "id": DID_WEB,
        "alsoKnownAs": [WEBID],
    });
    let webid_profile = crate::formats::parse::parse_turtle(
        "@prefix as: <https://www.w3.org/ns/activitystreams#> .\n<https://alice.example/profile#me> as:alsoKnownAs <did:web:example.com> .",
        None,
    )
    .unwrap();
    verify_reciprocal_also_known_as(
        &did_document,
        &webid_profile,
        &GraphName::DefaultGraph,
        DID_WEB,
        WEBID,
    )
    .unwrap();

    let mut wrong_did_subject = did_document.clone();
    wrong_did_subject["id"] = json!("did:web:other.example");
    assert_eq!(
        verify_reciprocal_also_known_as(
            &wrong_did_subject,
            &webid_profile,
            &GraphName::DefaultGraph,
            DID_WEB,
            WEBID,
        ),
        Err(IdentityError::DidSubjectMismatch)
    );

    let unrelated_subject = crate::formats::parse::parse_turtle(
        "@prefix as: <https://www.w3.org/ns/activitystreams#> .\n<https://other.example/profile#me> as:alsoKnownAs <did:web:example.com> .",
        None,
    )
    .unwrap();
    assert_eq!(
        verify_reciprocal_also_known_as(
            &did_document,
            &unrelated_subject,
            &GraphName::DefaultGraph,
            DID_WEB,
            WEBID,
        ),
        Err(IdentityError::WebIdSubjectMismatch)
    );

    let missing_reverse = crate::formats::parse::parse_turtle(
        "@prefix as: <https://www.w3.org/ns/activitystreams#> .\n<https://alice.example/profile#me> as:alsoKnownAs <https://else.example/id> .",
        None,
    )
    .unwrap();
    assert_eq!(
        verify_reciprocal_also_known_as(
            &did_document,
            &missing_reverse,
            &GraphName::DefaultGraph,
            DID_WEB,
            WEBID,
        ),
        Err(IdentityError::ReciprocalAlsoKnownAsMissing)
    );
}

#[test]
fn webid_link_requires_exact_predicate_and_selected_graph() {
    let did_document = json!({"id": DID_WEB, "alsoKnownAs": [WEBID]});
    let same_as = crate::formats::parse::parse_turtle(
        "@prefix owl: <http://www.w3.org/2002/07/owl#> .\n<https://alice.example/profile#me> owl:sameAs <did:web:example.com> .",
        None,
    )
    .unwrap();
    assert_eq!(
        verify_reciprocal_also_known_as(
            &did_document,
            &same_as,
            &GraphName::DefaultGraph,
            DID_WEB,
            WEBID,
        ),
        Err(IdentityError::ReciprocalAlsoKnownAsMissing)
    );

    let trig = crate::formats::parse::parse_trig(
        "@prefix as: <https://www.w3.org/ns/activitystreams#> .\n<https://alice.example/profile#other-graph> { <https://alice.example/profile#me> as:alsoKnownAs <did:web:example.com> . }",
        None,
    )
    .unwrap();
    let wrong_graph =
        GraphName::from(NamedNode::new("https://alice.example/profile#other-graph").unwrap());
    assert_eq!(
        verify_reciprocal_also_known_as(
            &did_document,
            &trig,
            &GraphName::DefaultGraph,
            DID_WEB,
            WEBID,
        ),
        Err(IdentityError::ReciprocalAlsoKnownAsMissing)
    );
    verify_reciprocal_also_known_as(&did_document, &trig, &wrong_graph, DID_WEB, WEBID).unwrap();
}

#[test]
fn did_key_cannot_receive_an_injected_webid_alias() {
    let mut document = did_key_document(DID_KEY).unwrap();
    document["alsoKnownAs"] = json!([WEBID]);
    let profile = crate::formats::parse::parse_turtle(
        "@prefix as: <https://www.w3.org/ns/activitystreams#> .\n<https://alice.example/profile#me> as:alsoKnownAs <did:key:z6Mkf5rGMoatrSj1f4CyvuHBeXJELe9RPdzo2PKGNCKVtZxP> .",
        None,
    )
    .unwrap();
    assert_eq!(
        verify_reciprocal_also_known_as(
            &document,
            &profile,
            &GraphName::DefaultGraph,
            DID_KEY,
            WEBID,
        ),
        Err(IdentityError::DidKeyCannotDeclareAlsoKnownAs)
    );
}

#[test]
fn resolver_never_fetches_or_rewrites_the_host_document() {
    let document = did_web_document();
    let copy = document.clone();
    let _ = resolve_verification_method(
        &document,
        DID_WEB,
        METHOD_ID,
        VerificationRelationship::AssertionMethod,
        None,
    )
    .unwrap();
    assert_eq!(document, copy);
}
