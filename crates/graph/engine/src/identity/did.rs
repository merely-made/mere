// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! `did:key` and `did:web` resolution over public material supplied by a host.

use core::str::FromStr;

use insigne::{KeyParseError, TypedKey};
use serde_json::{Value, json};
use url::{Host, Url};

use super::{IdentityError, ResolvedVerificationMethod, VerificationRelationship};

const DID_KEY_CONTEXT: &str = "https://www.w3.org/ns/did/v1";
const MULTIKEY_CONTEXT: &str = "https://w3id.org/security/multikey/v1";
const DID_V1_1_CONTEXT: &str = "https://www.w3.org/ns/did/v1.1";
const CID_CONTEXT: &str = "https://www.w3.org/ns/cid/v1";
const SUPPORTED_CONTEXTS: [&str; 4] = [
    DID_KEY_CONTEXT,
    MULTIKEY_CONTEXT,
    DID_V1_1_CONTEXT,
    CID_CONTEXT,
];

/// Map a bare `did:web` identifier to the DID document's expected HTTPS URL.
///
/// This is pure URL construction. The host fetches the returned URL under its
/// own network policy, then passes the response to [`validate_did_web_document`]
/// or [`resolve_verification_method`].
///
/// # Errors
/// Returns [`IdentityError::MalformedDid`] for a non-`did:web` identifier and
/// [`IdentityError::InvalidDidWebIdentifier`] when it cannot be safely mapped
/// under the supported did:web syntax.
pub fn did_web_document_url(did: &str) -> Result<Url, IdentityError> {
    let method_specific = did
        .strip_prefix("did:web:")
        .ok_or(IdentityError::MalformedDid)?;
    if method_specific.is_empty()
        || method_specific.contains(['?', '#', '/', '\\'])
        || method_specific.chars().any(char::is_whitespace)
    {
        return Err(IdentityError::InvalidDidWebIdentifier);
    }

    let mut components = method_specific.split(':');
    let raw_host = components
        .next()
        .filter(|host| !host.is_empty())
        .ok_or(IdentityError::InvalidDidWebIdentifier)?;
    validate_idchar(raw_host)?;
    let host = raw_host.replace("%3A", ":").replace("%3a", ":");
    if host.contains('%') || host.contains(['@', '/', '\\', '?', '#']) {
        return Err(IdentityError::InvalidDidWebIdentifier);
    }

    let authority = Url::parse(&format!("https://{host}/"))
        .map_err(|_| IdentityError::InvalidDidWebIdentifier)?;
    if authority.scheme() != "https"
        || !authority.username().is_empty()
        || authority.password().is_some()
        || authority.query().is_some()
        || authority.fragment().is_some()
        || !matches!(authority.host(), Some(Host::Domain(_)))
    {
        return Err(IdentityError::InvalidDidWebIdentifier);
    }
    let Some(domain) = authority.host_str() else {
        return Err(IdentityError::InvalidDidWebIdentifier);
    };
    if !valid_dns_name(domain) {
        return Err(IdentityError::InvalidDidWebIdentifier);
    }

    let mut path = String::new();
    for component in components {
        validate_path_component(component)?;
        path.push('/');
        path.push_str(component);
    }
    if path.is_empty() {
        path.push_str("/.well-known");
    }
    path.push_str("/did.json");

    let authority_text = match authority.port() {
        Some(port) => format!("{domain}:{port}"),
        None => domain.to_owned(),
    };
    let url = Url::parse(&format!("https://{authority_text}{path}"))
        .map_err(|_| IdentityError::InvalidDidWebIdentifier)?;
    if url.scheme() != "https"
        || !matches!(url.host(), Some(Host::Domain(_)))
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(IdentityError::InvalidDidWebIdentifier);
    }
    Ok(url)
}

/// Confirm that the caller-supplied controller document names this DID.
///
/// # Errors
/// Returns [`IdentityError::InvalidDidWebIdentifier`] for an invalid did:web
/// mapping and [`IdentityError::ControllerSubjectMismatch`] for a different
/// or missing document subject.
pub fn validate_did_web_document(did: &str, document: &Value) -> Result<(), IdentityError> {
    did_web_document_url(did)?;
    validate_document_context(document)?;
    let subject = document
        .get("id")
        .and_then(Value::as_str)
        .ok_or(IdentityError::ControllerSubjectMismatch)?;
    if subject != did {
        return Err(IdentityError::ControllerSubjectMismatch);
    }
    // Network and TLS checks remain the host's responsibility.
    Ok(())
}

