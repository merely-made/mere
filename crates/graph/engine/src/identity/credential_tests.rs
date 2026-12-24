use serde_json::json;

use super::*;

const NEW_YEAR: u64 = 1_672_531_200_000;

fn credential() -> Value {
    json!({
        "@context": [CONTEXT, "https://www.w3.org/ns/credentials/examples/v2"],
        "id": "urn:uuid:58172aac-d8ba-11ed-83dd-0b3aef56cc33",
        "type": ["VerifiableCredential", "AlumniCredential"],
        "issuer": "https://vc.example/issuers/5678",
        "validFrom": "2023-01-01T00:00:00Z",
        "credentialSubject": {
            "id": "did:example:abcdefgh",
            "alumniOf": "The School of Examples",
        },
    })
}

/// The document with one member changed, or without it for `null`.
fn with(mut document: Value, member: &str, value: Value) -> Value {
    let object = document.as_object_mut().unwrap();
    match value {
        Value::Null => object.remove(member),
        value => object.insert(member.into(), value),
    };
    document
}

fn refused_at<T>(read: Result<T, CredentialError>) -> String {
    read.err().expect("refused").pointer
}

#[test]
fn a_credential_says_who_issued_what_about_whom() {
    let document = credential();
    let read = Credential::read(&document).unwrap();
    assert_eq!(read.id, document["id"].as_str());
    assert_eq!(read.types, ["VerifiableCredential", "AlumniCredential"]);
    assert_eq!(read.issuer, "https://vc.example/issuers/5678");
    assert_eq!(
        Value::Object(read.subjects[0].clone()),
        document["credentialSubject"]
    );
    assert!(read.status.is_empty());

    let issuer = json!({"id": "did:web:vc.example", "name": "Examples"});
    let document = with(document, "issuer", issuer);
    let status = json!([
        {"type": "BitstringStatusListEntry", "statusPurpose": "revocation"},
        {"id": "urn:uuid:58172aac-d8ba-11ed-83dd-0b3aef56cc34", "type": ["A", "https://b.example/B"]},
    ]);
    let document = with(document, "credentialStatus", status);
    let read = Credential::read(&document).unwrap();
    assert_eq!(read.issuer, "did:web:vc.example");
    assert_eq!(read.status.len(), 2);
}

#[test]
fn what_the_data_model_allows_is_read() {
    let allowed = [
        ("@context", json!(CONTEXT)),
        (
            "@context",
            json!([CONTEXT, {"alumniOf": "https://schema.org/alumniOf"}]),
        ),
        ("id", json!(null)),
        ("type", json!("VerifiableCredential")),
        (
            "type",
            json!(["https://a.example/Kind", "VerifiableCredential"]),
        ),
        ("name", json!("Alumni Credential")),
        (
            "description",
            json!({"@value": "Ein Beispiel", "@language": "de"}),
        ),
        (
            "name",
            json!([
                {"@value": "An example", "@language": "en"},
                {"@value": "مثال", "@language": "ar", "@direction": "rtl"},
            ]),
        ),
        (
            "credentialSubject",
            json!([{"alumniOf": "A"}, {"type": "Person"}]),
        ),
        ("validFrom", json!(null)),
        ("validUntil", json!("2023-01-01T00:00:00Z")),
        ("validUntil", json!("2023-01-01T00:00:00")),
        (
            "credentialSchema",
            json!({"id": "https://a.example/s.json", "type": "JsonSchema"}),
        ),
        ("evidence", json!([{"type": "Paper", "name": "Seen"}])),
        ("termsOfUse", json!({"type": "TrustFrameworkPolicy"})),
        (
            "refreshService",
            json!({"type": "Refresh", "id": "https://a.example/again"}),
        ),
        (
            "relatedResource",
            json!([
                {"id": "https://a.example/1", "digestSRI": "sha384-S57yQDg1MTzF56Oi9DbSQ14u7jBy0RDdx0YbeV7shwhCS88G8SCXeFq82PafhCrW"},
                {"id": "https://a.example/2", "digestMultibase": ["uEiBZlVztZpfWHgPyslVv"]},
            ]),
        ),
    ];
    for (member, value) in allowed {
        let document = with(credential(), member, value);
        let read = Credential::read(&document);
        assert!(read.is_ok(), "{member}: {}", read.err().unwrap());
    }
}

