// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Listed writers in a personal graph: admission, projection, and the
//! writers folded from the log (persona document D53, D58, D72, D73).

use identity::{IdentityProvider, InMemoryProvider};
use muniment::MemoryBackend;
use stickleback::Writer;

use super::listed_fixtures::*;
use super::*;
use crate::test_surface::{StatementFold, Surface};

const NODE_A: Uuid = Uuid::from_u128(0xa1);
const NODE_B: Uuid = Uuid::from_u128(0xb2);

fn shown(projection: &SyncProjection<Surface>, id: Uuid) -> bool {
    projection.graph.shown(id).is_some()
}

fn keyring() -> Arc<DataKeyring> {
    let mut keyring = DataKeyring::new();
    keyring.rotate_random().expect("a fresh secret");
    Arc::new(keyring)
}

fn plain_record(events: Vec<PersonalGraphEvent>) -> PersonalGraphRecord {
    PersonalGraphRecord {
        events,
        parents: Vec::new(),
        writer_attestation: None,
    }
}

/// An operation by `writer` with `extensions` as given, over `body`.
fn signed(
    writer: &Writer,
    extensions: PersonalGraphExt,
    body: &[u8],
    seq_num: u32,
    backlink: Option<[u8; 32]>,
) -> Operation<PersonalGraphExt> {
    let builder = Header::builder()
        .body(body)
        .seq_num(seq_num)
        .backlink(backlink.map(Hash::from));
    let header = writer.header(builder, extensions).unwrap();
    Operation {
        hash: header.hash(),
        header,
        body: Some(Body::from_bytes(body)),
    }
}

fn sealed_body(keyring: &DataKeyring, record: &PersonalGraphRecord) -> Vec<u8> {
    let envelope = keyring
        .seal_random(&encode_cbor(record).unwrap())
        .unwrap();
    encode_cbor(&envelope).unwrap()
}

fn listed_ext(master: u8) -> PersonalGraphExt {
    PersonalGraphExt {
        graph: GRAPH,
        persona: Some(public(master)),
        ..PersonalGraphExt::default()
    }
}

async fn refused(
    reader: &PersonalGraphReplica<MemoryBackend>,
    operation: &Operation<PersonalGraphExt>,
) -> &'static str {
    code(&reader.accept(operation).await.unwrap_err())
}

fn relation(from: Uuid, to: Uuid) -> PersonalGraphEvent {
    PersonalGraphEvent::AssertRelation {
        from,
        to,
        relation: RelationClaim::new(core_pack::iri(ids::REL_CITES), None),
        assertion_version: None,
        statement_id: None,
        asserted_at_ms: None,
        basis: None,
    }
}

/// b: two listed devices of one persona write, exchange in log order, and
/// fold one graph whose writers' subject is the master.
#[tokio::test]
async fn two_listed_devices_of_one_persona_fold_one_graph() {
    let devices = persona(1, CREATED, &[DEVICE_A, DEVICE_B]);
    let (a, b) = (&devices[0], &devices[1]);
    let (mut on_a, mut on_b) = (replica(a), replica(b));
    let a_log = vec![
        on_a.present(&*a.persona_document, &*a.device_document)
            .await
            .unwrap()
            .unwrap(),
        on_a.author(vec![add_node(0xa1, "https://a.test/")])
            .await
            .unwrap(),
    ];
    let b_log = vec![
        on_b.present(&*b.persona_document, &*b.device_document)
            .await
            .unwrap()
            .unwrap(),
        on_b.author(vec![add_node(0xb2, "https://b.test/")])
            .await
            .unwrap(),
    ];
    assert_eq!(a_log[1].header.extensions.persona, Some(public(1)));
    assert_eq!(a_log[1].header.extensions.writer_attestation, None);
    for operation in &a_log {
        on_b.accept(operation).await.unwrap();
    }
    for operation in &b_log {
        on_a.accept(operation).await.unwrap();
    }
    for replica in [&on_a, &on_b] {
        let projection = replica.projection_with(&StatementFold).await.unwrap();
        assert!(shown(&projection, NODE_A) && shown(&projection, NODE_B));
        assert_eq!(projection.writers.len(), 4);
        assert!(
            projection
                .writers
                .iter()
                .all(|receipt| receipt.stable_subject == public(1))
        );
        assert!(projection.left_out.is_empty());
        for device in [a, b] {
            let writers = &projection.graph_writers;
            assert_eq!(writers.master_of(&device.author()), Some(public(1)));
        }
    }
}

