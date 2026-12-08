// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use super::*;
use mere::model::{
    Author, JournalDelta, NodeProperty, PersistedResourceFacet, PersistedResourceRecord,
    ResourceDelta, ResourceNode,
};
use mere_test_surface::{Delta, Surface, Uuid};
use serde_json::json;
use std::sync::{Arc, Mutex};

#[path = "statements_tests.rs"]
mod statements_tests;

/// Who states the test statements.
const ASSERTER: &str = "urn:test:asserter";

/// The shared test graph (engine split D272).
type Graph = Surface;

fn facts(subject: SubjectRef) -> BirthFacts {
    serde_json::from_value(json!({"schema":"dramatis.birth-facts/v1","subject":subject,"date":{"year":2000,"month":1,"day":1},"time":{"Known":{"hour":12,"minute":0,"second":0}},"place":{"label":"Public synthetic birthplace","latitude_microdegrees":0,"longitude_microdegrees":0,"precision":"synthetic point"},"timezone":"UTC","source":{"label":"Public synthetic receipt","reference":null}})).unwrap()
}
fn profile() -> SubjectRef {
    SubjectRef::Profile {
        id: personae_id("receipt"),
    }
}
fn personae_id(value: &str) -> personae::ProfileId {
    personae::ProfileId(value.into())
}
/// Every resource record, for comparing a graph before and after a refusal.
fn records(g: &Graph) -> serde_json::Value {
    let resources = g.resources();
    let all: Vec<_> = resources
        .resource_nodes()
        .filter_map(|r| resources.resource_record(r.id()))
        .collect();
    let edges: Vec<_> = resources
        .resource_edges()
        .map(|(a, b, _)| resources.persisted_edges_between(a.id(), b.id()))
        .collect();
    serde_json::to_value((all, edges)).unwrap()
}
/// Sets one facet of the resource at `iri`, bypassing the checks.
fn set_facet(g: &mut Graph, iri: &str, name: &str, value_json: String) {
    let resource = ResourceNode::for_term(iri);
    let mut record =
        g.resources()
            .resource_record(resource.id())
            .unwrap_or(PersistedResourceRecord {
                canonical_iri: iri.into(),
                facets: Vec::new(),
            });
    record.facets.retain(|f| f.facet != name);
    record.facets.push(PersistedResourceFacet {
        facet: name.into(),
        value_json,
    });
    let write = JournalDelta::Resource(ResourceDelta::ReplaySetResourceRecordById {
        resource_id: resource.id().to_string(),
        record: Some(record),
    });
    SessionGraph::apply(g, write).unwrap();
}
/// Sets the literal `predicate` of the resource at `iri` to `value`, adding
/// it when absent, bypassing the checks.
fn forge_literal(g: &mut Graph, iri: &str, predicate: &str, value: &str) {
    let mut held = g
        .resources()
        .resource_properties(ResourceNode::for_term(iri).id());
    match held.iter_mut().find(|p| p.predicate == predicate) {
        Some(property) => property.value = value.into(),
        None => held.push(NodeProperty {
            statement_id: statements::handle(iri, predicate),
            predicate: predicate.into(),
            value: value.into(),
            datatype: None,
            lang: None,
            graph_scope: Default::default(),
            provenance_iri: None,
            asserted_at_ms: None,
        }),
    }
    set_facet(
        g,
        iri,
        RESOURCE_PROPERTIES,
        serde_json::to_string(&held).unwrap(),
    );
}
fn dramatis(local: &str) -> String {
    format!("{}{local}", vocab::NAMESPACE)
}
/// A surface showing the resource at `url`, as a host shows a record.
fn node_at(g: &mut Graph, url: &str) -> Uuid {
    let surface = ResourceNode::for_term(url).id();
    g.show(surface, url);
    surface
}
/// The graph the recorded `bytes` rebuild, each edit applied as it was made.
fn replay_captured_deltas(bytes: &[u8]) -> Graph {
    let deltas: Vec<Delta> = serde_json::from_slice(bytes).unwrap();
    let mut graph = Graph::default();
    for delta in &deltas {
        let edit = Graph::edit_of(delta, &Author::user()).unwrap();
        SessionGraph::apply(&mut graph, edit).unwrap();
    }
    graph
}
fn recording(g: &mut Graph) -> Arc<Mutex<Vec<Delta>>> {
    let edits = Arc::new(Mutex::new(Vec::new()));
    let held = edits.clone();
    g.set_recorder(Some(Arc::new(move |d| {
        held.lock().unwrap().push(d.clone())
    })));
    edits
}
#[test]
fn corrections_keep_prior_revision_and_its_subject_association() {
    let mut g = Graph::default();
    let original = facts(profile());
    let first = save_birth(&mut g, ASSERTER, &original).unwrap();
    let mut changed = original.clone();
    changed.time = dramatis::birth::BirthTime::Known {
        hour: 13,
        minute: 0,
        second: 0,
    };
    let second = save_birth(&mut g, ASSERTER, &changed).unwrap();
    assert_ne!(first.resource, second.resource);
    assert_eq!(births(&g).unwrap().len(), 2);
    assert!(births(&g).unwrap().contains(&first));
    assert_eq!(associations(&g).unwrap().len(), 2);
    save_birth(&mut g, ASSERTER, &original).unwrap();
    assert_eq!(births(&g).unwrap().len(), 2);
}
#[test]
fn a_keyless_subject_is_shared_and_persona_scoped() {
    let mut g = Graph::default();
    let subject = create_contact(
        &mut g,
        ASSERTER,
        "persona-a",
        LocalId::from_random([1; 16]),
        "Someone else",
    )
    .unwrap();
    save_birth(&mut g, ASSERTER, &facts(subject.clone())).unwrap();
    assert_eq!(contacts(&g).unwrap()[0].subject, subject);
    validate_for_persona(&g, "persona-a").unwrap();
    assert!(validate_for_persona(&g, "persona-b").is_err());
    let mut missing = Graph::default();
    assert!(save_birth(&mut missing, ASSERTER, &facts(subject)).is_err());
    assert_eq!(missing.resources().resource_nodes().count(), 0);
}
#[test]
fn every_statement_names_its_asserter_and_none_is_refused() {
    let mut g = Graph::default();
    assert!(save_birth(&mut g, " ", &facts(profile())).is_err());
    save_birth(&mut g, ASSERTER, &facts(profile())).unwrap();
    let resources = g.resources();
    let asserters: Vec<_> = resources
        .resource_edges()
        .flat_map(|(a, b, _)| resources.persisted_edges_between(a.id(), b.id()))
        .flat_map(|edge| edge.retained_assertions().to_vec())
        .map(|statement| statement.provenance_iri)
        .collect();
    assert!(!asserters.is_empty());
    assert!(asserters.iter().all(|a| a.as_deref() == Some(ASSERTER)));
}
#[test]
fn association_subject_revision_or_dangling_target_is_refused_without_mutation() {
    let mut g = Graph::default();
    let record = save_birth(&mut g, ASSERTER, &facts(profile())).unwrap();
    let before = records(&g);
    for bad in [
        SubjectResourceAssociation::about(
            SubjectRef::Profile {
                id: personae_id("other"),
            },
            record.resource.clone(),
        ),
        SubjectResourceAssociation::about(
            profile(),
            ResourceRef {
                revision: "wrong".into(),
                ..record.resource.clone()
            },
        ),
        SubjectResourceAssociation::about(
            profile(),
            ResourceRef {
                domain: DOMAIN.into(),
                id: "missing".into(),
                revision: "x".into(),
            },
        ),
    ] {
        assert!(save_association(&mut g, ASSERTER, &bad).is_err());
        assert_eq!(records(&g), before);
    }
}
#[test]
fn journal_replay_preserves_exact_inputs_and_links() {
    let mut g = Graph::default();
    let edits = recording(&mut g);
    let subject = create_contact(
        &mut g,
        ASSERTER,
        "persona-a",
        LocalId::from_random([2; 16]),
        "Replay person",
    )
    .unwrap();
    let expected = save_birth(&mut g, ASSERTER, &facts(subject)).unwrap();
    let bytes = serde_json::to_vec(&*edits.lock().unwrap()).unwrap();
    let replayed = replay_captured_deltas(&bytes);
    validate_for_persona(&replayed, "persona-a").unwrap();
    assert_eq!(births(&replayed).unwrap(), vec![expected]);
    assert_eq!(contacts(&replayed).unwrap(), contacts(&g).unwrap());
    assert_eq!(associations(&replayed).unwrap(), associations(&g).unwrap());
}
#[test]
fn tampering_cannot_reuse_an_existing_birth_revision() {
    let mut g = Graph::default();
    let record = save_birth(&mut g, ASSERTER, &facts(profile())).unwrap();
    let date = dramatis("birthDate");
    // Control: the same rewrite with the saved date stays valid.
    forge_literal(&mut g, &record.resource.id, &date, "2000-01-01");
    validate(&g).unwrap();
    forge_literal(&mut g, &record.resource.id, &date, "2000-01-02");
    assert!(validate(&g).is_err());
}
/// The tamper only the address rule catches: an old record restating a later
/// revision's facts, its own association edge dropped, beside the honest
/// later record and its association.
#[test]
fn a_record_restating_another_revision_at_its_own_address_is_refused() {
    let mut g = Graph::default();
    let original = facts(profile());
    let old = save_birth(&mut g, ASSERTER, &original).unwrap();
    let mut changed = original;
    changed.date.day = 2;
    save_birth(&mut g, ASSERTER, &changed).unwrap();
    forge_literal(
        &mut g,
        &old.resource.id,
        &dramatis("birthDate"),
        "2000-01-02",
    );
    let (from, to) = (
        ResourceNode::for_term(&old.resource.id).id(),
        ResourceNode::for_term(&iri::subject_iri(&profile()).unwrap()).id(),
    );
    let mut edges = g.resources().persisted_edges_between(from, to);
    for edge in &mut edges {
        let rows: Vec<_> = edge
            .retained_assertions()
            .iter()
            .filter(|row| row.predicate != dramatis("about"))
            .cloned()
            .collect();
        *edge = mere::model::PersistedEdge::of(from.to_string(), to.to_string(), rows);
    }
    SessionGraph::write_resource_edges(&mut g, &Author::user(), from, to, edges).unwrap();
    let refusal = validate(&g).unwrap_err();
    assert!(refusal.contains("revision differs"), "{refusal}");
}
#[test]
fn external_resource_links_are_explicit_and_can_concern_multiple_subjects() {
    let mut g = Graph::default();
    let target = ResourceRef {
        domain: "address-owner".into(),
        id: "household/address".into(),
        revision: "exact-v1".into(),
    };
    for who in ["first", "second"] {
        save_association(
            &mut g,
            ASSERTER,
            &SubjectResourceAssociation::about(
                SubjectRef::Profile {
                    id: personae_id(who),
                },
                target.clone(),
            ),
        )
        .unwrap();
    }
    assert_eq!(associations(&g).unwrap().len(), 2);
    assert!(
        associations(&g)
            .unwrap()
            .iter()
            .all(|link| link.resource == target),
        "the minted target reads back as the reference it names"
    );
    assert!(births(&g).unwrap().is_empty());
}
#[test]
fn unknown_time_remains_unknown_and_retired_facets_refuse() {
    let mut g = Graph::default();
    let mut original = facts(profile());
    original.time = dramatis::birth::BirthTime::Unknown;
    let record = save_birth(&mut g, ASSERTER, &original).unwrap();
    assert_eq!(
        births(&g).unwrap()[0].facts.time,
        dramatis::birth::BirthTime::Unknown
    );
    set_facet(
        &mut g,
        &record.resource.id,
        "dramatis.birth-facts/v999",
        "{}".into(),
    );
    assert!(validate(&g).is_err());
}