fn refused_where<const N: usize>(cases: [(&str, Value, &str); N]) {
    for (member, value, pointer) in cases {
        let document = with(credential(), member, value.clone());
        let found = refused_at(Credential::read(&document));
        assert_eq!(found, pointer, "{member}: {value}");
    }
}

#[test]
fn what_a_credential_needs_is_missed_by_name() {
    assert_eq!(refused_at(Credential::read(&json!("text"))), "");
    refused_where([
        ("@context", json!(null), "/@context"),
        ("@context", json!([]), "/@context"),
        (
            "@context",
            json!(["https://www.w3.org/2018/credentials/v1"]),
            "/@context/0",
        ),
        (
            "@context",
            json!(["https://a.example", CONTEXT]),
            "/@context/0",
        ),
        ("@context", json!([CONTEXT, 7]), "/@context/1"),
        ("@context", json!([CONTEXT, "relative"]), "/@context/1"),
        ("id", json!("not an address"), "/id"),
        ("id", json!(["urn:a:1", "urn:a:2"]), "/id"),
        ("type", json!(null), "/type"),
        ("type", json!(["AlumniCredential"]), "/type"),
        ("type", json!(["VerifiableCredential", "a b:c"]), "/type/1"),
        ("type", json!(["VerifiableCredential", {}]), "/type/1"),
        ("name", json!(7), "/name"),
        (
            "name",
            json!({"@value": "A", "@language": "not a tag"}),
            "/name",
        ),
        ("name", json!({"@value": "A", "@direction": "up"}), "/name"),
        (
            "description",
            json!({"@value": "A", "extra": 1}),
            "/description",
        ),
        ("description", json!({"@language": "en"}), "/description"),
        ("issuer", json!(null), "/issuer"),
        ("issuer", json!("someone"), "/issuer"),
        ("issuer", json!(["https://a.example"]), "/issuer"),
        ("issuer", json!({"name": "Someone"}), "/issuer/id"),
    ]);
}

#[test]
fn what_a_credential_says_is_refused_where_it_is_malformed() {
    let resource = json!({"id": "https://a.example/1", "digestSRI": "sha384-AAAA"});
    refused_where([
        ("credentialSubject", json!(null), "/credentialSubject"),
        (
            "credentialSubject",
            json!("did:example:abcdefgh"),
            "/credentialSubject",
        ),
        (
            "credentialSubject",
            json!({"id": "did:example:abcdefgh"}),
            "/credentialSubject",
        ),
        (
            "credentialSubject",
            json!([{"a": 1}, {}]),
            "/credentialSubject/1",
        ),
        (
            "credentialSubject",
            json!({"id": "me", "a": 1}),
            "/credentialSubject/id",
        ),
        ("validFrom", json!("2023-02-31T00:00:00Z"), "/validFrom"),
        ("validFrom", json!("2023-01-01"), "/validFrom"),
        ("validUntil", json!(1_672_531_200), "/validUntil"),
        ("validUntil", json!("2022-12-31T23:59:59Z"), "/validUntil"),
        (
            "credentialStatus",
            json!({"id": "urn:a:1"}),
            "/credentialStatus/type",
        ),
        (
            "credentialStatus",
            json!([{"type": "A"}, {"type": "A", "id": "b"}]),
            "/credentialStatus/1/id",
        ),
        (
            "credentialSchema",
            json!({"type": "JsonSchema"}),
            "/credentialSchema/id",
        ),
        (
            "credentialSchema",
            json!({"id": "https://a.example/s.json"}),
            "/credentialSchema/type",
        ),
        ("evidence", json!([]), "/evidence"),
        ("evidence", json!(["seen"]), "/evidence/0"),
        ("termsOfUse", json!({}), "/termsOfUse/type"),
        (
            "refreshService",
            json!({"id": "https://a.example"}),
            "/refreshService/type",
        ),
        ("renderMethod", json!({}), "/renderMethod/type"),
        ("confidenceMethod", json!({}), "/confidenceMethod/type"),
        (
            "relatedResource",
            json!({"id": "https://a.example/1"}),
            "/relatedResource",
        ),
        (
            "relatedResource",
            json!([resource, resource]),
            "/relatedResource/1/id",
        ),
        (
            "relatedResource",
            json!({"digestSRI": "sha384-AAAA"}),
            "/relatedResource/id",
        ),
    ]);
}

