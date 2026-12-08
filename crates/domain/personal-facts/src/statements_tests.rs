// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Facts as statements under the dramatis pack (declared-lens D25, D26, D46,
//! D48 to D50).

use super::*;
use dramatis::birth::{BirthPlace, BirthTime};
use gaz::{Endpoint, EndpointKind, Handle, HandleKind};
use mere::projection::RdfSource;

/// Every held quad of the graph's projection, as text.
fn exported(g: &Graph) -> Vec<String> {
    g.held_quads().map(|quad| quad.to_string()).collect()
}

#[test]
fn the_pack_ids_are_the_loaded_terms() {
    assert_eq!(vocab::ids::PACK_ID, "https://mere.computer/packs/dramatis");
    assert_eq!(vocab::ids::TERMS.len(), 22);
    for (iri, id) in vocab::ids::TERMS {
        assert!(iri.starts_with(vocab::NAMESPACE), "{iri}");
        assert_eq!(vocab::terms().id(iri), Some(id), "{iri}");
        assert!(
            vocab::predicate(iri).is_some() != vocab::class(iri).is_some(),
            "{iri} is a predicate or a class of the pack"
        );
    }
    // Control: a core predicate is not the pack's.
    assert!(vocab::predicate("https://mere.computer/ns/rel#cites").is_none());
}

#[test]
fn every_birth_shape_reads_back_exactly_under_its_content_address() {
    let mut shapes = Vec::new();
    for time in [
        BirthTime::Unknown,
        BirthTime::Known {
            hour: 0,
            minute: 5,
            second: 9,
        },
        BirthTime::Approximate {
            hour: 23,
            minute: 59,
            second: 59,
            uncertainty_seconds: 900,
        },
    ] {
        for place in [
            None,
            Some(BirthPlace {
                label: "Synthetic town".into(),
                latitude_microdegrees: Some(-90_000_000),
                longitude_microdegrees: Some(180_000_000),
                precision: "city".into(),
            }),
            Some(BirthPlace {
                label: "Synthetic county".into(),
                latitude_microdegrees: None,
                longitude_microdegrees: None,
                precision: "region".into(),
            }),
        ] {
            let mut f = facts(profile());
            f.date = dramatis::birth::CivilDate::new(7, 2, 28).unwrap();
            f.time = time;
            f.place = place;
            shapes.push(f.clone());
            f.timezone = None;
            f.source.reference = Some("urn:synthetic:receipt".into());
            shapes.push(f);
        }
    }
    let mut g = Graph::default();
    let mut expected = Vec::new();
    for f in &shapes {
        let saved = save_birth(&mut g, ASSERTER, f).unwrap();
        assert_eq!(saved, birth_resource(f).unwrap(), "blake3 of the JSON");
        expected.push(saved);
    }
    expected.sort_by(|a, b| a.resource.id.cmp(&b.resource.id));
    assert_eq!(births(&g).unwrap(), expected);
    assert_eq!(expected.len(), 18);
}

#[test]
fn a_contact_with_lists_reads_back_exactly() {
    let mut g = Graph::default();
    let id = LocalId::from_random([4; 16]);
    let mut contact = gaz::Contact::new_local("Listed", id)
        .with_handle(Handle::new(HandleKind::Acct, "acct:listed@example.test"))
        .with_endpoint(Endpoint::new(
            EndpointKind::Gemini,
            "gemini://example.test/",
        ));
    contact.note = Some("a note".into());
    contact.last_contact_ms = Some(1_700_000_000_000);
    let subject = SubjectRef::Contact {
        scope: PersonaScope::new("persona-a"),
        anchor: contact.anchor().clone(),
    };
    let record = ContactResource {
        subject: subject.clone(),
        contact,
    };
    let resource = contact_resource(&record).unwrap();
    let fields = contact_fields(&record.contact).unwrap();
    assert_eq!(
        fields
            .iter()
            .filter(|f| f.datatype == Some(vocab::RDF_JSON))
            .count(),
        2,
        "the two non-empty lists, one rdf:JSON each"
    );
    put_personal(
        &mut g,
        ASSERTER,
        &resource.id,
        ids::CONTACT,
        &fields,
        &subject,
    )
    .unwrap();
    put_association(
        &mut g,
        ASSERTER,
        &SubjectResourceAssociation::about(subject, resource),
    )
    .unwrap();
    assert_eq!(contacts(&g).unwrap(), vec![record]);
}