fn external_target() -> ResourceRef {
    ResourceRef {
        domain: "divination".into(),
        id: "cleromancy://natal/synthetic".into(),
        revision: "synthetic-revision".into(),
    }
}

#[test]
fn external_contact_associations_refuse_foreign_or_dangling_subject_without_mutation() {
    let mut graph = Graph::default();
    let id = LocalId::from_random([7; 16]);
    let local = create_contact(&mut graph, ASSERTER, "persona-a", id, "Local subject").unwrap();
    let edits = recording(&mut graph);
    let before = records(&graph);
    for invalid in [
        SubjectRef::Contact {
            scope: PersonaScope::new("persona-b"),
            anchor: gaz::Anchor::Local(id),
        },
        SubjectRef::Contact {
            scope: PersonaScope::new("persona-a"),
            anchor: gaz::Anchor::Local(LocalId::from_random([8; 16])),
        },
    ] {
        let association = SubjectResourceAssociation::about(invalid, external_target());
        assert!(save_association(&mut graph, ASSERTER, &association).is_err());
        assert_eq!(records(&graph), before);
        assert!(
            edits.lock().unwrap().is_empty(),
            "refusal must emit no edits"
        );

        // Direct graph candidates must not bypass the public save check.
        let mut forged = graph.clone();
        forged.set_recorder(None);
        put_association(&mut forged, ASSERTER, &association).unwrap();
        assert!(validate(&forged).is_err());
        assert!(validate_for_persona(&forged, "persona-a").is_err());
    }
    save_association(
        &mut graph,
        ASSERTER,
        &SubjectResourceAssociation::about(local, external_target()),
    )
    .unwrap();
    validate_for_persona(&graph, "persona-a").unwrap();
}

