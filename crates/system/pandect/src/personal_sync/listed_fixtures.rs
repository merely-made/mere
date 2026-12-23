use std::convert::Infallible;

use identity::Ed25519Keypair;
use insigne::document::Role;
use insigne::document::device::DeviceDocument;
use insigne::document::persona::PersonaDocument;
use insigne::document::root::{RootRecord, SignedRoot};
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

#[derive(Clone, Copy)]
pub(super) struct Seeds {
    pub tag: &'static str,
    pub document: u8,
    pub author: u8,
    pub carrier: u8,
}

pub(super) struct Device {
    pub seeds: Seeds,
    pub master: u8,
    pub persona_document: String,
    pub device_document: String,
}

impl Device {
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

pub(super) fn listed_writer(author: u8, master: u8) -> Writer {
    let held = key(author);
    Writer::elsewhere(public(author), public(master), move |bytes| {
        Ok(held.sign(bytes).to_bytes())
    })
}

pub(super) fn persona_under(
    master: u8,
    created: &str,
    label: &str,
    devices: &[Seeds],
) -> Vec<Device> {
    listed_by(PersonaDocument::new(public(master)), (master, master), created, label, devices)
}

pub(super) fn persona_by_root(
    master: u8,
    root: u8,
    created: &str,
    devices: &[Seeds],
) -> Vec<Device> {
    let record = RootRecord::new(public(master), public(root)).unwrap();
    let record = text(record.sign(created, signer(&key(master))).unwrap());
    let listing = PersonaDocument::under(&SignedRoot::parse(&record).unwrap());
    let label = personal_graph_device_label(GRAPH);
    listed_by(listing, (master, root), created, &label, devices)
}

fn listed_by(
    mut listing: PersonaDocument,
    (master, root): (u8, u8),
    created: &str,
    label: &str,
    devices: &[Seeds],
) -> Vec<Device> {
    for seeds in devices {
        listing = listing
            .with_device(seeds.tag, public(seeds.document))
            .unwrap();
    }
    let persona_document = text(listing.sign(created, signer(&key(root))).unwrap());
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

pub(super) fn replica(device: &Device) -> PersonalGraphReplica<MemoryBackend> {
    PersonalGraphReplica::for_writer(
        MemoryBackend::new(),
        GRAPH,
        device.writer(),
        SyncRoster::new([public(device.master)]),
        selection(),
    )
}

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

pub(super) fn code(error: &ProcessError) -> &'static str {
    match error {
        ProcessError::Rejected(reject) => reject.code,
        other => panic!("expected a refusal, got {other}"),
    }
}
