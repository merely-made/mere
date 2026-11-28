// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! The personal-facts IRIs (declared-lens D49, D50). Records keep their
//! content addresses, blake3 over the record's JSON. Subjects and external
//! association targets are bare resources minted under the same root, each
//! part percent-encoded so the IRI reads back to exactly what it names.

use dramatis::resources::ResourceRef;
use dramatis::subject::SubjectRef;
use gaz::{Anchor, PersonaScope};

use crate::DOMAIN;

pub const PREFIX: &str = "mere://personal-facts/";
pub const BIRTH_PREFIX: &str = "mere://personal-facts/birth/";
pub const CONTACT_PREFIX: &str = "mere://personal-facts/contact/";
pub const ASSOCIATION_PREFIX: &str = "mere://personal-facts/association/";
const PROFILE_PREFIX: &str = "mere://personal-facts/subject/profile/";
const SUBJECT_CONTACT_PREFIX: &str = "mere://personal-facts/subject/contact/";
const EXTERNAL_PREFIX: &str = "mere://personal-facts/external/";

/// What a resource IRI under [`PREFIX`] names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Named {
    Birth,
    Contact,
    Subject(SubjectRef),
    External(ResourceRef),
}

/// The IRI a subject's bare resource holds.
pub fn subject_iri(subject: &SubjectRef) -> Result<String, String> {
    match subject {
        SubjectRef::Profile { id } => Ok(format!("{PROFILE_PREFIX}{}", encode(&id.0))),
        SubjectRef::Contact { scope, anchor } => Ok(format!(
            "{SUBJECT_CONTACT_PREFIX}{}/{}",
            encode(scope.as_str()),
            encode(&anchor.to_string())
        )),
        _ => Err("unsupported subject reference".into()),
    }
}

/// The IRI an association's target resource holds: a personal record's own
/// address, or a minted one for another domain's resource, which keeps its
/// domain, id and revision.
pub fn target_iri(resource: &ResourceRef) -> String {
    if resource.domain == DOMAIN {
        return resource.id.clone();
    }
    format!(
        "{EXTERNAL_PREFIX}{}/{}/{}",
        encode(&resource.domain),
        encode(&resource.id),
        encode(&resource.revision)
    )
}

/// The resource reference a target IRI names: a personal record by its
/// content address, or the external reference minted into it.
pub fn target_of(iri: &str) -> Result<ResourceRef, String> {
    match name(iri)? {
        Named::External(resource) => Ok(resource),
        Named::Birth | Named::Contact => Ok(ResourceRef {
            domain: DOMAIN.into(),
            id: iri.into(),
            revision: revision_of(iri)?.into(),
        }),
        Named::Subject(_) => Err("an association target is not a subject".into()),
    }
}

/// The revision a record IRI's content address names.
pub fn revision_of(iri: &str) -> Result<&str, String> {
    [BIRTH_PREFIX, CONTACT_PREFIX, ASSOCIATION_PREFIX]
        .iter()
        .find_map(|prefix| iri.strip_prefix(prefix))
        .filter(|hex| {
            hex.len() == 64 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        })
        .ok_or_else(|| "personal record has a noncanonical address".into())
}

/// What `iri`, under [`PREFIX`], names; a malformed IRI is refused.
pub fn name(iri: &str) -> Result<Named, String> {
    if iri.starts_with(BIRTH_PREFIX) {
        revision_of(iri)?;
        return Ok(Named::Birth);
    }
    if iri.starts_with(CONTACT_PREFIX) {
        revision_of(iri)?;
        return Ok(Named::Contact);
    }
    if let Some(id) = iri.strip_prefix(PROFILE_PREFIX) {
        let subject = SubjectRef::Profile {
            id: personae::ProfileId(decode(id)?),
        };
        return canonical(iri, Named::Subject(subject));
    }
    if let Some(rest) = iri.strip_prefix(SUBJECT_CONTACT_PREFIX) {
        let [scope, anchor] = parts(rest)?;
        let anchor: Anchor = decode(anchor)?
            .parse()
            .map_err(|e| format!("subject anchor: {e}"))?;
        let subject = SubjectRef::Contact {
            scope: PersonaScope::new(decode(scope)?),
            anchor,
        };
        return canonical(iri, Named::Subject(subject));
    }
    if let Some(rest) = iri.strip_prefix(EXTERNAL_PREFIX) {
        let [domain, id, revision] = parts(rest)?;
        let resource = ResourceRef {
            domain: decode(domain)?,
            id: decode(id)?,
            revision: decode(revision)?,
        };
        if resource.domain == DOMAIN {
            return Err("a personal record is not an external resource".into());
        }
        return canonical(iri, Named::External(resource));
    }
    Err("personal record has a noncanonical address".into())
}

/// `named` when minting it again gives `iri` exactly, so one thing has one IRI.
fn canonical(iri: &str, named: Named) -> Result<Named, String> {
    let again = match &named {
        Named::Subject(subject) => subject_iri(subject)?,
        Named::External(resource) => target_iri(resource),
        Named::Birth | Named::Contact => iri.to_owned(),
    };
    if again == iri {
        Ok(named)
    } else {
        Err("personal resource has a noncanonical address".into())
    }
}

fn parts<const N: usize>(rest: &str) -> Result<[&str; N], String> {
    let parts: Vec<&str> = rest.split('/').collect();
    parts
        .try_into()
        .map_err(|_| "personal resource has a noncanonical address".into())
}

/// Percent-encode every byte outside RFC 3986's unreserved set.
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn decode(text: &str) -> Result<String, String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = text
                .get(i + 1..i + 3)
                .and_then(|hex| u8::from_str_radix(hex, 16).ok())
                .ok_or("personal resource has a malformed escape")?;
            out.push(hex);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| "personal resource names non-UTF-8 text".into())
}