#[test]
fn external_association_to_retained_foreign_contact_still_requires_owner_scope_on_replay() {
    let mut graph = Graph::default();
    let edits = recording(&mut graph);
    let subject = create_contact(
        &mut graph,
        ASSERTER,
        "persona-b",
        LocalId::from_random([9; 16]),
        "Retained subject",
    )
    .unwrap();
    let association = SubjectResourceAssociation::about(subject, external_target());
    save_association(&mut graph, ASSERTER, &association).unwrap();
    validate(&graph).unwrap();
    assert!(validate_for_persona(&graph, "persona-a").is_err());

    let bytes = serde_json::to_vec(&*edits.lock().unwrap()).unwrap();
    let replayed = replay_captured_deltas(&bytes);
    validate_for_persona(&replayed, "persona-b").unwrap();
    assert!(validate_for_persona(&replayed, "persona-a").is_err());
    assert!(associations(&replayed).unwrap().contains(&association));
}

#[test]
fn newly_introduced_birth_profile_requires_positive_lookup_without_mutation() {
    let before = Graph::default();
    let mut after = before.clone();
    save_birth(&mut after, ASSERTER, &facts(profile())).unwrap();
    let before_records = records(&after);
    let edits = recording(&mut after);
    assert!(validate_new_profile_subjects(&before, &after, |_| Ok(false)).is_err());
    assert_eq!(
        validate_new_profile_subjects(&before, &after, |_| Err("lookup denied".into())),
        Err("lookup denied".into())
    );
    assert_eq!(records(&after), before_records);
    assert_eq!(before.resources().resource_nodes().count(), 0);
    assert!(edits.lock().unwrap().is_empty());

    let calls = std::cell::RefCell::new(Vec::new());
    validate_new_profile_subjects(&before, &after, |id| {
        calls.borrow_mut().push(id.clone());
        Ok(id == &personae_id("receipt"))
    })
    .unwrap();
    assert_eq!(
        *calls.borrow(),
        vec![personae_id("receipt")],
        "birth and association share one lookup"
    );
}