/// c: an attested device (D58) and a listed device of one persona write one
/// graph; both are read, under one asserter.
#[tokio::test]
async fn an_attested_and_a_listed_device_assert_as_one_persona() {
    let master = InMemoryProvider::from_seed([1; 32]);
    assert_eq!(master.master_public_key().to_bytes(), public(1));
    let roster = SyncRoster::new([public(1)]);
    let mut attested =
        PersonalGraphReplica::for_identity(MemoryBackend::new(), GRAPH, &master, roster, selection())
            .unwrap();
    let devices = persona(1, CREATED, &[DEVICE_A]);
    let mut listed = replica(&devices[0]);

    let mut from_attested = vec![
        attested
            .author(vec![add_node(0xa1, "https://a.test/")])
            .await
            .unwrap(),
    ];
    let mut from_listed = vec![
        listed
            .present(&*devices[0].persona_document, &*devices[0].device_document)
            .await
            .unwrap()
            .unwrap(),
        listed
            .author(vec![add_node(0xb2, "https://b.test/")])
            .await
            .unwrap(),
    ];
    for operation in &from_attested {
        listed.accept(operation).await.unwrap();
    }
    for operation in &from_listed {
        attested.accept(operation).await.unwrap();
    }
    from_attested.push(attested.author(vec![relation(NODE_A, NODE_B)]).await.unwrap());
    from_listed.push(listed.author(vec![relation(NODE_A, NODE_B)]).await.unwrap());
    listed.accept(&from_attested[1]).await.unwrap();
    attested.accept(&from_listed[2]).await.unwrap();

    let asserter = Author::person(hex32(&public(1))).asserter_iri();
    for replica in [&attested, &listed] {
        let projection = replica.projection_with(&StatementFold).await.unwrap();
        assert!(shown(&projection, NODE_A) && shown(&projection, NODE_B));
        let statements = projection.graph.held_statements(NODE_A, NODE_B);
        assert!(!statements.is_empty());
        assert!(
            statements
                .iter()
                .all(|statement| statement.provenance_iri.as_deref() == Some(asserter.as_str()))
        );
        let signers: BTreeSet<_> = projection.writers.iter().map(|r| r.signer).collect();
        assert_eq!(signers.len(), 2, "two devices signed");
    }
}

/// d: each refusal, by its code.
#[tokio::test]
async fn listed_writers_are_refused_by_code() {
    let reader = observer(1);
    let devices = persona(1, CREATED, &[DEVICE_A]);
    let a = &devices[0];
    let writer = a.writer();
    let write = |events, seq_num, backlink| {
        to_operation(&writer, GRAPH, &plain_record(events), seq_num, backlink, None).unwrap()
    };

    // A log that does not open with a presentation, and a later operation
    // whose opening is not held.
    let content = write(vec![add_node(0xa1, "https://a.test/")], 0, None);
    assert_eq!(refused(&reader, &content).await, "log-opens-without-presentation");
    let later = write(vec![add_node(0xa1, "https://a.test/")], 1, Some([9; 32]));
    assert_eq!(refused(&reader, &later).await, "writer-not-yet-listed");

    // Another graph's label, and the mesh's.
    for label in [personal_graph_device_label([0x78; 32]), "mesh".to_owned()] {
        let elsewhere = &persona_under(1, CREATED, &label, &[DEVICE_A])[0];
        let presented = write(vec![elsewhere.event()], 0, None);
        assert_eq!(refused(&reader, &presented).await, "device-label-not-this-graph");
    }

    // A persona outside the roster.
    let stranger = &persona(9, CREATED, &[DEVICE_A])[0];
    let presented = to_operation(
        &stranger.writer(),
        GRAPH,
        &plain_record(vec![stranger.event()]),
        0,
        None,
        None,
    )
    .unwrap();
    assert_eq!(refused(&reader, &presented).await, "personal-graph-writer-not-admitted");

    // A device document that lists another author.
    let impostor = listed_writer(30, 1);
    let presented = to_operation(
        &impostor,
        GRAPH,
        &plain_record(vec![a.event()]),
        0,
        None,
        None,
    )
    .unwrap();
    assert_eq!(refused(&reader, &presented).await, "device-documents-unlisted-author");

    // A presentation beside other content, or too large.
    let crowded = write(vec![a.event(), add_node(0xa1, "https://a.test/")], 0, None);
    assert_eq!(refused(&reader, &crowded).await, "presentation-not-alone");
    let huge = PersonalGraphEvent::PresentDevice {
        persona_document: "x".repeat(MAX_PRESENTED_TEXT_BYTES + 1),
        device_document: a.device_document.clone(),
    };
    let huge = write(vec![huge], 0, None);
    assert_eq!(refused(&reader, &huge).await, "presented-document-too-large");

    // A sealed presentation: opening a log, and later to a keyed reader.
    let ring = keyring();
    let sealed_ext = PersonalGraphExt {
        encryption: PersonalEncryption::GroupV1,
        ..listed_ext(1)
    };
    let body = sealed_body(&ring, &plain_record(vec![a.event()]));
    let sealed = signed(&writer, sealed_ext.clone(), &body, 0, None);
    assert_eq!(refused(&reader, &sealed).await, "sealed-presentation");
    let mut keyed = observer(1);
    keyed.set_keyring(Arc::clone(&ring));
    let opening = write(vec![a.event()], 0, None);
    keyed.accept(&opening).await.unwrap();
    let again = signed(&writer, sealed_ext, &body, 1, Some(*opening.hash.as_bytes()));
    assert_eq!(refused(&keyed, &again).await, "sealed-presentation");

    // A persona named beside an attestation.
    let attestation = InMemoryProvider::from_seed([1; 32])
        .attest_derived_key(&personal_graph_identity_salt(GRAPH))
        .unwrap();
    let both = PersonalGraphExt {
        writer_attestation: Some(attestation),
        ..listed_ext(1)
    };
    let body = encode_cbor(&plain_record(vec![a.event()])).unwrap();
    let both = signed(&writer, both, &body, 0, None);
    assert_eq!(refused(&reader, &both).await, "persona-and-attestation");
}

