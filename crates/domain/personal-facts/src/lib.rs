// Copyright 2026 Mark AB (markik)
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Content-addressed personal resources admitted by the resident's mere.
//! This crate transforms candidates and validates complete graphs. Djinn owns
//! files, grants, sessions, the journal and archives. References grant no access.
//!
//! Facts are RDF statements under the dramatis pack (declared-lens D25, D46,
//! D48 to D50). A birth or contact record is a resource at its
//! content-addressed IRI holding one typed literal per field, its class as
//! `rdf:type`, and a `subject` edge to its subject's bare resource; an
//! association is one `about` edge from the resource to the subject, its
//! handle the association's own content address. The resource graph exports
//! them as it exports every literal and edge. A record stating a predicate
//! the pack does not declare is refused (D46), and so are records stored as
//! facets, on resources (D26) or on surface nodes (D246). Nothing here places
//! a surface node, and every function takes any [`SessionGraph`] (engine split
//! D216, D261).

mod iri;
mod statements;
mod store;
pub mod vocab;

use dramatis::{
    birth::BirthFacts,
    resources::{ResourceRef, SubjectResourceAssociation, SubjectResourceRelationship},
    subject::SubjectRef,
};
use gaz::{Contact, LocalId, PersonaScope};
use mere::model::{RESOURCE_CLASSIFICATIONS, RESOURCE_PROPERTIES};
use mere::profile::intern::TermId;
use mere::session::SessionGraph;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub use iri::{ASSOCIATION_PREFIX, BIRTH_PREFIX, CONTACT_PREFIX, PREFIX};
use iri::{Named, subject_iri, target_iri, target_of};
use statements::{Field, birth_fields, birth_from, contact_fields, contact_from, fields_of};
use store::{
    Held, HeldResource, HeldStatement, class_variant, put_bare, put_record, put_statement,
    record_of, subject_handle,
};
use vocab::ids;