#[test]
fn association_only_profile_introduction_also_requires_lookup() {
    let before = Graph::default();
    let mut after = before.clone();
    save_association(
        &mut after,
        ASSERTER,
        &SubjectResourceAssociation::about(profile(), external_target()),
    )
    .unwrap();
    assert!(births(&after).unwrap().is_empty());
    assert!(validate_new_profile_subjects(&before, &after, |_| Ok(false)).is_err());
    validate_new_profile_subjects(&before, &after, |id| Ok(id == &personae_id("receipt"))).unwrap();
}

#[test]
fn historical_profiles_survive_unavailable_lookup_and_unrelated_edits() {
    let mut before = Graph::default();
    let original = facts(profile());
    save_birth(&mut before, ASSERTER, &original).unwrap();
    let mut after = before.clone();
    create_contact(
        &mut after,
        ASSERTER,
        "persona-a",
        LocalId::from_random([10; 16]),
        "Unrelated contact",
    )
    .unwrap();
    let mut corrected = original;
    corrected.date.day = 2;
    save_birth(&mut after, ASSERTER, &corrected).unwrap();
    save_association(
        &mut after,
        ASSERTER,
        &SubjectResourceAssociation::about(profile(), external_target()),
    )
    .unwrap();
    validate_new_profile_subjects(&before, &after, |_| {
        panic!("historical references need no live lookup")
    })
    .unwrap();
    validate_new_profile_subjects(&after, &after, |_| Err("lookup unavailable".into())).unwrap();

    let mut new_facts = corrected;
    new_facts.subject = SubjectRef::Profile {
        id: personae_id("new-profile"),
    };
    save_birth(&mut after, ASSERTER, &new_facts).unwrap();
    let calls = std::cell::RefCell::new(Vec::new());
    validate_new_profile_subjects(&before, &after, |id| {
        calls.borrow_mut().push(id.clone());
        Ok(id == &personae_id("new-profile"))
    })
    .unwrap();
    assert_eq!(*calls.borrow(), vec![personae_id("new-profile")]);
}

