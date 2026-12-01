// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! P6: re-admit the retained lens and derive and validate the same journal pin.
#![cfg(not(target_arch = "wasm32"))]

use std::{collections::BTreeMap, fs, sync::Arc, time::UNIX_EPOCH};

use eidetic::pack::{BodyValue, LensBody, PACK2_FORMAT, PackHeader, PackKind, TypedBody};
use mere::dataset::{DerivedError, DerivedKey, DerivedSupport, IndexedRead, View};
use mere::formats::canon::{CanonOptions, canonicalize_quads};
use mere::model::Author;
use mere::profile::load::{Limits, LoadRefusal};
use mere::rules::{self, LANGUAGE, REVISION};
use mere_shacl::{
    GraphSelector, RuleShapeProfile, canonical_shape_nquads, validate, validate_read,
};
use mere_test_surface::Surface;
use muniment::DirectoryBackend;
use oxrdf::{Graph, GraphName, NamedNode, Quad, Triple};
use pandect::{MereSessions, PinnedView};
use uuid::Uuid;

#[cfg(feature = "rule-replay")]
mod replay_values;

const RULES: &str = "urn:p6:rules";
const SHAPES: &str = "urn:p6:shapes";
const PAGE: &str = "https://example.org/page";
const SOURCE: &str = "https://example.org/source";
const RULE: &str = "RULE <urn:p6:source-rule> { ?page <urn:p6:derivedFrom> ?source }
                    WHERE { ?page <urn:p6:mentions> ?source }";
const SHAPE: &str = "@prefix sh: <http://www.w3.org/ns/shacl#> .
    <urn:p6:Page> a sh:NodeShape ; sh:targetSubjectsOf <urn:p6:derivedFrom> ;
        sh:property <urn:p6:NeedsTitle> .
    <urn:p6:NeedsTitle> sh:path <urn:p6:title> ; sh:minCount 1 .";

fn local_pack() -> Vec<u8> {
    let graph: Graph = mere::parse_turtle(SHAPE, None)
        .unwrap()
        .quads(View::Live)
        .map(Triple::from)
        .collect();
    let digest = rules::admit(RULE, Some(RULES))
        .unwrap()
        .digest()
        .0
        .to_multihash_bytes();
    let rule = BodyValue::Map(BTreeMap::from([
        ("language".into(), BodyValue::Text(LANGUAGE.into())),
        ("revision".into(), BodyValue::Text(REVISION.into())),
        ("text".into(), BodyValue::Text(RULE.into())),
        ("digest".into(), BodyValue::Bytes(digest)),
    ]));
    let lens = LensBody {
        rules: vec![RULES.into()],
        shapes: vec![SHAPES.into()],
        ..LensBody::default()
    };
    PackHeader {
        format: PACK2_FORMAT.into(),
        id: "urn:p6:lens".into(),
        version: "1.0.0".into(),
        kind: vec![PackKind::Lens, PackKind::Rules, PackKind::Shapes],
        provides: vec!["urn:p6:".into()],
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
                BodyValue::Map(BTreeMap::from([(RULES.into(), rule)])),
            ),
            (
                PackKind::Shapes,
                BodyValue::Map(BTreeMap::from([(
                    SHAPES.into(),
                    BodyValue::Text(canonical_shape_nquads(&graph).unwrap()),
                )])),
            ),
        ]),
    }
    .to_canonical()
    .unwrap()
}

fn page_quad(predicate: &str) -> Quad {
    Quad::new(
        NamedNode::new(PAGE).unwrap(),
        NamedNode::new(predicate).unwrap(),
        NamedNode::new(SOURCE).unwrap(),
        GraphName::DefaultGraph,
    )
}

#[test]
fn mixed_pack_refuses_a_rule_budget_below_its_declared_count() {
    let limits = Limits {
        max_rules: 0,
        ..Limits::default()
    };
    assert!(matches!(
        RuleShapeProfile::load_local(&local_pack(), &limits),
        Err(mere_shacl::ShapeLoadError::Load(LoadRefusal::Limit {
            limit: "rules",
            max: 0
        }))
    ));
}

