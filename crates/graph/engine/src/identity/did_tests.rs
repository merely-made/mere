use serde_json::json;

use super::*;

const DID_WEB: &str = "did:web:example.com";
const MULTIBASE: &str = "z6Mkf5rGMoatrSj1f4CyvuHBeXJELe9RPdzo2PKGNCKVtZxP";

fn use_key(document: &Value, id: &str, now_ms: Option<u64>) -> Result<(), IdentityError> {
    let method = format!("{id}#key-1");
    let purpose = VerificationRelationship::AssertionMethod;
    resolve_verification_method(document, id, &method, purpose, now_ms).map(drop)
}

fn controlled_document(id: &str) -> Value {
    json!({
        "@context": [
            "https://www.w3.org/ns/cid/v1",
            "https://w3id.org/security/data-integrity/v2",
        ],
        "id": id,
        "verificationMethod": [{
            "id": format!("{id}#key-1"),
            "type": "Multikey",
            "controller": id,
            "publicKeyMultibase": MULTIBASE,
        }],
        "assertionMethod": [format!("{id}#key-1")],
    })
}

#[test]
fn any_absolute_address_can_name_a_controller() {
    let persona = "urn:uuid:58172aac-d8ba-11ed-83dd-0b3aef56cc33";
    for id in [persona, "https://vc.example/issuers/5678"] {
        assert_eq!(use_key(&controlled_document(id), id, None), Ok(()), "{id}");
        let other = controlled_document("https://vc.example/issuers/9");
        let refused = use_key(&other, id, None);
        assert_eq!(refused, Err(IdentityError::ControllerSubjectMismatch));
        let method = "https://vc.example/issuers/9#key-1";
        let purpose = VerificationRelationship::AssertionMethod;
        assert_eq!(
            resolve_verification_method(&controlled_document(id), id, method, purpose, None),
            Err(IdentityError::InvalidVerificationMethodId)
        );
    }
    for id in ["issuers/5678", "", "https://vc.example/issuers/5678#me"] {
        let refused = use_key(&controlled_document(id), id, None);
        assert_eq!(refused, Err(IdentityError::InvalidControllerId), "{id}");
    }
    let unknown = "did:example:123";
    let refused = use_key(&controlled_document(unknown), unknown, None);
    assert_eq!(refused, Err(IdentityError::UnsupportedDidMethod));
}

#[test]
fn a_context_counts_only_where_keys_are_read() {
    let id = "https://vc.example/issuers/5678";
    let own = json!({"@context": {"publicKeyMultibase": "https://attacker.example/other"}});
    let mut document = controlled_document(id);
    document["proof"] = own.clone();
    document["service"] = json!([own]);
    assert_eq!(use_key(&document, id, None), Ok(()));
    for member in ["authentication", "assertionMethod", "verificationMethod"] {
        let mut document = controlled_document(id);
        document[member] = json!([own]);
        let refused = use_key(&document, id, None);
        assert_eq!(refused, Err(IdentityError::UnsupportedDocumentContext));
    }
}

#[test]
fn a_method_that_ended_verifies_nothing() {
    const NEW_YEAR: u64 = 1_672_531_200_000;
    for id in ["https://vc.example/issuers/5678", DID_WEB] {
        for (member, end, now_ms, expected) in [
            (
                "revoked",
                json!("2023-01-01T00:00:00Z"),
                Some(NEW_YEAR - 1),
                Ok(()),
            ),
            (
                "revoked",
                json!("2023-01-01T00:00:00Z"),
                Some(NEW_YEAR),
                Err(IdentityError::VerificationMethodEnded),
            ),
            (
                "expires",
                json!("2023-01-01T01:00:00+01:00"),
                Some(u64::MAX),
                Err(IdentityError::VerificationMethodEnded),
            ),
            (
                "expires",
                json!("2023-01-01T00:00:00Z"),
                None,
                Err(IdentityError::TimeNeeded),
            ),
            (
                "expires",
                json!("next year"),
                Some(0),
                Err(IdentityError::InvalidVerificationMethodEnd),
            ),
            (
                "revoked",
                json!(true),
                Some(0),
                Err(IdentityError::InvalidVerificationMethodEnd),
            ),
        ] {
            let mut document = controlled_document(id);
            document["verificationMethod"][0][member] = end;
            assert_eq!(use_key(&document, id, now_ms), expected, "{document}");
        }
    }
}