/// Accept absent context (plain JSON DID representation) or a flat list of
/// fixed contexts whose field mappings this resolver understands. The host
/// must process any other JSON-LD context before constructing this document.
pub(super) fn validate_document_context(document: &Value) -> Result<(), IdentityError> {
    if contains_nested_context(document, true) {
        return Err(IdentityError::UnsupportedDocumentContext);
    }
    let Some(context) = document.get("@context") else {
        return Ok(());
    };
    let contexts: Vec<&str> = match context {
        Value::String(context) => vec![context],
        Value::Array(contexts) => contexts
            .iter()
            .map(|context| {
                context
                    .as_str()
                    .ok_or(IdentityError::UnsupportedDocumentContext)
            })
            .collect::<Result<_, _>>()?,
        _ => return Err(IdentityError::UnsupportedDocumentContext),
    };
    let has_base_context = contexts
        .iter()
        .any(|context| matches!(*context, DID_KEY_CONTEXT | DID_V1_1_CONTEXT | CID_CONTEXT));
    if contexts.is_empty()
        || !has_base_context
        || contexts
            .iter()
            .any(|context| !SUPPORTED_CONTEXTS.contains(context))
    {
        return Err(IdentityError::UnsupportedDocumentContext);
    }
    Ok(())
}

fn contains_nested_context(value: &Value, is_document_root: bool) -> bool {
    match value {
        Value::Object(object) => object.iter().any(|(key, value)| {
            (key == "@context" && !is_document_root) || contains_nested_context(value, false)
        }),
        Value::Array(values) => values
            .iter()
            .any(|value| contains_nested_context(value, false)),
        _ => false,
    }
}

/// Resolve an immutable `did:key` using Insigne's public multibase codec.
///
/// The returned DID Key method identifier is the DID followed by `#` and its
/// multibase value. The key bytes come from the DID itself, never a remote or
/// caller-selected document.
///
/// # Errors
/// Returns [`IdentityError::UnsupportedDidMethod`] outside `did:key`,
/// [`IdentityError::MalformedDid`] for DID URL syntax, and
/// [`IdentityError::InvalidDidKey`] when Insigne cannot decode the key.
pub fn resolve_did_key(did: &str) -> Result<ResolvedVerificationMethod, IdentityError> {
    if !did.starts_with("did:key:") {
        return Err(IdentityError::UnsupportedDidMethod);
    }
    if did.contains(['#', '?', '/', '\\']) || did.chars().any(char::is_whitespace) {
        return Err(IdentityError::MalformedDid);
    }
    let key = TypedKey::from_str(did).map_err(IdentityError::InvalidDidKey)?;
    let canonical_did = key.to_text();
    if canonical_did != did {
        return Err(IdentityError::InvalidDidKey(KeyParseError::Form));
    }
    let multibase = did
        .strip_prefix("did:key:")
        .ok_or(IdentityError::UnsupportedDidMethod)?;
    Ok(ResolvedVerificationMethod {
        id: format!("{did}#{multibase}"),
        controller: did.to_owned(),
        key,
    })
}

/// Build the DID Key verification document implied by an immutable DID.
///
/// # Errors
/// Returns the same refusal as [`resolve_did_key`] when the identifier is not
/// a supported, decodable did:key.
pub fn did_key_document(did: &str) -> Result<Value, IdentityError> {
    let resolved = resolve_did_key(did)?;
    let multibase = did
        .strip_prefix("did:key:")
        .ok_or(IdentityError::UnsupportedDidMethod)?;
    let method = json!({
        "id": resolved.id,
        "type": "Multikey",
        "controller": did,
        "publicKeyMultibase": multibase,
    });
    Ok(json!({
        "@context": [DID_KEY_CONTEXT, MULTIKEY_CONTEXT],
        "id": did,
        "verificationMethod": [method],
        "authentication": [resolved.id],
        "assertionMethod": [resolved.id],
        "capabilityInvocation": [resolved.id],
        "capabilityDelegation": [resolved.id],
    }))
}