/// The writer of a sealed operation, with the presentation before it.
async fn sealed_by_listed_writer() -> (Arc<DataKeyring>, Vec<Operation<PersonalGraphExt>>, Device) {
    let device = persona(1, CREATED, &[DEVICE_A]).remove(0);
    let mut writer = replica(&device);
    let ring = keyring();
    writer.set_keyring(Arc::clone(&ring));
    let presented = writer
        .present(&*device.persona_document, &*device.device_document)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(presented.header.extensions.encryption, PersonalEncryption::Plaintext);
    let sealed = writer
        .author(vec![add_node(0xa1, "https://sealed.test/")])
        .await
        .unwrap();
    assert_eq!(sealed.header.extensions.encryption, PersonalEncryption::GroupV1);
    (ring, vec![presented, sealed], device)
}

/// e: a device with no key admits a listed writer's sealed operation, and
/// projects it once the key arrives.
#[tokio::test]
async fn a_sealed_operation_by_a_listed_writer_waits_for_the_key() {
    let (ring, log, _) = sealed_by_listed_writer().await;
    let mut reader = observer(1);
    for operation in &log {
        reader.accept(operation).await.unwrap();
    }
    let before = reader.projection_with(&StatementFold).await.unwrap();
    assert_eq!(before.unreadable, 1);
    assert!(!shown(&before, NODE_A));
    reader.set_keyring(ring);
    let after = reader.projection_with(&StatementFold).await.unwrap();
    assert_eq!(after.unreadable, 0);
    assert!(shown(&after, NODE_A));
}

/// h: a device with no key reads who writes the graph, and where each
/// writer's carrier is.
#[tokio::test]
async fn graph_writers_answer_without_a_key() {
    let (_, log, device) = sealed_by_listed_writer().await;
    let reader = observer(1);
    for operation in &log {
        reader.accept(operation).await.unwrap();
    }
    let writers = graph_writers(&reader.sync_store(), GRAPH).await.unwrap();
    let projected = reader.projection_with(&StatementFold).await.unwrap();
    for writers in [&writers, &projected.graph_writers] {
        assert!(writers.is_listed(&device.author()));
        assert_eq!(writers.master_of(&device.author()), Some(public(1)));
        assert_eq!(writers.carrier_of(&device.author()), Some(device.carrier()));
        assert_eq!(writers.author_of_carrier(&device.carrier()), Some(device.author()));
        assert_eq!(writers.author_of_carrier(&device.author()), None);
        assert_eq!(writers.persona_texts().count(), 1);
        assert_eq!(writers.device_texts().count(), 1);
        let persona = insigne::persona_uuid(&public(1));
        assert!(writers.documents().persona(&persona).is_some());
    }
    // An author nobody presented answers nothing.
    assert!(writers.master_of(&public(99)).is_none());
}

/// Key agreement read without a key resolves a listed author to its master.
#[tokio::test]
async fn key_agreement_names_a_listed_authors_master() {
    let device = persona(1, CREATED, &[DEVICE_A]).remove(0);
    let mut writer = replica(&device);
    writer
        .present(&*device.persona_document, &*device.device_document)
        .await
        .unwrap();
    let (_, bundle) = stickleback::GroupSession::new(
        stickleback::GroupSessionId(GRAPH),
        &InMemoryProvider::from_seed([0x75; 32]),
    )
    .unwrap();
    writer
        .author(vec![PersonalGraphEvent::PublishPrekey {
            bundle: bundle.to_bytes().unwrap(),
        }])
        .await
        .unwrap();
    let steps = key_agreement(&writer.sync_store(), GRAPH).await.unwrap();
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].author_root, public(1));
}
