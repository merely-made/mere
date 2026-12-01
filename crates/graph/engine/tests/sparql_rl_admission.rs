// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

#![cfg(feature = "query")]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use eidetic::pack::{BodyValue, LensBody, PACK2_FORMAT, PackHeader, PackKind, TypedBody};
use mere::profile::load::{Limits, LoadRefusal};
use mere::profile::load_local_rule_shape_selection;
use mere::rules::{LANGUAGE, REVISION};
use mere::rules::{RuleError, admit, admit_with_limit, check_syntax, check_well_formed};

#[allow(dead_code)]
#[path = "w3c_conformance/manifest.rs"]
mod manifest;

const PIN: &str = "e79670afeeff120e9b3671f3be0913f2055f1f74";
const SUITE: &str = "shacl12-test-suite/tests/sparql-rl";

#[test]
#[ignore = "requires the pinned Data Shapes checkout (MERE_DATA_SHAPES_DIR)"]
fn pinned_manifests() {
    let checkout = std::env::var_os("MERE_DATA_SHAPES_DIR").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../../crates/data-shapes"),
        PathBuf::from,
    );
    let suite = checkout.join(SUITE);
    let pinned = Command::new("git")
        .current_dir(&checkout)
        .args(["diff", "--quiet", PIN, "--", SUITE])
        .status()
        .unwrap();
    assert!(pinned.success(), "the suite files must match {PIN}");
    let mut failed = 0;
    for (directory, category, expected) in [
        ("syntax", "Syntax", 212),
        ("wellformed", "WellFormedness", 59),
        ("stratification", "Stratification", 21),
    ] {
        let mut entries = Vec::new();
        manifest::walk(&suite.join(directory).join("manifest.ttl"), &mut entries).unwrap();
        assert_eq!(entries.len(), expected, "{directory} manifest population");
        let mut passed = 0;
        for entry in entries {
            assert_eq!(entry.kinds.len(), 1, "{}", entry.id);
            let kind = &entry.kinds[0];
            let accept = kind == &format!("RulesPositive{category}Test");
            assert!(
                accept || kind == &format!("RulesNegative{category}Test"),
                "{kind}"
            );
            let action = entry.action.expect("manifest mf:action");
            let source = std::fs::read_to_string(&action).unwrap();
            let base = manifest::file_url(&action);
            let result = match directory {
                "syntax" => check_syntax(&source, Some(&base)),
                "wellformed" => check_well_formed(&source, Some(&base)),
                _ => admit(&source, Some(&base)).map(|_| ()),
            };
            let valid = match (&result, accept, directory) {
                (Ok(()), true, _) => true,
                (Err(RuleError::Syntax(_)), false, "syntax") => true,
                (Err(RuleError::IllFormed(_)), false, "wellformed") => true,
                (Err(RuleError::Unstratified), false, "stratification") => true,
                _ => false,
            };
            if valid {
                passed += 1;
            } else {
                eprintln!("{directory}: {} {kind}: {result:?}", action.display());
            }
        }
        failed += expected - passed;
        println!("{directory}: {passed}/{expected}");
    }
    assert_eq!(failed, 0, "admission manifest mismatches");
}

#[test]
fn normalized_rule_digest_and_refusals() {
    let text = "PREFIX : <urn:test:> RULE { ?s :b ?o } WHERE { ?s :a ?o }";
    let equivalent = "rule{?s <urn:test:b> ?o} where { ?s <urn:test:a> ?o . } # format";
    let other = "rule{?s <urn:test:c> ?o} where { ?s <urn:test:a> ?o . }";
    let admitted = admit(text, None).unwrap();
    assert_eq!(admitted.digest(), admit(equivalent, None).unwrap().digest());
    assert_ne!(admitted.digest(), admit(other, None).unwrap().digest());
    assert!(matches!(
        admit("RULE { ?s <urn:p> 1 } WHERE {}", None),
        Err(RuleError::IllFormed(_))
    ));
    assert_eq!(
        admit(
            "RULE { <urn:s> <urn:p> 1 } WHERE { NOT { <urn:s> <urn:p> 1 } }",
            None
        ),
        Err(RuleError::Unstratified)
    );
}

#[test]
fn parsing_allocated_identifiers_does_not_move_the_digest() {
    let source = "PREFIX : <urn:test:>
        DATA { [] :base :value }
        RULE { [ :count ?n ] :summary :value }
        WHERE { GROUP { [] :base ?o } [ ?n := COUNT(*) ] }";
    let expected = admit(source, None).unwrap();
    for _ in 0..10 {
        assert_eq!(expected.digest(), admit(source, None).unwrap().digest());
    }
    assert_eq!(
        admit_with_limit("RULE {} WHERE {} RULE {} WHERE {}", None, 1),
        Err(RuleError::RuleLimit { max: 1 })
    );
}

#[test]
fn local_pack_checks_revision_and_normalized_digest() {
    const IRI: &str = "urn:admission:rules";
    const TEXT: &str = "RULE { ?s <urn:test:other> ?o } WHERE { ?s <urn:test:original> ?o }";
    let digest = admit(TEXT, Some(IRI))
        .unwrap()
        .digest()
        .0
        .to_multihash_bytes();
    let pack = |revision: &str, digest: &[u8]| {
        let rules = BodyValue::Map(BTreeMap::from([
            ("language".into(), BodyValue::Text(LANGUAGE.into())),
            ("revision".into(), BodyValue::Text(revision.into())),
            ("text".into(), BodyValue::Text(TEXT.into())),
            ("digest".into(), BodyValue::Bytes(digest.to_vec())),
        ]));
        let lens = LensBody {
            rules: vec![IRI.into()],
            ..LensBody::default()
        };
        PackHeader {
            format: PACK2_FORMAT.into(),
            id: "urn:admission:profile".into(),
            version: "1.0.0".into(),
            kind: vec![PackKind::Lens, PackKind::Rules],
            provides: vec!["urn:admission:".into()],
            licence: "CC0-1.0".into(),
            requires: vec![],
            credit: vec![],
            contributes: vec![],
            scopes: vec![],
            parts: vec![],
            body: BTreeMap::from([
                (PackKind::Lens, lens.to_value().unwrap()),
                (
                    PackKind::Rules,
                    BodyValue::Map(BTreeMap::from([(IRI.into(), rules)])),
                ),
            ]),
        }
        .to_canonical()
        .unwrap()
    };
    let load = |revision, digest: &[u8]| {
        load_local_rule_shape_selection(&pack(revision, digest), &Limits::default())
    };
    let selected = load(REVISION, &digest).unwrap();
    assert_eq!(selected.rules[0].iri, IRI);
    assert_eq!(
        selected.rules[0].declaring_pin,
        selected.shapes.profile.selection.lens
    );
    for (revision, bytes, reason) in [
        (REVISION, &[][..], "normalized rule-set digest mismatch"),
        (
            "urn:unexpected:draft",
            digest.as_slice(),
            "unsupported rule-set format or draft revision",
        ),
    ] {
        assert!(
            matches!(load(revision, bytes), Err(LoadRefusal::RuleSet { iri, reason: found, .. })
            if iri == IRI && found == reason)
        );
    }
}