/// Resolve one authorized Multikey from the host-supplied controller document.
///
/// `did:key` documents are checked against the document implied by the DID so
/// the caller cannot reassign an immutable key. For `did:web`, the document's
/// `id`, method controller, method identifier, and requested relationship must
/// all match exactly. This function performs no network I/O.
///
/// # Errors
/// Returns a typed [`IdentityError`] for unsupported DID methods, invalid
/// identifiers, subject/controller mismatch, conflicting or missing method
/// definitions, malformed keys, or an unauthorized relationship.
pub fn resolve_verification_method(
    document: &Value,
    expected_controller: &str,
    method_id: &str,
    expected_relationship: VerificationRelationship,
) -> Result<ResolvedVerificationMethod, IdentityError> {
    if expected_controller.starts_with("did:key:") {
        validate_method_url(expected_controller, method_id)?;
        return resolve_did_key_method(
            document,
            expected_controller,
            method_id,
            expected_relationship,
        );
    }
    if expected_controller.starts_with("did:web:") {
        validate_did_web_document(expected_controller, document)?;
        validate_method_url(expected_controller, method_id)?;
    } else {
        return Err(IdentityError::UnsupportedDidMethod);
    }

    let method = find_verification_method(document, method_id)?
        .ok_or(IdentityError::VerificationMethodMissing)?;
    let method_controller = method
        .get("controller")
        .and_then(Value::as_str)
        .ok_or(IdentityError::VerificationMethodControllerMismatch)?;
    if method_controller != expected_controller {
        return Err(IdentityError::VerificationMethodControllerMismatch);
    }
    if method.get("type").and_then(Value::as_str) != Some("Multikey") {
        return Err(IdentityError::UnsupportedVerificationMethod);
    }
    let multibase = method
        .get("publicKeyMultibase")
        .and_then(Value::as_str)
        .ok_or(IdentityError::UnsupportedVerificationMethod)?;
    let key = parse_multikey(multibase).map_err(IdentityError::InvalidPublicKeyMultibase)?;
    if !relationship_contains(document, method_id, expected_relationship) {
        return Err(IdentityError::VerificationRelationshipNotAuthorized);
    }
    Ok(ResolvedVerificationMethod {
        id: method_id.to_owned(),
        controller: expected_controller.to_owned(),
        key,
    })
}

fn resolve_did_key_method(
    document: &Value,
    did: &str,
    method_id: &str,
    relationship: VerificationRelationship,
) -> Result<ResolvedVerificationMethod, IdentityError> {
    validate_document_context(document)?;
    let resolved = resolve_did_key(did)?;
    if method_id != resolved.id {
        return Err(IdentityError::VerificationMethodMissing);
    }
    if document.get("id").and_then(Value::as_str) != Some(did) {
        return Err(IdentityError::DidKeyDocumentMismatch);
    }
    let method = find_verification_method(document, method_id)?
        .ok_or(IdentityError::DidKeyDocumentMismatch)?;
    let multibase = did
        .strip_prefix("did:key:")
        .ok_or(IdentityError::UnsupportedDidMethod)?;
    if method.get("type").and_then(Value::as_str) != Some("Multikey")
        || method.get("controller").and_then(Value::as_str) != Some(did)
        || method.get("publicKeyMultibase").and_then(Value::as_str) != Some(multibase)
    {
        return Err(IdentityError::DidKeyDocumentMismatch);
    }
    if !relationship_contains(document, method_id, relationship) {
        return Err(IdentityError::VerificationRelationshipNotAuthorized);
    }
    if relationship == VerificationRelationship::KeyAgreement {
        return Err(IdentityError::VerificationRelationshipNotAuthorized);
    }
    Ok(resolved)
}