#[cfg(feature = "rule-replay")]
#[test]
fn reopened_rdfs_lens_validates_each_cursor_with_its_own_schema() {
    use mere::profile::rdfs::RDFS_RULE_SET;

    // Keep the shape from the ordinary local pack, and select RDFS in place of
    // its authored rule. The shape targets the superproperty of the held link.
    let mut header = PackHeader::from_canonical(&local_pack()).unwrap();
    let mut lens = LensBody {
        shapes: vec![SHAPES.into()],
        ..LensBody::default()
    };
    lens.entail.rdfs = true;
    header.kind.retain(|kind| *kind != PackKind::Rules);
    header.body.remove(&PackKind::Rules);
    header.body.insert(PackKind::Lens, lens.to_value().unwrap());
    let bytes = header.to_canonical().unwrap();

    pollster::block_on(async {
        let root = tempfile::tempdir().unwrap();
        let sessions =
            MereSessions::<_, Surface>::new_with(DirectoryBackend::open(root.path()).unwrap());
        let author = Author::person("schema editor");
        let id = sessions
            .mint(author.clone(), None)
            .await
            .unwrap()
            .session_id;
        let mut session = sessions.open_with(id).await.unwrap();
        let [page, source, sub, sup] = [1, 2, 3, 4].map(Uuid::from_u128);
        let (schema, _) = session
            .edit_now(author.clone(), |graph| {
                graph.show(page, PAGE);
                graph.show(source, SOURCE);
                graph.show(sub, "urn:p6:mentions");
                graph.show(sup, "urn:p6:derivedFrom");
                graph.assert(page, source, "urn:p6:mentions");
                graph.assert(
                    sub,
                    sup,
                    "http://www.w3.org/2000/01/rdf-schema#subPropertyOf",
                )
            })
            .unwrap();
        let with_schema = session.journal().live_cursor();
        session
            .edit_now(author, |graph| {
                assert!(graph.withdraw(sub, sup, &schema, 1))
            })
            .unwrap();
        let withdrawn = session.journal().live_cursor();
        assert_ne!(with_schema, withdrawn);
        session.flush(UNIX_EPOCH).await.unwrap();
        drop(session);
        drop(sessions);

        let sessions =
            MereSessions::<_, Surface>::new_with(DirectoryBackend::open(root.path()).unwrap());
        let session = sessions.open_with(id).await.unwrap();
        let selected = RuleShapeProfile::load_local(&bytes, &Limits::default()).unwrap();
        let [active] = selected.rules.as_slice() else {
            panic!("expected only the RDFS pack")
        };
        assert_eq!(active.iri, RDFS_RULE_SET);
        for (cursor, findings) in [(with_schema, 1), (withdrawn, 0)] {
            let pin = session.pin(cursor).unwrap();
            let (key, dataset) = session
                .materialize_pin_rules(&pin, &active.set, &rules::EvalOptions::default())
                .await
                .unwrap();
            let read = IndexedRead::with_derived(Arc::new(dataset), &key).unwrap();
            let shape = selected.shapes.shape(SHAPES).unwrap();
            let report = validate_read(read, GraphSelector::Default, shape.graph()).unwrap();
            assert_eq!(report.findings.len(), findings);
            assert_eq!(report.conforms, findings == 0);
            if let Some(finding) = report.findings.first() {
                assert_eq!(finding.focus_node, NamedNode::new(PAGE).unwrap().into());
                assert_eq!(
                    finding.path.as_ref().unwrap().predicate().unwrap().as_str(),
                    "urn:p6:title"
                );
            }
        }
    });
}

#[derive(Debug, PartialEq, Eq)]
struct Observed {
    selection: Vec<u8>,
    key: DerivedKey,
    support: DerivedSupport,
    report: String,
}