pub const DOMAIN: &str = "personal-facts";
/// The facet names records were stored under before they were statements.
/// Retired: a graph holding one is refused and none is read (declared-lens D26).
pub const BIRTH_FACET: &str = "dramatis.birth-facts/v1";
pub const ASSOCIATION_FACET: &str = "dramatis.subject-resource-association/v1";
pub const CONTACT_FACET: &str = "dramatis.contact-resource/v1";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BirthResource {
    pub resource: ResourceRef,
    pub facts: BirthFacts,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContactResource {
    pub subject: SubjectRef,
    pub contact: Contact,
}

pub fn digest<T: Serialize>(value: &T) -> Result<String, String> {
    Ok(blake3::hash(&serde_json::to_vec(value).map_err(err)?)
        .to_hex()
        .to_string())
}
pub fn birth_resource(facts: &BirthFacts) -> Result<BirthResource, String> {
    facts.validate().map_err(err)?;
    validate_subject(&facts.subject)?;
    let revision = digest(facts)?;
    Ok(BirthResource {
        resource: ResourceRef {
            domain: DOMAIN.into(),
            id: format!("{BIRTH_PREFIX}{revision}"),
            revision,
        },
        facts: facts.clone(),
    })
}
fn contact_resource(record: &ContactResource) -> Result<ResourceRef, String> {
    let revision = digest(record)?;
    Ok(ResourceRef {
        domain: DOMAIN.into(),
        id: format!("{CONTACT_PREFIX}{revision}"),
        revision,
    })
}

/// Explicitly create a local Gaz contact in this persona's shared data domain.
/// No key/login is minted and no other contact is merged or copied by name.
pub fn create_contact<G: SessionGraph>(
    graph: &mut G,
    asserter: &str,
    scope: &str,
    id: LocalId,
    label: &str,
) -> Result<SubjectRef, String> {
    validate(graph)?;
    require_asserter(asserter)?;
    if scope.trim().is_empty() || label.trim().is_empty() {
        return Err("contact scope and name are required".into());
    }
    let contact = Contact::new_local(label.trim(), id);
    let subject = SubjectRef::Contact {
        scope: PersonaScope::new(scope),
        anchor: contact.anchor().clone(),
    };
    let record = ContactResource {
        subject: subject.clone(),
        contact,
    };
    let resource = contact_resource(&record)?;
    let fields = contact_fields(&record.contact)?;
    put_personal(
        graph,
        asserter,
        &resource.id,
        ids::CONTACT,
        &fields,
        &subject,
    )?;
    put_association(
        graph,
        asserter,
        &SubjectResourceAssociation::about(subject.clone(), resource),
    )?;
    validate(graph)?;
    Ok(subject)
}

/// A correction creates a new revision. Existing records are unchanged.
pub fn save_birth<G: SessionGraph>(
    graph: &mut G,
    asserter: &str,
    facts: &BirthFacts,
) -> Result<BirthResource, String> {
    validate(graph)?;
    require_asserter(asserter)?;
    let value = birth_resource(facts)?;
    require_contact(&Held::of(graph), &facts.subject)?;
    put_personal(
        graph,
        asserter,
        &value.resource.id,
        ids::BIRTH_FACTS,
        &birth_fields(&value.facts),
        &facts.subject,
    )?;
    put_association(
        graph,
        asserter,
        &SubjectResourceAssociation::about(facts.subject.clone(), value.resource.clone()),
    )?;
    validate(graph)?;
    Ok(value)
}
pub fn save_association<G: SessionGraph>(
    graph: &mut G,
    asserter: &str,
    value: &SubjectResourceAssociation,
) -> Result<(), String> {
    validate(graph)?;
    require_asserter(asserter)?;
    value.validate().map_err(err)?;
    validate_subject(&value.subject)?;
    check_binding(&Held::of(graph), value)?;
    put_association(graph, asserter, value)?;
    validate(graph)
}
pub fn births<G: SessionGraph>(graph: &G) -> Result<Vec<BirthResource>, String> {
    validate(graph)?;
    read_births(&Held::of(graph))
}
pub fn contacts<G: SessionGraph>(graph: &G) -> Result<Vec<ContactResource>, String> {
    validate(graph)?;
    read_contacts(&Held::of(graph))
}
pub fn associations<G: SessionGraph>(graph: &G) -> Result<Vec<SubjectResourceAssociation>, String> {
    validate(graph)?;
    read_associations(&Held::of(graph))
}

/// This additional owner-bound check prevents cross-persona contact insertion.
/// Structural validation requires every contact association to resolve to one
/// of these retained scoped contacts, including links to external domains.
pub fn validate_for_persona<G: SessionGraph>(graph: &G, persona: &str) -> Result<(), String> {
    validate(graph)?;
    for record in read_contacts(&Held::of(graph))? {
        if let SubjectRef::Contact { scope, .. } = record.subject {
            if scope.as_str() != persona {
                return Err("contact resource belongs to a different reservoir persona".into());
            }
        }
    }
    Ok(())
}

/// Check first introduction of profile subjects at a resident admission boundary.
/// Both complete graph shapes are checked before consulting the caller's lookup.
/// Only profile IDs absent from `before` and present in `after` need a positive
/// lookup, once per ID across births and associations. Existing references
/// may survive profile removal or lookup unavailability, including new revisions
/// concerning those same historical subjects. This neither mutates graphs nor
/// performs credential operations; lookup authority belongs to the resident.
/// Pure cold replay must use structural validation, not introduce an empty
/// `before` graph here as a substitute for its already admitted history.
pub fn validate_new_profile_subjects<G: SessionGraph>(
    before: &G,
    after: &G,
    lookup: impl Fn(&personae::ProfileId) -> Result<bool, String>,
) -> Result<(), String> {
    validate(before)?;
    validate(after)?;
    let existing = profile_subjects(&Held::of(before))?;
    let proposed = profile_subjects(&Held::of(after))?;
    for id in proposed.difference(&existing) {
        if !lookup(id)? {
            return Err(format!("new profile subject is unavailable: {}", id.0));
        }
    }
    Ok(())
}

fn profile_subjects(held: &Held) -> Result<BTreeSet<personae::ProfileId>, String> {
    let mut subjects = BTreeSet::new();
    for subject in read_births(held)?
        .into_iter()
        .map(|birth| birth.facts.subject)
        .chain(
            read_associations(held)?
                .into_iter()
                .map(|association| association.subject),
        )
    {
        if let SubjectRef::Profile { id } = subject {
            subjects.insert(id);
        }
    }
    Ok(subjects)
}

pub fn validate<G: SessionGraph>(graph: &G) -> Result<(), String> {
    // The node-facet form is refused outright, with no legacy reader (D246).
    for (_, facets) in graph.facets().iter() {
        if facets.iter().any(|(name, _)| is_retired(name.as_str())) {
            return Err("personal records are resource statements, not node facets".into());
        }
    }
    let held = Held::of(graph);
    for resource in &held.resources {
        validate_resource(&held, resource)?;
    }
    for statement in &held.statements {
        validate_statement(&held, statement)?;
    }
    let links = read_associations(&held)?;
    let contacts = read_contacts(&held)?
        .into_iter()
        .map(|c| contact_resource(&c).map(|r| (c.subject, r)))
        .collect::<Result<Vec<_>, _>>()?;
    let required = read_births(&held)?
        .into_iter()
        .map(|b| (b.facts.subject, b.resource))
        .chain(contacts);
    for (subject, resource) in required {
        if !links
            .iter()
            .any(|v| v.subject == subject && v.resource == resource)
        {
            return Err("personal resource requires its matching subject association".into());
        }
    }
    Ok(())
}

fn validate_resource(held: &Held, resource: &HeldResource) -> Result<(), String> {
    // The resource-facet form is refused too, with no reader (D26).
    if resource.facets.iter().any(|name| is_retired(name)) {
        return Err("personal records are statements, not resource facets".into());
    }
    if !resource.iri.starts_with(PREFIX) {
        let dramatis = resource
            .properties
            .iter()
            .any(|p| vocab::in_namespace(&p.predicate))
            || resource
                .classes
                .iter()
                .any(|c| vocab::in_namespace(&c.classification.value));
        if dramatis {
            return Err("personal statements belong on a personal record".into());
        }
        return Ok(());
    }
    match iri::name(&resource.iri)? {
        Named::Birth => {
            let birth = read_birth(held, resource)?;
            require_contact(held, &birth.facts.subject)
        },
        Named::Contact => read_contact(held, resource).map(drop),
        Named::Subject(subject) if resource.facets.is_empty() => validate_subject(&subject),
        Named::External(_) if resource.facets.is_empty() => Ok(()),
        Named::Subject(_) | Named::External(_) => {
            Err("a personal subject or external target holds no facts".into())
        },
    }
}

/// An edge from a personal record, or under a dramatis predicate, is one of
/// the two the pack declares, in its form (D46, D50).
fn validate_statement(held: &Held, statement: &HeldStatement) -> Result<(), String> {
    let from_record = matches!(
        iri::name(&statement.from),
        Ok(Named::Birth | Named::Contact)
    );
    if !from_record && !vocab::in_namespace(&statement.predicate) {
        return Ok(());
    }
    match vocab::predicate(&statement.predicate) {
        Some(ids::SUBJECT)
            if from_record
                && statement.id == subject_handle(&statement.from)
                && matches!(iri::name(&statement.to), Ok(Named::Subject(_))) =>
        {
            Ok(())
        },
        Some(ids::ABOUT) => check_binding(held, &association_of(statement)?),
        Some(_) | None => Err(format!(
            "personal record states an undeclared predicate: {}",
            statement.predicate
        )),
    }
}

fn is_retired(facet: &str) -> bool {
    facet.starts_with("dramatis.")
}

/// The record at `resource`, a birth: exactly its literals, class and subject.
fn read_birth(held: &Held, resource: &HeldResource) -> Result<BirthResource, String> {
    let subject = record_parts(held, resource, ids::BIRTH_FACTS)?;
    let fields = fields_of(&resource.iri, &resource.properties)?;
    let birth = birth_resource(&birth_from(subject, &fields)?)?;
    if birth.resource.id != resource.iri {
        return Err("birth revision differs from its inputs".into());
    }
    Ok(birth)
}

fn read_contact(held: &Held, resource: &HeldResource) -> Result<ContactResource, String> {
    let subject = record_parts(held, resource, ids::CONTACT)?;
    validate_subject(&subject)?;
    let fields = fields_of(&resource.iri, &resource.properties)?;
    let contact = contact_from(&subject, &fields)?;
    let record = ContactResource { subject, contact };
    if record.contact.petname.trim().is_empty() || contact_resource(&record)?.id != resource.iri {
        return Err("contact identity/revision differs from its record".into());
    }
    Ok(record)
}

/// A record's subject, once its facets and class are exactly a record's.
fn record_parts(held: &Held, resource: &HeldResource, class: TermId) -> Result<SubjectRef, String> {
    let mut facets = resource.facets.clone();
    facets.sort();
    if facets != [RESOURCE_CLASSIFICATIONS, RESOURCE_PROPERTIES] {
        return Err("personal record holds other facts".into());
    }
    if resource.classes != [class_variant(&resource.iri, class)] {
        return Err("personal record's class differs from its kind".into());
    }
    let mut subjects = held.outgoing(&resource.iri, ids::SUBJECT);
    match (subjects.next(), subjects.next()) {
        (Some(edge), None) => match iri::name(&edge.to)? {
            Named::Subject(subject) => Ok(subject),
            _ => Err("personal record's subject is not a subject".into()),
        },
        _ => Err("personal record needs exactly one subject".into()),
    }
}

fn read_births(held: &Held) -> Result<Vec<BirthResource>, String> {
    let mut result = held
        .resources
        .iter()
        .filter(|r| r.iri.starts_with(BIRTH_PREFIX))
        .map(|r| read_birth(held, r))
        .collect::<Result<Vec<_>, _>>()?;
    result.sort_by(|a, b| a.resource.id.cmp(&b.resource.id));
    Ok(result)
}
fn read_contacts(held: &Held) -> Result<Vec<ContactResource>, String> {
    held.resources
        .iter()
        .filter(|r| r.iri.starts_with(CONTACT_PREFIX))
        .map(|r| read_contact(held, r))
        .collect()
}
fn read_associations(held: &Held) -> Result<Vec<SubjectResourceAssociation>, String> {
    held.statements
        .iter()
        .filter(|s| vocab::predicate(&s.predicate) == Some(ids::ABOUT))
        .map(association_of)
        .collect()
}

/// The association an `about` edge states, its handle its content address.
fn association_of(statement: &HeldStatement) -> Result<SubjectResourceAssociation, String> {
    let Named::Subject(subject) = iri::name(&statement.to)? else {
        return Err("an association names no subject".into());
    };
    let value = SubjectResourceAssociation::about(subject, target_of(&statement.from)?);
    value.validate().map_err(err)?;
    validate_subject(&value.subject)?;
    if statement.id != format!("{ASSOCIATION_PREFIX}{}", digest(&value)?) {
        return Err("association revision differs from its inputs".into());
    }
    Ok(value)
}

fn require_contact(held: &Held, subject: &SubjectRef) -> Result<(), String> {
    if matches!(subject, SubjectRef::Contact { .. })
        && !read_contacts(held)?.iter().any(|r| &r.subject == subject)
    {
        return Err("personal records require an existing scoped contact resource".into());
    }
    Ok(())
}
fn validate_subject(subject: &SubjectRef) -> Result<(), String> {
    match subject {
        SubjectRef::Profile { id } if id.0.trim().is_empty() => {
            Err("profile reference is empty".into())
        },
        SubjectRef::Contact { scope, .. } if scope.as_str().trim().is_empty() => {
            Err("contact scope is empty".into())
        },
        _ => Ok(()),
    }
}
fn check_binding(held: &Held, value: &SubjectResourceAssociation) -> Result<(), String> {
    // Subject validity is independent of the target's owner. External links
    // skip local target binding, never retained-contact existence/scope checks.
    require_contact(held, &value.subject)?;
    if value.resource.domain != DOMAIN {
        return Ok(());
    }
    let id = value.resource.id.as_str();
    let (subject, revision) = match (iri::name(id), held.resource(id)) {
        (_, None) => return Err("associated personal resource is absent".into()),
        (Ok(Named::Birth), Some(resource)) => {
            let birth = read_birth(held, resource)?;
            (birth.facts.subject, birth.resource.revision)
        },
        (Ok(Named::Contact), Some(resource)) => {
            let contact = read_contact(held, resource)?;
            let revision = contact_resource(&contact)?.revision;
            (contact.subject, revision)
        },
        _ => return Err("unsupported personal association target".into()),
    };
    if subject != value.subject || revision != value.resource.revision {
        return Err("association subject/revision differs from its target".into());
    }
    Ok(())
}

/// Write a birth or contact record, its subject's bare resource and its
/// subject edge.
fn put_personal<G: SessionGraph>(
    graph: &mut G,
    asserter: &str,
    address: &str,
    class: TermId,
    fields: &[Field],
    subject: &SubjectRef,
) -> Result<(), String> {
    let subject = subject_iri(subject)?;
    put_record(graph, record_of(address, class, fields)?)?;
    put_bare(graph, &subject)?;
    put_statement(
        graph,
        asserter,
        address,
        &subject,
        &subject_handle(address),
        ids::SUBJECT,
    )
}

/// Write an association as its `about` edge, the relationship its predicate
/// (declared-lens D50 (1)).
fn put_association<G: SessionGraph>(
    graph: &mut G,
    asserter: &str,
    value: &SubjectResourceAssociation,
) -> Result<(), String> {
    let predicate = match value.relationship {
        SubjectResourceRelationship::About => ids::ABOUT,
        _ => return Err("unsupported subject/resource relationship".into()),
    };
    let target = target_iri(&value.resource);
    let subject = subject_iri(&value.subject)?;
    if value.resource.domain != DOMAIN {
        put_bare(graph, &target)?;
    }
    put_bare(graph, &subject)?;
    let handle = format!("{ASSOCIATION_PREFIX}{}", digest(value)?);
    put_statement(graph, asserter, &target, &subject, &handle, predicate)
}
/// A personal statement names who states it (long-runs D85).
fn require_asserter(asserter: &str) -> Result<(), String> {
    if asserter.trim().is_empty() {
        return Err("a personal statement needs its asserter".into());
    }
    Ok(())
}
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[cfg(test)]
mod tests;