#[test]
fn every_statement_is_under_a_declared_term_and_none_is_a_facet() {
    let mut g = Graph::default();
    let subject = create_contact(
        &mut g,
        ASSERTER,
        "persona-a",
        LocalId::from_random([5; 16]),
        "Declared",
    )
    .unwrap();
    save_birth(&mut g, ASSERTER, &facts(subject)).unwrap();
    let held = Held::of(&g);
    let mut predicates = BTreeSet::new();
    for resource in held.resources.iter().filter(|r| r.iri.starts_with(PREFIX)) {
        assert!(
            resource.facets.iter().all(|f| !f.starts_with("dramatis.")),
            "no facet record"
        );
        for property in &resource.properties {
            assert!(vocab::predicate(&property.predicate).is_some());
            predicates.insert(property.predicate.clone());
        }
        for class in &resource.classes {
            assert!(vocab::class(&class.classification.value).is_some());
        }
    }
    let edges: BTreeSet<_> = held
        .statements
        .iter()
        .map(|s| s.predicate.clone())
        .collect();
    assert_eq!(
        edges,
        BTreeSet::from([dramatis("about"), dramatis("subject")])
    );
    assert!(predicates.contains(&dramatis("birthDate")));
    assert!(predicates.contains(&dramatis("petname")));
}

#[test]
fn a_personal_record_with_an_undeclared_predicate_is_refused() {
    let mut g = Graph::default();
    let record = save_birth(&mut g, ASSERTER, &facts(profile())).unwrap();
    validate(&g).unwrap();
    for predicate in ["https://schema.org/name".to_owned(), dramatis("undeclared")] {
        let mut forged = g.clone();
        forge_literal(&mut forged, &record.resource.id, &predicate, "extra");
        let refusal = validate(&forged).unwrap_err();
        assert!(refusal.contains("undeclared predicate"), "{refusal}");
        assert!(births(&forged).is_err());
    }
    // A dramatis literal off a personal record is refused too.
    let mut stray = g.clone();
    forge_literal(
        &mut stray,
        "https://stray.test/",
        &dramatis("birthDate"),
        "2000-01-01",
    );
    assert!(validate(&stray).is_err());
}

#[test]
fn a_noncanonical_spelling_of_a_record_is_refused() {
    let mut g = Graph::default();
    let record = save_birth(&mut g, ASSERTER, &facts(profile())).unwrap();
    // The same date, spelled otherwise: one record has one spelling.
    forge_literal(
        &mut g,
        &record.resource.id,
        &dramatis("birthDate"),
        "2000-1-1",
    );
    assert!(validate(&g).is_err());
}

#[test]
fn facts_export_and_a_json_ld_literal_still_exports() {
    let mut g = Graph::default();
    let record = save_birth(&mut g, ASSERTER, &facts(profile())).unwrap();
    // An undeclared literal on an ordinary resource, as JSON-LD ingest writes one.
    forge_literal(
        &mut g,
        "https://a.test/",
        "https://schema.org/datePublished",
        "2026-06-02",
    );
    validate(&g).unwrap();
    let quads = exported(&g);
    let has = |needle: &str| quads.iter().any(|quad| quad.contains(needle));
    assert!(has("<https://schema.org/datePublished> \"2026-06-02\""));
    assert!(has(&format!(
        "<{}> <{}> \"2000-01-01\"^^<http://www.w3.org/2001/XMLSchema#date>",
        record.resource.id,
        dramatis("birthDate")
    )));
    assert!(has(&format!(
        "<{}> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <{}>",
        record.resource.id,
        dramatis("BirthFacts")
    )));
    assert!(has(&format!(
        "<{}> <{}> <mere://personal-facts/subject/profile/receipt>",
        record.resource.id,
        dramatis("about")
    )));
}

#[test]
fn old_facet_records_are_refused_and_not_read() {
    let f = facts(profile());
    let birth = birth_resource(&f).unwrap();
    let mut old = Graph::default();
    set_facet(
        &mut old,
        &birth.resource.id,
        BIRTH_FACET,
        serde_json::to_string(&f).unwrap(),
    );
    assert!(validate(&old).is_err());
    assert!(births(&old).is_err());
    let mut elsewhere = Graph::default();
    set_facet(
        &mut elsewhere,
        "https://elsewhere.test/",
        ASSOCIATION_FACET,
        "{}".into(),
    );
    assert!(validate(&elsewhere).is_err());
    // Control: the statement form of the same facts reads.
    let mut current = Graph::default();
    save_birth(&mut current, ASSERTER, &f).unwrap();
    assert_eq!(births(&current).unwrap(), vec![birth]);
}

#[test]
fn subject_and_external_iris_read_back_to_what_they_name() {
    let contact = SubjectRef::Contact {
        scope: PersonaScope::new("persona a/b"),
        anchor: gaz::Anchor::Local(LocalId::from_random([6; 16])),
    };
    for subject in [profile(), contact] {
        let iri = iri::subject_iri(&subject).unwrap();
        assert_eq!(iri::name(&iri).unwrap(), Named::Subject(subject));
    }
    let external = ResourceRef {
        domain: "address owner".into(),
        id: "household/address%".into(),
        revision: "exact v1".into(),
    };
    let iri = target_iri(&external);
    assert_eq!(target_of(&iri).unwrap(), external);
    // Control: a spelling that is not the minted one is refused.
    assert!(iri::name(&iri.replace("%20", "+")).is_err());
}