#[test]
fn a_credential_is_valid_from_its_first_moment_until_its_last() {
    let document = with(
        credential(),
        "validUntil",
        json!("2023-01-01T01:00:00+01:00"),
    );
    let empty = Credential::read(&document).unwrap();
    assert_eq!(empty.validity(NEW_YEAR), Validity::Past);

    let document = with(credential(), "validUntil", json!("2023-01-01T00:00:01Z"));
    let read = Credential::read(&document).unwrap();
    assert_eq!(read.validity(NEW_YEAR - 1), Validity::NotYet);
    assert_eq!(read.validity(NEW_YEAR), Validity::Valid);
    assert_eq!(read.validity(NEW_YEAR + 999), Validity::Valid);
    assert_eq!(read.validity(NEW_YEAR + 1_000), Validity::Past);

    let open = with(credential(), "validFrom", json!(null));
    let read = Credential::read(&open).unwrap();
    assert_eq!(read.validity(0), Validity::Valid);
    assert_eq!(read.validity(u64::MAX), Validity::Valid);
}

#[test]
fn a_presentation_holds_credentials_that_someone_secured() {
    let holder = "https://vc.example/issuers/5678";
    let presentation = |credential: Value| {
        json!({
            "@context": [CONTEXT],
            "type": "VerifiablePresentation",
            "holder": holder,
            "verifiableCredential": credential,
        })
    };
    let proof = json!({"type": "DataIntegrityProof"});
    let envelope = json!({
        "@context": CONTEXT,
        "id": "data:application/vc+jwt,eyJraWQiOiJFeEhrQk1XOWZtYmt2VjI2Nm1ScHVQMnNVWV9OX0VX",
        "type": "EnvelopedVerifiableCredential",
    });
    let secured = with(credential(), "proof", proof);
    let document = presentation(json!([secured, envelope, credential()]));
    let read = Presentation::read(&document).unwrap();
    assert_eq!(read.holder, Some(holder));
    let [
        Presented::Credential(first),
        Presented::Enveloped(data),
        Presented::Credential(_),
    ] = &read.credentials[..]
    else {
        panic!("{:?}", read.credentials);
    };
    assert_eq!(first.issuer, holder);
    assert_eq!(Some(*data), envelope["id"].as_str());

    // Only the holder answers for a credential without a proof, so only the holder can issue it.
    let someone = with(
        document.clone(),
        "holder",
        json!({"id": "did:example:someone"}),
    );
    let pointer = refused_at(Presentation::read(&someone));
    assert_eq!(pointer, "/verifiableCredential/2/proof");
    let nobody = with(document, "holder", json!(null));
    let pointer = refused_at(Presentation::read(&nobody));
    assert_eq!(pointer, "/verifiableCredential/2/proof");
    let secured = with(nobody, "verifiableCredential", secured);
    assert!(Presentation::read(&secured).is_ok());

    let https = with(envelope.clone(), "id", json!("https://a.example/vc"));
    let bare = with(envelope, "@context", json!(null));
    let expired = with(credential(), "validFrom", json!("never"));
    for (inner, pointer) in [
        (json!("https://a.example/vc"), "/verifiableCredential"),
        (json!([]), "/verifiableCredential"),
        (https, "/verifiableCredential/id"),
        (bare, "/verifiableCredential/@context"),
        (expired, "/verifiableCredential/validFrom"),
    ] {
        let document = presentation(inner);
        assert_eq!(refused_at(Presentation::read(&document)), pointer);
    }
    let holder = with(presentation(credential()), "holder", json!({"name": "Me"}));
    assert_eq!(refused_at(Presentation::read(&holder)), "/holder/id");
}
