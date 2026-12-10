// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Authoring through the writer handle (persona document D75), the
//! presentation, the device label, and several local device names.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use identity::{IdentityProvider, InMemoryProvider};
use muniment::MemoryBackend;
use stickleback::Writer;

use super::listed_fixtures::*;
use super::*;

fn pin_event() -> PersonalGraphEvent {
    PersonalGraphEvent::AddNode {
        id: Uuid::from_u128(0xa1),
        address: "https://pin.test/".into(),
        title: "Pin".into(),
    }
}

/// a: an attested header and a legacy header keep the hashes they had
/// before the persona field and the writer handle (captured at `287fbdc10`).
#[tokio::test]
async fn attested_and_legacy_headers_keep_their_hashes() {
    let identity = Arc::new(InMemoryProvider::from_seed([0xa1; 32]));
    let roster = SyncRoster::new([identity.master_public_key().to_bytes()]);
    let mut attested = PersonalGraphReplica::for_identity(
        MemoryBackend::new(),
        GRAPH,
        identity.clone(),
        roster,
        SyncSelection::default(),
    )
    .unwrap();
    let first = attested.author(vec![pin_event()]).await.unwrap();
    let second = attested.author(vec![pin_event()]).await.unwrap();
    assert_eq!(
        first.hash.to_hex(),
        "c5e00e830c6875bcd7b4c55defecff421453fb0c81f9438670149b27e14b2ac5"
    );
    assert_eq!(
        second.hash.to_hex(),
        "cac36e73ecda199a46d1c7afbb7fcb0a33caec46d0d3a3aa92fef08224ea2a35"
    );

    let seed = [0x73; 32];
    let subject = *SigningKey::from_bytes(&seed).verifying_key().as_bytes();
    let mut legacy = PersonalGraphReplica::new(
        MemoryBackend::new(),
        GRAPH,
        seed,
        SyncRoster::new([subject]),
        SyncSelection::default(),
    );
    let operation = legacy.author(vec![pin_event()]).await.unwrap();
    assert_eq!(
        operation.hash.to_hex(),
        "c3b0b0f003ca4449f83c299a143c50a24d900b3798a41b0d8875c345738caf82"
    );
}

/// i: a signer that refuses writes nothing, and the same call succeeds
/// once it signs; before presenting, a listed writer authors nothing.
#[tokio::test]
async fn a_refused_signature_writes_nothing() {
    let device = persona(1, CREATED, &[DEVICE_A]).remove(0);
    let locked = Arc::new(AtomicBool::new(true));
    let gate = Arc::clone(&locked);
    let held = key(DEVICE_A.author);
    let writer = Writer::elsewhere(device.author(), public(1), move |bytes| {
        if gate.load(Ordering::SeqCst) {
            return Err("locked".into());
        }
        Ok(held.sign(bytes).to_bytes())
    });
    let mut replica = PersonalGraphReplica::for_writer(
        MemoryBackend::new(),
        GRAPH,
        writer,
        SyncRoster::new([public(1)]),
        selection(),
    );
    let content = || vec![add_node(0xa1, "https://a.test/")];
    assert!(matches!(
        replica.author(content()).await,
        Err(PersonalGraphError::NotPresented)
    ));
    let refused = replica
        .present(&*device.persona_document, &*device.device_document)
        .await;
    assert!(matches!(
        refused,
        Err(PersonalGraphError::Signing(SigningRefusal::Refused(_)))
    ));
    assert!(!replica.has_presented().await.unwrap(), "nothing written");

    locked.store(false, Ordering::SeqCst);
    let presented = replica
        .present(&*device.persona_document, &*device.device_document)
        .await
        .unwrap();
    assert!(presented.is_some());
    replica.author(content()).await.unwrap();
}

/// j: presenting the same texts again writes nothing; a changed text is
/// presented again.
#[tokio::test]
async fn presenting_is_idempotent_until_a_text_changes() {
    let first = persona(1, CREATED, &[DEVICE_A]).remove(0);
    let changed = persona(1, LATER, &[DEVICE_A]).remove(0);
    let mut replica = replica(&first);
    let present = |device: &Device| {
        (
            device.persona_document.clone(),
            device.device_document.clone(),
        )
    };
    let (persona_text, device_text) = present(&first);
    assert!(replica.present(&*persona_text, &*device_text).await.unwrap().is_some());
    assert!(replica.present(&*persona_text, &*device_text).await.unwrap().is_none());
    // Only the device document changes.
    let (_, new_device) = present(&changed);
    assert!(replica.present(&*persona_text, &*new_device).await.unwrap().is_some());
    assert!(replica.present(&*persona_text, &*new_device).await.unwrap().is_none());
    let author = VerifyingKey::from_bytes(&first.author()).unwrap();
    let log = replica
        .sync_store()
        .get_log_entries(&author, &PERSONAL_GRAPH_LOG, None, None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(log.len(), 2);
}

/// The device label is `graph-` and 64 lowercase hex digits, one per graph.
#[test]
fn a_graphs_device_label_hides_its_id() {
    let label = personal_graph_device_label(GRAPH);
    let digits = label.strip_prefix(PERSONAL_GRAPH_LABEL_PREFIX).unwrap();
    assert_eq!(digits.len(), 64);
    assert!(digits.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)));
    assert!(!label.contains(&hex::encode(GRAPH)));
    assert_ne!(label, personal_graph_device_label([0x78; 32]));
}

/// k: several local device names; a device-scoped carrier projects when any
/// segment is any of them.
#[test]
fn several_local_device_names_scope_carriers() {
    let rule = SyntheticAddressRule {
        prefix: "mere://transfer/".into(),
        facet: "transfer".into(),
        device_scoped: true,
    };
    let base = SyncSelection::default()
        .with_facets(["transfer"])
        .with_synthetic_addresses([rule]);
    let both = base.clone().with_local_devices(["dev-a", "dev-b"]);
    assert!(both.projects_node("mere://transfer/x/dev-b"));
    assert!(both.projects_node("mere://transfer/DEV-A/y"));
    assert!(!both.projects_node("mere://transfer/x/dev-c"));
    assert!(both.projects_node("https://plain.test/"));
    let one = both.clone().with_local_device("dev-c");
    assert!(one.projects_node("mere://transfer/x/dev-c"));
    assert!(!one.projects_node("mere://transfer/x/dev-a"));
    assert!(base.projects_node("mere://transfer/x/anyone"));
}