fn interpret(pin: &PinnedView<Surface>, bytes: &[u8]) -> Observed {
    let loaded = RuleShapeProfile::load_local(bytes, &Limits::default()).unwrap();
    let [active] = loaded.rules.as_slice() else {
        panic!("expected one active rule set")
    };
    let shape = loaded.shapes.shape(SHAPES).unwrap();
    assert_eq!(active.iri, RULES);
    assert_eq!(&active.declaring_pin, shape.pack_pin());
    assert!(active.declaring_pin.matches(bytes));
    let key = DerivedKey {
        cursor: pin.cursor(),
        rule_digest: active.set.digest().0,
    };
    let mut data = pin.dataset().clone();
    assert_eq!(
        data.derived_view(&key).unwrap_err(),
        DerivedError::Unavailable
    );
    rules::materialize(&mut data, key, &active.set).unwrap();
    let data = Arc::new(data);
    // The shape only targets pages with the inferred predicate. The held
    // source has zero focus nodes even after the local materialization.
    let asserted = validate(
        data.clone(),
        View::Live,
        GraphSelector::Default,
        shape.graph(),
    )
    .unwrap();
    assert!(asserted.conforms && asserted.findings.is_empty());
    let supports = data
        .derived_view(&key)
        .unwrap()
        .supports(&page_quad("urn:p6:derivedFrom"));
    let [support] = supports.as_slice() else {
        panic!("expected one independent proof: {supports:?}")
    };
    assert_eq!(support.premises, [page_quad("urn:p6:mentions")]);
    assert_eq!(support.method.as_str(), "urn:p6:source-rule");
    let read = IndexedRead::with_derived(data, &key).unwrap();
    let report = validate_read(read, GraphSelector::Default, shape.graph()).unwrap();
    assert!(!report.conforms);
    let [finding] = report.findings.as_slice() else {
        panic!("expected one finding: {:?}", report.findings)
    };
    assert_eq!(
        finding.focus_node,
        oxrdf::Term::from(NamedNode::new(PAGE).unwrap())
    );
    assert_eq!(
        finding.path.as_ref().unwrap().predicate().unwrap().as_str(),
        "urn:p6:title"
    );
    let quads: Vec<_> = report.dataset.iter().map(|q| q.into_owned()).collect();
    Observed {
        selection: loaded.shapes.selection().to_canonical().unwrap(),
        key,
        support: support.clone(),
        report: canonicalize_quads(&quads, &CanonOptions::default())
            .unwrap()
            .nquads,
    }
}

#[test]
fn pinned_pack_reproduces_inference_and_finding_after_directory_reopen() {
    pollster::block_on(async {
        let root = tempfile::tempdir().unwrap();
        let pack_path = root.path().join("lens.cbor");
        let store_path = root.path().join("journal");
        fs::write(&pack_path, local_pack()).unwrap();
        let sessions =
            MereSessions::<_, Surface>::new_with(DirectoryBackend::open(&store_path).unwrap());
        let author = Author::person("p6");
        let id = sessions
            .mint(author.clone(), None)
            .await
            .unwrap()
            .session_id;
        let mut session = sessions.open_with(id).await.unwrap();
        let (page, source) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let resource = root.path().join("page.ttl");
        fs::write(&resource, "<> <urn:p6:mentions> <source> .").unwrap();
        let input = mere::parse_turtle(&fs::read_to_string(resource).unwrap(), Some(PAGE)).unwrap();
        let mut quads = input.quads(View::Live);
        let claim = quads.next().unwrap();
        assert!(quads.next().is_none());
        let (oxrdf::NamedOrBlankNode::NamedNode(subject), oxrdf::Term::NamedNode(object)) =
            (&claim.subject, &claim.object)
        else {
            panic!("the loaded fixture must link two named resources");
        };
        session
            .edit_now(author.clone(), |g| {
                g.show(page, subject.as_str());
                g.show(source, object.as_str());
                g.assert(page, source, claim.predicate.as_str());
            })
            .unwrap();
        let pin = session.pin(session.journal().live_cursor()).unwrap();
        let revision = pin.revision_identity();
        let first = interpret(&pin, &fs::read(&pack_path).unwrap());
        drop(pin);
        // A later assertion satisfies the shape. Reopening at the head in
        // place of the saved cursor would silently change the finding.
        session
            .edit_now(author, |g| g.assert(page, source, "urn:p6:title"))
            .unwrap();
        session.flush(UNIX_EPOCH).await.unwrap();
        drop(session);
        drop(sessions);

        let sessions =
            MereSessions::<_, Surface>::new_with(DirectoryBackend::open(&store_path).unwrap());
        let session = sessions.open_with(id).await.unwrap();
        let bytes = fs::read(&pack_path).unwrap();
        let old = session.pin(revision.cursor).unwrap();
        assert_eq!(old.revision_identity(), revision);
        assert_eq!(interpret(&old, &bytes), first);
        let head = session.pin(session.journal().live_cursor()).unwrap();
        assert_eq!(
            head.dataset().derived_view(&first.key).unwrap_err(),
            DerivedError::StaleRevision
        );
        let loaded = RuleShapeProfile::load_local(&bytes, &Limits::default()).unwrap();
        let key = DerivedKey {
            cursor: head.cursor(),
            ..first.key
        };
        let mut data = head.dataset().clone();
        rules::materialize(&mut data, key, &loaded.rules[0].set).unwrap();
        let read = IndexedRead::with_derived(data, &key).unwrap();
        let report = validate_read(
            read,
            GraphSelector::Default,
            loaded.shapes.shape(SHAPES).unwrap().graph(),
        )
        .unwrap();
        assert!(report.conforms && report.findings.is_empty());
    });
}