#[test]
fn invalid_before_or_after_shape_refuses_before_any_profile_lookup() {
    let mut valid = Graph::default();
    let birth = save_birth(&mut valid, ASSERTER, &facts(profile())).unwrap();
    let mut invalid = valid.clone();
    forge_literal(
        &mut invalid,
        &birth.resource.id,
        &dramatis("birthDate"),
        "2000-01-02",
    );
    for (before, after) in [(&invalid, &valid), (&valid, &invalid)] {
        assert!(
            validate_new_profile_subjects(before, after, |_| panic!(
                "validate graphs before lookup"
            ))
            .is_err()
        );
    }
}

#[test]
fn records_are_statements_and_place_no_node() {
    let mut g = Graph::default();
    let edits = recording(&mut g);
    let record = save_birth(&mut g, ASSERTER, &facts(profile())).unwrap();
    assert_eq!(g.surface_count(), 0, "placing a node is the host's job");
    let resource = ResourceNode::for_term(&record.resource.id);
    let stored = g.resources().resource_record(resource.id()).unwrap();
    assert_eq!(stored.canonical_iri, record.resource.id);
    let mut names: Vec<_> = stored.facets.iter().map(|f| f.facet.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, [RESOURCE_CLASSIFICATIONS, RESOURCE_PROPERTIES]);
    let literals = g.resources().resource_properties(resource.id());
    let date = literals
        .iter()
        .find(|p| p.predicate == dramatis("birthDate"))
        .expect("the date is a literal");
    assert_eq!(date.value, "2000-01-01");
    assert_eq!(
        date.datatype.as_deref(),
        Some("http://www.w3.org/2001/XMLSchema#date")
    );
    let edits = edits.lock().unwrap();
    assert!(!edits.is_empty());
    assert!(
        edits.iter().all(|d| matches!(d, JournalDelta::Resource(_))),
        "only resource writes: {edits:?}"
    );
}

#[test]
fn a_node_facet_record_is_refused_with_no_legacy_reader() {
    // The form before D216: a node at the record's address holding the facet.
    let facts = facts(profile());
    let birth = birth_resource(&facts).unwrap();
    let mut legacy = Graph::default();
    let surface = node_at(&mut legacy, &birth.resource.id);
    legacy.set_facet(surface, BIRTH_FACET, serde_json::to_value(&facts).unwrap());
    assert!(validate(&legacy).is_err());
    assert!(births(&legacy).is_err());
    // Control: a host may still show a record with a bare node at its address.
    let mut shown = Graph::default();
    let record = save_birth(&mut shown, ASSERTER, &facts).unwrap();
    node_at(&mut shown, &record.resource.id);
    validate(&shown).unwrap();
    assert_eq!(births(&shown).unwrap(), vec![record]);
}