fn find_verification_method<'a>(
    document: &'a Value,
    method_id: &str,
) -> Result<Option<&'a Value>, IdentityError> {
    let mut found: Option<&Value> = None;
    let definitions = document
        .get("verificationMethod")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .chain(
            [
                VerificationRelationship::Authentication,
                VerificationRelationship::AssertionMethod,
                VerificationRelationship::KeyAgreement,
                VerificationRelationship::CapabilityInvocation,
                VerificationRelationship::CapabilityDelegation,
            ]
            .into_iter()
            .filter_map(|purpose| document.get(purpose.property()).and_then(Value::as_array))
            .flatten()
            .filter(|entry| entry.is_object()),
        );
    for definition in definitions {
        if definition.get("id").and_then(Value::as_str) != Some(method_id) {
            continue;
        }
        if found.is_some_and(|previous| previous != definition) {
            return Err(IdentityError::ConflictingVerificationMethodDefinitions);
        }
        found = Some(definition);
    }
    Ok(found)
}

fn validate_method_url(controller: &str, method_id: &str) -> Result<(), IdentityError> {
    let parsed = Url::parse(method_id).map_err(|_| IdentityError::InvalidVerificationMethodId)?;
    let expected_prefix = format!("{controller}#");
    if parsed.scheme() != "did"
        || !method_id.starts_with(&expected_prefix)
        || parsed.fragment().is_none_or(str::is_empty)
        || method_id.chars().any(char::is_whitespace)
    {
        return Err(IdentityError::InvalidVerificationMethodId);
    }
    Ok(())
}

fn relationship_contains(
    document: &Value,
    method_id: &str,
    relationship: VerificationRelationship,
) -> bool {
    document
        .get(relationship.property())
        .and_then(Value::as_array)
        .is_some_and(|entries| {
            entries.iter().any(|entry| match entry {
                Value::String(id) => id == method_id,
                Value::Object(method) => {
                    method.get("id").and_then(Value::as_str) == Some(method_id)
                },
                _ => false,
            })
        })
}

fn parse_multikey(multibase: &str) -> Result<TypedKey, KeyParseError> {
    TypedKey::from_str(&format!("did:key:{multibase}"))
}

fn validate_path_component(component: &str) -> Result<(), IdentityError> {
    if component.is_empty()
        || component.contains(['/', '\\', '?', '#'])
        || component.chars().any(char::is_whitespace)
    {
        return Err(IdentityError::InvalidDidWebIdentifier);
    }
    validate_idchar(component)?;
    let decoded = percent_decode_strict(component)?;
    if decoded == "."
        || decoded == ".."
        || decoded
            .bytes()
            .any(|byte| byte == 0 || byte == b'/' || byte == b'\\' || byte.is_ascii_control())
    {
        return Err(IdentityError::InvalidDidWebIdentifier);
    }
    Ok(())
}

/// DID Core's `idchar`: ASCII alphanumeric, `.`, `-`, `_`, or a valid
/// percent-encoded octet. The did:web method applies stricter DNS rules to
/// its authority after decoding the single allowed encoded port separator.
fn validate_idchar(value: &str) -> Result<(), IdentityError> {
    let bytes = value.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'%' {
            if index + 2 >= bytes.len()
                || hex_digit(bytes[index + 1]).is_none()
                || hex_digit(bytes[index + 2]).is_none()
            {
                return Err(IdentityError::InvalidDidWebIdentifier);
            }
            index += 3;
            continue;
        }
        if !byte.is_ascii_alphanumeric() && !matches!(byte, b'.' | b'-' | b'_') {
            return Err(IdentityError::InvalidDidWebIdentifier);
        }
        index += 1;
    }
    Ok(())
}

fn valid_dns_name(domain: &str) -> bool {
    let domain = domain.strip_suffix('.').unwrap_or(domain);
    if !domain.contains('.') {
        return false;
    }
    domain.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && label.as_bytes()[0].is_ascii_alphanumeric()
            && label.as_bytes()[label.len() - 1].is_ascii_alphanumeric()
            && label
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    })
}

fn percent_decode_strict(value: &str) -> Result<String, IdentityError> {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            if index + 2 >= bytes.len() {
                return Err(IdentityError::InvalidDidWebIdentifier);
            }
            let high = hex_digit(bytes[index + 1]).ok_or(IdentityError::InvalidDidWebIdentifier)?;
            let low = hex_digit(bytes[index + 2]).ok_or(IdentityError::InvalidDidWebIdentifier)?;
            decoded.push((high << 4) | low);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(decoded).map_err(|_| IdentityError::InvalidDidWebIdentifier)
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}
