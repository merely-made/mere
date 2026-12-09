// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Test personas for listed writers: signed persona and device documents
//! from fixed seeds, as Distillery's mesh builds them.

use std::convert::Infallible;

use identity::Ed25519Keypair;
use insigne::document::Role;
use insigne::document::device::DeviceDocument;
use insigne::document::persona::PersonaDocument;
use muniment::MemoryBackend;
use stickleback::Writer;

use super::*;

pub(super) const GRAPH: [u8; 32] = [0x77; 32];
pub(super) const CREATED: &str = "2026-12-08T00:00:00Z";
pub(super) const LATER: &str = "2026-12-09T00:00:00Z";
pub(super) const LATEST: &str = "2026-12-10T00:00:00Z";
pub(super) const TAG_A: &str = "aaaaaaaaaaaaaaaa";
pub(super) const TAG_B: &str = "bbbbbbbbbbbbbbbb";

pub(super) fn key(seed: u8) -> Ed25519Keypair {
    Ed25519Keypair::from_seed([seed; 32])
}

pub(super) fn public(seed: u8) -> [u8; 32] {
    key(seed).public_key().to_bytes()
}

fn signer(key: &Ed25519Keypair) -> impl FnOnce(&[u8; 64]) -> Result<[u8; 64], Infallible> + '_ {
    |hash_data| Ok(key.sign(hash_data).to_bytes())
}

fn text(object: serde_json::Map<String, serde_json::Value>) -> String {
    serde_json::Value::Object(object).to_string()
}

/// One device of a test persona, by seeds.
#[derive(Clone, Copy)]
pub(super) struct Seeds {
    pub tag: &'static str,
    /// Signs the device document.
    pub document: u8,
    pub author: u8,
    pub carrier: u8,
}

/// The device a persona's document lists, with both signed texts.
pub(super) struct Device {
    pub seeds: Seeds,
    pub master: u8,
    pub persona_document: String,
    pub device_document: String,
}

impl Device {
    /// The author naming the persona, signing in process.
    pub fn writer(&self) -> Writer {
        listed_writer(self.seeds.author, self.master)
    }

    pub fn author(&self) -> [u8; 32] {
        public(self.seeds.author)
    }

    pub fn carrier(&self) -> [u8; 32] {
        public(self.seeds.carrier)
    }

    pub fn event(&self) -> PersonalGraphEvent {
        PersonalGraphEvent::PresentDevice {
            persona_document: self.persona_document.clone(),
            device_document: self.device_document.clone(),
        }
    }
}

/// A writer with key `author` acting for persona `master`.
pub(super) fn listed_writer(author: u8, master: u8) -> Writer {
    let held = key(author);
    Writer::elsewhere(public(author), public(master), move |bytes| {
        Ok(held.sign(bytes).to_bytes())
    })
}

/// Persona `master` listing `devices`, each listing its author and carrier
/// key under `label`, all signed at `created`.
pub(super) fn persona_under(
    master: u8,
    created: &str,
    label: &str,
    devices: &[Seeds],
) -> Vec<Device> {
    let mut listing = PersonaDocument::new(public(master));
    for seeds in devices {
        listing = listing
            .with_device(seeds.tag, public(seeds.document))
            .unwrap();
    }
    let persona_document = text(listing.sign(created, signer(&key(master))).unwrap());
    devices
        .iter()
        .map(|seeds| {
            let device = DeviceDocument::new(&listing, seeds.tag)
                .unwrap()
                .with_key(Role::Author, label, public(seeds.author))
                .unwrap()
                .with_key(Role::Carrier, label, public(seeds.carrier))
                .unwrap()
                .sign(created, signer(&key(seeds.document)))
                .unwrap();
            Device {
                seeds: *seeds,
                master,
                persona_document: persona_document.clone(),
                device_document: text(device),
            }
        })
        .collect()
}

/// As [`persona_under`], under [`GRAPH`]'s label.
pub(super) fn persona(master: u8, created: &str, devices: &[Seeds]) -> Vec<Device> {
    persona_under(master, created, &personal_graph_device_label(GRAPH), devices)
}

pub(super) const DEVICE_A: Seeds = Seeds {
    tag: TAG_A,
    document: 2,
    author: 10,
    carrier: 11,
};

pub(super) const DEVICE_B: Seeds = Seeds {
    tag: TAG_B,
    document: 3,
    author: 20,
    carrier: 21,
};

pub(super) fn selection() -> SyncSelection {
    SyncSelection::default()
        .with_facets(["graphshell.test/v1"])
        .with_access_records(true)
        .with_saved_scenes(true)
        .with_handler_preferences(true)
        .with_blob_availability(true)
}

/// A replica for `device`, admitting persona `master`.
pub(super) fn replica(device: &Device) -> PersonalGraphReplica<MemoryBackend> {
    PersonalGraphReplica::for_writer(
        MemoryBackend::new(),
        GRAPH,
        device.writer(),
        SyncRoster::new([public(device.master)]),
        selection(),
    )
}

/// A replica that only reads, admitting persona `master`.
pub(super) fn observer(master: u8) -> PersonalGraphReplica<MemoryBackend> {
    PersonalGraphReplica::new(
        MemoryBackend::new(),
        GRAPH,
        [0x5f; 32],
        SyncRoster::new([public(master)]),
        selection(),
    )
}

pub(super) fn add_node(id: u128, address: &str) -> PersonalGraphEvent {
    PersonalGraphEvent::AddNode {
        id: Uuid::from_u128(id),
        address: address.into(),
        title: address.into(),
    }
}

pub(super) fn keyring() -> Arc<DataKeyring> {
    let mut keyring = DataKeyring::new();
    keyring.rotate_random().expect("a fresh secret");
    Arc::new(keyring)
}

pub(super) fn plain_record(events: Vec<PersonalGraphEvent>) -> PersonalGraphRecord {
    PersonalGraphRecord {
        events,
        parents: Vec::new(),
        writer_attestation: None,
    }
}

/// An operation by `writer` with `extensions` as given, over `body`.
pub(super) fn signed(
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

pub(super) fn sealed_body(keyring: &DataKeyring, record: &PersonalGraphRecord) -> Vec<u8> {
    let envelope = keyring
        .seal_random(&encode_cbor(record).unwrap())
        .unwrap();
    encode_cbor(&envelope).unwrap()
}

pub(super) fn listed_ext(master: u8) -> PersonalGraphExt {
    PersonalGraphExt {
        graph: GRAPH,
        persona: Some(public(master)),
        ..PersonalGraphExt::default()
    }
}

/// The refusal code of an accept, or of a write that accepted.
pub(super) fn code(error: &ProcessError) -> &'static str {
    match error {
        ProcessError::Rejected(reject) => reject.code,
        other => panic!("expected a refusal, got {other}"),
    }
}
