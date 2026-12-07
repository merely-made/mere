// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::model::placement_table::PLACEMENT;
use crate::model::relation::RelationSelector;

#[test]
fn every_stored_name_reads_as_the_iri_it_meant() {
    for (family, sub_kind, iri, _) in PLACEMENT {
        assert_eq!(predicate_iri(family, sub_kind), iri, "{family}::{sub_kind}");
    }
    assert_eq!(
        family_iri("Containment"),
        core::iri(ids::FAMILY_CONTAINMENT)
    );
}

#[test]
fn a_name_the_core_pack_lacks_keeps_its_minting_scheme() {
    // Retired workspace names read as IRIs no table holds, so they drop.
    let retired = predicate_iri("Arrangement", "TabNeighbor");
    assert!(retired.ends_with("#arrangement.tab-neighbor"), "{retired}");
    assert!(core::terms().id(&retired).is_none());
}

#[test]
fn a_selector_reads_its_iri_form_and_refuses_names() {
    let family = RelationSelector::family(ids::FAMILY_PROVENANCE);
    let read: RelationSelector =
        serde_json::from_str(&serde_json::to_string(&family).unwrap()).unwrap();
    assert_eq!(read, family);
    for old in [
        r#"{"Containment":"UserFolder"}"#,
        r#"{"Family":"Provenance"}"#,
    ] {
        let error = serde_json::from_str::<RelationSelector>(old).unwrap_err();
        assert_eq!(
            crate::model::old_form::form_in(&error.to_string()),
            Some(crate::model::old_form::FAMILY_NAMES),
            "{old}"
        );
    }
    // Negative control: two entries are refused, not merged.
    assert!(serde_json::from_str::<RelationSelector>(r#"{"Family":"a","Semantic":"b"}"#).is_err());
}
