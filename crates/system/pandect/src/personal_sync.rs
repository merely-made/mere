use insigne::CheckFault;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use eidetic::PrivacyClass;
use identity::{Ed25519Keypair, IdentityError, IdentityProvider};
use insigne::DerivedKeyAttestation;
use mere::model::author::Author;
use mere::model::{AssertionBasis, RelationSelector};
use mere::profile::core::{self as core_pack, ids};
use mere::session::SessionGraph;
use muniment::Backend;
use p2panda_core::cbor::{decode_cbor_strict, encode_cbor};
#[cfg(test)]
use p2panda_core::SigningKey;
use p2panda_core::{Body, Hash, Header, Operation, Topic, VerifyingKey};
use p2panda_store::topics::TopicStore;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use stickleback::{
    Admission, CausalEntry, CausalError, CausalIndex, CausalLimits, DataKeyring, GroupCiphertext,
    GroupPrekeyBundle, GroupSessionDispatch, MunimentStore, OperationPolicy, OperationProcessor,
    PendingCausalOperation, ProcessError, Reject, SigningRefusal, StoreTarget, Writer,
    author_head, causal_projection, observed_frontier, stable_writer_subject,
    validate_causal_metadata,
};
use uuid::Uuid;

#[path = "personal_sync/assertions.rs"]
mod assertions;
#[path = "personal_sync/authoring.rs"]
mod authoring;
#[path = "personal_sync/door.rs"]
mod door;
#[path = "personal_sync/drops.rs"]
mod drops;
#[path = "personal_sync/listed.rs"]
mod listed;
#[path = "personal_sync/permits.rs"]
mod permits;
#[path = "personal_sync/shared_keys.rs"]
mod shared_keys;
#[path = "personal_sync/reading.rs"]
mod reading;
pub use reading::{ReadingMail, ReadingMessage};
#[path = "personal_sync/relation.rs"]
mod relation;
#[path = "personal_sync/writers.rs"]
mod writers;
pub use door::{
    MAX_PERSONAL_GRAPH_PROOF_BYTES, personal_graph_proof, personal_graph_proof_admits,
};
pub use drops::{LeftOut, WRITER_DROPPED};
pub use listed::{
    MAX_PRESENTED_TEXT_BYTES, PERSONAL_GRAPH_LABEL_PREFIX, personal_graph_device_label,
};
pub use permits::GraphPermits;
pub use shared_keys::MAX_SHARED_KEY_COPY_BYTES;
pub use relation::RelationClaim;
pub use writers::{GraphWriters, graph_writers};

#[cfg(test)]
#[path = "personal_sync/listed_fixtures.rs"]
mod listed_fixtures;
#[cfg(test)]
#[path = "personal_sync/listed_tests.rs"]
mod listed_tests;
#[cfg(test)]
#[path = "personal_sync/drop_tests.rs"]
mod drop_tests;
#[cfg(test)]
#[path = "personal_sync/permit_tests.rs"]
mod permit_tests;
#[cfg(test)]
#[path = "personal_sync/author_tests.rs"]
mod author_tests;
#[cfg(test)]
#[path = "personal_sync/shared_key_tests.rs"]
mod shared_key_tests;

use crate::access::{ACCESS_HISTORY_FACET, AccessHistory, AccessRecord};
use crate::{SAVED_SCENE_FACET_V2, SAVED_SCENE_FACET_V3, SavedSceneV2};

pub const PERSONAL_GRAPH_LOG: u64 = 0;
pub const PERSONAL_GRAPH_LIMITS: CausalLimits = CausalLimits {
    max_parents: 64,
    max_payload_bytes: 1024 * 1024,
};
pub const MAX_EVENTS_PER_OPERATION: usize = 256;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PersonalEncryption {
    #[default]
    Plaintext,
    GroupV1,
}

impl PersonalEncryption {
    pub fn is_plaintext(&self) -> bool {
        matches!(self, Self::Plaintext)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersonalGraphExt {
    pub graph: [u8; 32],
    #[serde(default, skip_serializing_if = "PersonalEncryption::is_plaintext")]
    pub encryption: PersonalEncryption,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parents: Vec<[u8; 32]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub writer_attestation: Option<DerivedKeyAttestation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persona: Option<[u8; 32]>,
}

impl stickleback::NamesPersona for PersonalGraphExt {
    fn persona_key(&self) -> Option<[u8; 32]> {
        self.persona
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PersonalGraphEvent {
    AddNode {
        id: Uuid,
        address: String,
        title: String,
    },
    RemoveNode {
        id: Uuid,
    },
    SetTitle {
        node: Uuid,
        title: String,
    },
    AddTag {
        node: Uuid,
        tag: String,
    },
    RemoveTag {
        node: Uuid,
        tag: String,
    },
    AssertRelation {
        from: Uuid,
        to: Uuid,
        #[serde(flatten)]
        relation: RelationClaim,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        assertion_version: Option<u8>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        statement_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        asserted_at_ms: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        basis: Option<AssertionBasis>,
    },
    RetractRelation {
        from: Uuid,
        to: Uuid,
        selector: RelationSelector,
    },
    RetractAssertion {
        from: Uuid,
        to: Uuid,
        statement_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        withdrawn_at_ms: Option<u64>,
    },
    SetFacet {
        node: Uuid,
        facet: String,
        value: Value,
    },
    RemoveFacet {
        node: Uuid,
        facet: String,
    },
    AppendAccess {
        record: AccessRecord,
    },
    SaveScene {
        node: Uuid,
        scene: SavedSceneV2,
    },
    SetHandlerPreference {
        key: String,
        handler: String,
    },
    ObserveBlobAvailability {
        observation: BlobAvailabilityObservation,
    },
    PublishPrekey {
        bundle: Vec<u8>,
    },
    AdmitReader {
        root: [u8; 32],
        label: String,
    },
    RetireReader {
        root: [u8; 32],
    },
    GroupDispatch {
        dispatch: Vec<u8>,
    },
    PresentDevice {
        persona_document: String,
        device_document: String,
    },
    /// A permission one key gave another over the persona's shared data.
    GivePermit {
        permit: Vec<u8>,
    },
    /// A key the persona's machines share, as the copy custody sealed for the others.
    PassSharedKey {
        copy: Vec<u8>,
    },
    /// A machine's request, its receipt or the signed authority to serve a friend's reads.
    FriendReading {
        mail: ReadingMail,
    },
}

impl PersonalGraphEvent {
    pub fn is_key_agreement(&self) -> bool {
        matches!(
            self,
            Self::PublishPrekey { .. }
                | Self::GroupDispatch { .. }
                | Self::AdmitReader { .. }
                | Self::RetireReader { .. }
        )
    }

    pub fn travels_in_clear(&self) -> bool {
        self.is_key_agreement()
            || matches!(self, Self::PresentDevice { .. } | Self::GivePermit { .. })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlobAvailabilityObservation {
    pub record_id: Uuid,
    pub container_id: Uuid,
    pub blob: [u8; 32],
    pub device: String,
    pub available: bool,
    pub at_ms: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PersonalGraphRecord {
    pub events: Vec<PersonalGraphEvent>,
    #[serde(default)]
    pub parents: Vec<[u8; 32]>,
    #[serde(default)]
    pub writer_attestation: Option<DerivedKeyAttestation>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SyncRoster {
    subjects: BTreeSet<[u8; 32]>,
}

impl SyncRoster {
    pub fn new(subjects: impl IntoIterator<Item = [u8; 32]>) -> Self {
        Self {
            subjects: subjects.into_iter().collect(),
        }
    }

    pub fn admits(&self, subject: &[u8; 32]) -> bool {
        self.subjects.contains(subject)
    }

    pub fn subjects(&self) -> impl Iterator<Item = &[u8; 32]> + '_ {
        self.subjects.iter()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyntheticAddressRule {
    pub prefix: String,
    pub facet: String,
    pub device_scoped: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SyncSelection {
    facets: BTreeSet<String>,
    synthetic: Vec<SyntheticAddressRule>,
    local_devices: Vec<String>,
    pub access_records: bool,
    pub saved_scenes: bool,
    pub handler_preferences: bool,
    pub blob_availability: bool,
}

impl SyncSelection {
    pub fn with_facets(mut self, facets: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.facets = facets.into_iter().map(Into::into).collect();
        self
    }

    pub fn with_access_records(mut self, enabled: bool) -> Self {
        self.access_records = enabled;
        self
    }

    pub fn with_saved_scenes(mut self, enabled: bool) -> Self {
        self.saved_scenes = enabled;
        self
    }

    pub fn with_handler_preferences(mut self, enabled: bool) -> Self {
        self.handler_preferences = enabled;
        self
    }

    pub fn with_blob_availability(mut self, enabled: bool) -> Self {
        self.blob_availability = enabled;
        self
    }

    pub fn with_synthetic_addresses(
        mut self,
        rules: impl IntoIterator<Item = SyntheticAddressRule>,
    ) -> Self {
        self.synthetic = rules.into_iter().collect();
        self
    }

    pub fn with_local_device(mut self, device: impl Into<String>) -> Self {
        self.local_devices = vec![device.into()];
        self
    }

    pub fn with_local_devices(
        mut self,
        devices: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        self.local_devices = devices.into_iter().map(Into::into).collect();
        self
    }

    fn projects(&self, event: &PersonalGraphEvent) -> bool {
        match event {
            PersonalGraphEvent::AddNode { address, .. } => self.projects_node(address),
            PersonalGraphEvent::SetFacet { facet, .. }
            | PersonalGraphEvent::RemoveFacet { facet, .. } => self.facets.contains(facet),
            PersonalGraphEvent::AppendAccess { .. } => self.access_records,
            PersonalGraphEvent::SaveScene { .. } => self.saved_scenes,
            PersonalGraphEvent::SetHandlerPreference { .. } => self.handler_preferences,
            PersonalGraphEvent::ObserveBlobAvailability { .. } => self.blob_availability,
            _ => true,
        }
    }

    fn projects_node(&self, address: &str) -> bool {
        let Some(rule) = self
            .synthetic
            .iter()
            .find(|rule| address.starts_with(&rule.prefix))
        else {
            return true;
        };
        if !self.facets.contains(&rule.facet) {
            return false;
        }
        if !rule.device_scoped || self.local_devices.is_empty() {
            return true;
        }
        address[rule.prefix.len()..].split('/').any(|segment| {
            self.local_devices
                .iter()
                .any(|local| segment.eq_ignore_ascii_case(local))
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncConflict {
    pub target: String,
    pub operations: Vec<[u8; 32]>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WriterReceipt {
    pub operation: [u8; 32],
    pub signer: [u8; 32],
    pub stable_subject: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyAgreementStep {
    pub operation: [u8; 32],
    pub author_root: [u8; 32],
    pub step: KeyAgreementEvent,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyAgreementEvent {
    Prekey(Vec<u8>),
    Dispatch(Vec<u8>),
}

pub struct SyncProjection<G: mere::session::SessionGraph> {
    pub graph: G,
    pub access_records: Vec<AccessRecord>,
    pub scenes: BTreeMap<Uuid, SavedSceneV2>,
    pub handler_preferences: BTreeMap<String, String>,
    pub blob_availability: Vec<BlobAvailabilityObservation>,
    pub available_blobs: BTreeMap<[u8; 32], BTreeSet<String>>,
    pub readers: BTreeMap<[u8; 32], String>,
    pub unreadable: usize,
    pub key_agreement: Vec<KeyAgreementStep>,
    pub pending: Vec<PendingCausalOperation>,
    pub conflicts: Vec<SyncConflict>,
    pub writers: Vec<WriterReceipt>,
    pub graph_writers: GraphWriters,
    pub left_out: Vec<LeftOut>,
    /// Each sealed copy of a shared key that a listed machine passed, once.
    pub shared_keys: Vec<Vec<u8>>,
    pub reading_messages: Vec<ReadingMessage>,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum PersonalGraphWireError {
    #[error("personal graph operation has no body")]
    MissingBody,
    #[error("personal graph operation body is malformed")]
    Malformed,
    #[error("personal graph operation is sealed and this device has no key for the graph")]
    NoKey,
    #[error("personal graph operation could not be unsealed: {0}")]
    Unsealable(String),
    #[error(
        "personal graph operation {operation} is in an old form this build does not read ({form}); it is left as it is"
    )]
    OldForm { operation: String, form: String },
}

#[derive(Debug, thiserror::Error)]
pub enum PersonalGraphError {
    #[error(transparent)]
    Store(#[from] muniment::StoreError),
    #[error(transparent)]
    Wire(#[from] PersonalGraphWireError),
    #[error(transparent)]
    Causal(#[from] CausalError),
    #[error(transparent)]
    Process(#[from] ProcessError),
    #[error("local authoring is blocked by {0} operations with missing causal history")]
    PendingHistory(usize),
    #[error("event is outside this device's selected sync profile: {0}")]
    NotSelected(String),
    #[error("event is categorically excluded from generic graph sync: {0}")]
    Excluded(String),
    #[error("writer is not in this personal graph roster")]
    WriterNotAdmitted,
    #[error("personal graph operation could not be sealed: {0}")]
    Seal(String),
    #[error("this listed writer has not presented its documents in this graph")]
    NotPresented,
    #[error(transparent)]
    Signing(#[from] SigningRefusal),
}

#[derive(Debug, thiserror::Error)]
pub enum PersonalGraphIdentityError {
    #[error(transparent)]
    Identity(#[from] IdentityError),
    #[error("identity provider returned an invalid personal-graph writer attestation: {0}")]
    InvalidAttestation(CheckFault),
    #[error("identity provider attested a different personal-graph writer")]
    WriterMismatch,
}

#[derive(Clone)]
struct PersonalGraphPolicy {
    graph: [u8; 32],
    roster: SyncRoster,
    keyring: Option<Arc<DataKeyring>>,
    openings: listed::Openings,
}

impl OperationPolicy<PersonalGraphExt> for PersonalGraphPolicy {
    type LogId = u64;

    fn admit(
        &self,
        operation: &Operation<PersonalGraphExt>,
    ) -> Result<Admission<Self::LogId>, Reject> {
        if operation.header.extensions.graph != self.graph {
            return Err(Reject::new(
                "wrong-personal-graph",
                "operation addresses another personal graph",
            ));
        }
        let subject = match listed::listed_subject(&self.openings, operation)? {
            Some(master) => Some(master),
            None => header_subject(operation)?,
        };
        let record = match from_operation(operation, self.keyring.as_deref()) {
            Ok(record) => record,
            Err(PersonalGraphWireError::NoKey) => {
                let Some(subject) = subject else {
                    return Err(Reject::new(
                        "unattributable-sealed-operation",
                        "a sealed operation carries no writer attestation in its header, so this                          device cannot tell whether its writer is admitted",
                    ));
                };
                if !self.roster.admits(&subject) {
                    return Err(Reject::new(
                        "personal-graph-writer-not-admitted",
                        "stable writer subject is outside this graph roster",
                    ));
                }
                validate_causal_metadata(
                    operation,
                    &operation.header.extensions.parents,
                    PERSONAL_GRAPH_LIMITS,
                )
                .map_err(|error| {
                    Reject::new("invalid-personal-graph-causality", error.to_string())
                })?;
                return Ok(Admission::keep(StoreTarget::new(
                    Topic::from(self.graph),
                    PERSONAL_GRAPH_LOG,
                )));
            },
            Err(error) => {
                return Err(Reject::new(
                    "invalid-personal-graph-record",
                    error.to_string(),
                ));
            },
        };
        validate_causal_metadata(operation, &record.parents, PERSONAL_GRAPH_LIMITS)
            .map_err(|error| Reject::new("invalid-personal-graph-causality", error.to_string()))?;
        if record.events.is_empty() || record.events.len() > MAX_EVENTS_PER_OPERATION {
            return Err(Reject::new(
                "personal-graph-event-count",
                format!(
                    "operation carries {} events; expected 1..={MAX_EVENTS_PER_OPERATION}",
                    record.events.len()
                ),
            ));
        }
        for event in &record.events {
            validate_event(event)?;
        }
        one_kind_per_operation(&record.events)?;
        if operation.header.extensions.encryption != PersonalEncryption::Plaintext
            && record
                .events
                .iter()
                .any(PersonalGraphEvent::travels_in_clear)
        {
            if !record.events.iter().any(PersonalGraphEvent::is_key_agreement) {
                return Err(Reject::new(
                    "sealed-presentation",
                    "a presentation or a permission travels in the clear; a device with no key reads it",
                ));
            }
            return Err(Reject::new(
                "sealed-key-agreement",
                "key agreement must travel in the clear; sealing it would need the key it carries",
            ));
        }
        let presented = listed::check_record(self.graph, &self.roster, operation, &record)?;
        let subject = match subject.or(presented) {
            Some(subject) => subject,
            None => stable_subject(operation, &record)?,
        };
        if !self.roster.admits(&subject) {
            return Err(Reject::new(
                "personal-graph-writer-not-admitted",
                "stable writer subject is outside this graph roster",
            ));
        }
        Ok(Admission::keep(StoreTarget::new(
            Topic::from(self.graph),
            PERSONAL_GRAPH_LOG,
        )))
    }
}

fn header_subject(operation: &Operation<PersonalGraphExt>) -> Result<Option<[u8; 32]>, Reject> {
    let Some(attestation) = operation.header.extensions.writer_attestation.as_ref() else {
        return Ok(None);
    };
    stable_writer_subject(
        *operation.header.verifying_key.as_bytes(),
        Some(attestation),
        &personal_graph_identity_salt(operation.header.extensions.graph),
    )
    .map(Some)
    .map_err(|error| Reject::new(error.code(), error.to_string()))
}

fn validate_event(event: &PersonalGraphEvent) -> Result<(), Reject> {
    assertions::validate_event(event)?;
    match event {
        PersonalGraphEvent::AddNode { address, .. } if address.trim().is_empty() => Err(
            Reject::new("empty-personal-graph-address", "node address is empty"),
        ),
        PersonalGraphEvent::AddTag { tag, .. } | PersonalGraphEvent::RemoveTag { tag, .. }
            if tag.trim().is_empty() =>
        {
            Err(Reject::new("empty-personal-graph-tag", "tag is empty"))
        },
        PersonalGraphEvent::SetFacet { facet, .. }
        | PersonalGraphEvent::RemoveFacet { facet, .. } => validate_facet_name(facet),
        PersonalGraphEvent::AppendAccess { record }
            if matches!(
                record.privacy,
                PrivacyClass::LocalOnly | PrivacyClass::MootScoped
            ) =>
        {
            Err(Reject::new(
                "access-record-not-portable",
                "access record was not marked for trusted-peer or public portability",
            ))
        },
        PersonalGraphEvent::SetHandlerPreference { key, handler }
            if key.trim().is_empty() || handler.trim().is_empty() =>
        {
            Err(Reject::new(
                "empty-handler-preference",
                "handler preference key and value must be non-empty",
            ))
        },
        PersonalGraphEvent::ObserveBlobAvailability { observation }
            if observation.device.trim().is_empty() =>
        {
            Err(Reject::new(
                "empty-blob-availability-device",
                "blob availability observation must name its source device",
            ))
        },
        PersonalGraphEvent::PublishPrekey { bundle } => GroupPrekeyBundle::from_bytes(bundle)
            .map(|_| ())
            .map_err(|error| Reject::new("invalid-group-prekey", error.to_string())),
        PersonalGraphEvent::GroupDispatch { dispatch } => {
            decode_cbor_strict::<GroupSessionDispatch, _>(dispatch.as_slice())
                .map(|_| ())
                .map_err(|error| Reject::new("invalid-group-dispatch", error.to_string()))
        },
        PersonalGraphEvent::PresentDevice {
            persona_document,
            device_document,
        } => listed::validate_presentation(persona_document, device_document),
        PersonalGraphEvent::GivePermit { permit } => permits::validate(permit),
        PersonalGraphEvent::PassSharedKey { copy } => shared_keys::validate(copy),
        PersonalGraphEvent::FriendReading { mail } => mail.validate(),
        _ => Ok(()),
    }
}

fn one_kind_per_operation(events: &[PersonalGraphEvent]) -> Result<(), Reject> {
    permits::alone(events)?;
    let key = events
        .iter()
        .filter(|event| event.is_key_agreement())
        .count();
    if key == 0 || key == events.len() {
        return Ok(());
    }
    Err(Reject::new(
        "mixed-key-and-content-operation",
        "an operation carries either key agreement or graph content, never both",
    ))
}

fn validate_facet_name(facet: &str) -> Result<(), Reject> {
    let normalized = facet.trim().to_ascii_lowercase();
    if normalized.is_empty() || normalized.len() > 256 {
        return Err(Reject::new(
            "invalid-personal-graph-facet",
            "facet id is empty or too long",
        ));
    }
    if facet == ACCESS_HISTORY_FACET
        || facet == SAVED_SCENE_FACET_V3
        || facet == SAVED_SCENE_FACET_V2
    {
        return Err(Reject::new(
            "reserved-personal-graph-facet",
            "facet has a dedicated append or scene event",
        ));
    }
    const SECRET_MARKERS: &[&str] = &[
        "credential",
        "decrypted",
        "private-epoch",
        "private_key",
        "private-key",
        "seed",
        "vault-root",
        "vault_root",
    ];
    if SECRET_MARKERS
        .iter()
        .any(|marker| normalized.contains(marker))
    {
        return Err(Reject::new(
            "secret-bearing-facet",
            "credential and secret-bearing facets cannot use generic graph sync",
        ));
    }
    Ok(())
}

pub fn personal_graph_identity_salt(graph: [u8; 32]) -> Vec<u8> {
    let mut salt = Vec::with_capacity(64);
    salt.extend_from_slice(b"graphshell.personal-graph.writer.v1/");
    salt.extend_from_slice(&graph);
    salt
}

fn stable_subject(
    operation: &Operation<PersonalGraphExt>,
    record: &PersonalGraphRecord,
) -> Result<[u8; 32], Reject> {
    if let Some(persona) = operation.header.extensions.persona {
        return Ok(persona);
    }
    stable_writer_subject(
        *operation.header.verifying_key.as_bytes(),
        record.writer_attestation.as_ref(),
        &personal_graph_identity_salt(operation.header.extensions.graph),
    )
    .map_err(|error| Reject::new(error.code(), error.to_string()))
}

pub fn from_operation(
    operation: &Operation<PersonalGraphExt>,
    keyring: Option<&DataKeyring>,
) -> Result<PersonalGraphRecord, PersonalGraphWireError> {
    let body = operation
        .body
        .as_ref()
        .ok_or(PersonalGraphWireError::MissingBody)?;
    let bytes = body.to_bytes();
    let record = |bytes: &[u8]| {
        decode_cbor_strict(bytes).map_err(|error| {
            match mere::model::old_form::form_in(&error.to_string()) {
                Some(form) => PersonalGraphWireError::OldForm {
                    operation: hex32(operation.hash.as_bytes()),
                    form: form.to_owned(),
                },
                None => PersonalGraphWireError::Malformed,
            }
        })
    };
    match operation.header.extensions.encryption {
        PersonalEncryption::Plaintext => record(bytes.as_slice()),
        PersonalEncryption::GroupV1 => {
            let keyring = keyring.ok_or(PersonalGraphWireError::NoKey)?;
            let envelope: GroupCiphertext = decode_cbor_strict(bytes.as_slice())
                .map_err(|_| PersonalGraphWireError::Malformed)?;
            let plaintext = keyring
                .open(&envelope)
                .map_err(|error| PersonalGraphWireError::Unsealable(error.to_string()))?;
            record(plaintext.as_slice())
        },
    }
}

fn to_operation(
    writer: &Writer,
    graph: [u8; 32],
    record: &PersonalGraphRecord,
    seq_num: u32,
    backlink: Option<[u8; 32]>,
    keyring: Option<&DataKeyring>,
) -> Result<Operation<PersonalGraphExt>, PersonalGraphError> {
    let record_bytes = encode_cbor(record).expect("a personal graph record always CBOR-encodes");
    let carries_keys = record
        .events
        .iter()
        .any(PersonalGraphEvent::travels_in_clear);
    let (body_bytes, encryption) = match keyring.filter(|_| !carries_keys) {
        Some(keyring) => {
            let envelope = keyring
                .seal_random(&record_bytes)
                .map_err(|error| PersonalGraphError::Seal(error.to_string()))?;
            let sealed = encode_cbor(&envelope)
                .map_err(|error| PersonalGraphError::Seal(error.to_string()))?;
            (sealed, PersonalEncryption::GroupV1)
        },
        None => (record_bytes, PersonalEncryption::Plaintext),
    };
    let body = Body::from_bytes(&body_bytes);
    let builder = Header::builder()
        .body(&body_bytes)
        .seq_num(seq_num)
        .backlink(backlink.map(Hash::from));
    let header = writer.header(
        builder,
        PersonalGraphExt {
            graph,
            encryption,
            parents: record.parents.clone(),
            writer_attestation: record.writer_attestation.clone(),
            persona: writer.persona(),
        },
    )?;
    let hash = header.hash();
    Ok(Operation {
        hash,
        header,
        body: Some(body),
    })
}

#[derive(Clone)]
struct StoredRecord {
    operation: Operation<PersonalGraphExt>,
    record: PersonalGraphRecord,
    log_id: u64,
}

async fn load_records<B: Backend + Clone + Send + Sync + 'static>(
    store: &MunimentStore<B, PersonalGraphExt>,
    graph: [u8; 32],
    keyring: Option<&Arc<DataKeyring>>,
) -> Result<(Vec<StoredRecord>, usize), PersonalGraphError> {
    let by_author: BTreeMap<VerifyingKey, Vec<u64>> =
        TopicStore::<Topic, VerifyingKey, u64>::resolve(store, &Topic::from(graph)).await?;
    let mut records = Vec::new();
    let mut unreadable = 0usize;
    for (author, mut logs) in by_author {
        logs.sort_unstable();
        logs.dedup();
        for log_id in logs {
            let entries = store
                .get_log_entries(&author, &log_id, None, None)
                .await?
                .unwrap_or_default();
            for (operation, _) in entries {
                match from_operation(&operation, keyring.map(Arc::as_ref)) {
                    Ok(record) => records.push(StoredRecord {
                        operation,
                        record,
                        log_id,
                    }),
                    Err(PersonalGraphWireError::NoKey) => unreadable += 1,
                    Err(error) => return Err(error.into()),
                }
            }
        }
    }
    Ok((records, unreadable))
}

fn causal_entries(records: &[StoredRecord]) -> Vec<CausalEntry<u64>> {
    records
        .iter()
        .map(|record| {
            CausalEntry::from_operation(
                &record.operation,
                record.log_id,
                record.record.parents.clone(),
            )
        })
        .collect()
}

pub async fn accept_into<B: Backend + Clone + Send + Sync + 'static>(
    store: &MunimentStore<B, PersonalGraphExt>,
    graph: [u8; 32],
    roster: &SyncRoster,
    keyring: Option<&Arc<DataKeyring>>,
    operation: &Operation<PersonalGraphExt>,
) -> Result<bool, ProcessError> {
    let openings = listed::opening_of(store, graph, roster, operation).await?;
    let processor = OperationProcessor::new(
        store.clone(),
        PersonalGraphPolicy {
            graph,
            roster: roster.clone(),
            keyring: keyring.map(Arc::clone),
            openings,
        },
    );
    processor.preflight(operation)?;
    if let Ok(record) = from_operation(operation, keyring.map(Arc::as_ref)) {
        let (records, _) = load_records(store, graph, keyring)
            .await
            .map_err(|error| Reject::new("assertion-history-unavailable", error.to_string()))?;
        let mut ids = assertions::IdentityIndex::default();
        let entries = causal_entries(&records);
        let entries_by_hash = causal_entry_index(&entries);
        let causal = causal_projection(&entries)
            .map_err(|error| Reject::new("assertion-history-unavailable", error.to_string()))?;
        for &index in &causal.order {
            let stored = &records[index];
            observe_assertion_ids(
                &mut ids,
                &stored.operation,
                &stored.record,
                &entries_by_hash,
            )
            .map_err(|error| Reject::new("conflicting-assertion-id", error.to_string()))?;
        }
        observe_assertion_ids(&mut ids, operation, &record, &entries_by_hash)
            .map_err(|error| Reject::new("conflicting-assertion-id", error.to_string()))?;
    }
    Ok(processor.process(operation).await?.inserted())
}

fn observe_assertion_ids(
    ids: &mut assertions::IdentityIndex,
    operation: &Operation<PersonalGraphExt>,
    record: &PersonalGraphRecord,
    entries_by_hash: &BTreeMap<[u8; 32], &CausalEntry<u64>>,
) -> Result<(), PersonalGraphError> {
    let subject = stable_subject(operation, record)
        .map_err(|error| PersonalGraphError::Excluded(error.to_string()))?;
    let asserter = Author::person(hex32(&subject)).asserter_iri();
    let operation_hash = *operation.hash.as_bytes();
    let has_retraction = record
        .events
        .iter()
        .any(|event| matches!(event, PersonalGraphEvent::RetractAssertion { .. }));
    let causally_known = if has_retraction {
        causal_known_operations(
            entries_by_hash,
            operation_hash,
            record.parents.iter().copied().chain(
                operation
                    .header
                    .backlink
                    .as_ref()
                    .map(|hash| *hash.as_bytes()),
            ),
        )
    } else {
        std::collections::HashSet::new()
    };
    for (index, event) in record.events.iter().enumerate() {
        let fallback = format!(
            "urn:mere:statement:personal:{}:{index}",
            hex32(operation.hash.as_bytes())
        );
        ids.observe(event, &asserter, &fallback, operation_hash, &causally_known)?;
    }
    Ok(())
}

fn causal_known_operations(
    by_hash: &BTreeMap<[u8; 32], &CausalEntry<u64>>,
    operation: [u8; 32],
    direct: impl IntoIterator<Item = [u8; 32]>,
) -> std::collections::HashSet<[u8; 32]> {
    let mut known = std::collections::HashSet::from([operation]);
    let mut pending = direct.into_iter().collect::<Vec<_>>();
    while let Some(hash) = pending.pop() {
        if !known.insert(hash) {
            continue;
        }
        if let Some(entry) = by_hash.get(&hash) {
            pending.extend(entry.parents.iter().copied());
            pending.extend(entry.backlink);
        }
    }
    known
}

fn causal_entry_index(entries: &[CausalEntry<u64>]) -> BTreeMap<[u8; 32], &CausalEntry<u64>> {
    entries
        .iter()
        .map(|entry| (entry.operation, entry))
        .collect()
}

pub struct PersonalGraphReplica<B: Backend + Clone + Send + Sync + 'static> {
    store: MunimentStore<B, PersonalGraphExt>,
    graph: [u8; 32],
    writer: Writer,
    writer_attestation: Option<DerivedKeyAttestation>,
    roster: SyncRoster,
    selection: SyncSelection,
    keyring: Option<Arc<DataKeyring>>,
}

impl<B: Backend + Clone + Send + Sync + 'static> PersonalGraphReplica<B> {
    pub fn new(
        backend: B,
        graph: [u8; 32],
        signing_seed: [u8; 32],
        roster: SyncRoster,
        selection: SyncSelection,
    ) -> Self {
        let writer = Writer::in_process(&Ed25519Keypair::from_seed(signing_seed));
        Self::for_writer(backend, graph, writer, roster, selection)
    }

    pub fn for_writer(
        backend: B,
        graph: [u8; 32],
        writer: Writer,
        roster: SyncRoster,
        selection: SyncSelection,
    ) -> Self {
        Self {
            store: MunimentStore::new(backend),
            graph,
            writer,
            writer_attestation: None,
            roster,
            selection,
            keyring: None,
        }
    }

    pub fn set_keyring(&mut self, keyring: Arc<DataKeyring>) {
        self.keyring = Some(keyring);
    }

    pub fn seals(&self) -> bool {
        self.keyring.is_some()
    }

    pub fn set_roster(&mut self, roster: SyncRoster) {
        self.roster = roster;
    }

    pub fn for_identity(
        backend: B,
        graph: [u8; 32],
        identity: Arc<dyn IdentityProvider>,
        roster: SyncRoster,
        selection: SyncSelection,
    ) -> Result<Self, PersonalGraphIdentityError> {
        let salt = personal_graph_identity_salt(graph);
        let attestation = identity.attest_derived_key(&salt)?;
        let writer = Writer::derived(identity, &salt)?;
        let checked = attestation
            .check(&salt)
            .map_err(PersonalGraphIdentityError::InvalidAttestation)?;
        if *checked.derived() != writer.public_key() {
            return Err(PersonalGraphIdentityError::WriterMismatch);
        }
        Ok(Self {
            store: MunimentStore::new(backend),
            graph,
            writer,
            writer_attestation: Some(attestation),
            roster,
            selection,
            keyring: None,
        })
    }

    pub fn sync_store(&self) -> MunimentStore<B, PersonalGraphExt> {
        self.store.clone()
    }

    pub fn roster(&self) -> &SyncRoster {
        &self.roster
    }

    pub fn serves_blob_availability(&self) -> bool {
        self.selection.blob_availability
    }

    pub async fn author(
        &mut self,
        mut events: Vec<PersonalGraphEvent>,
    ) -> Result<Operation<PersonalGraphExt>, PersonalGraphError> {
        if events.is_empty() || events.len() > MAX_EVENTS_PER_OPERATION {
            return Err(PersonalGraphError::Excluded(format!(
                "expected 1..={MAX_EVENTS_PER_OPERATION} events"
            )));
        }
        for event in &mut events {
            if matches!(
                event,
                PersonalGraphEvent::RetractRelation { selector, .. } if names_semantic(selector)
            ) {
                return Err(PersonalGraphError::Excluded(
                    "new semantic retractions must name an assertion id".into(),
                ));
            }
            assertions::prepare_event(event);
            validate_event(event)
                .map_err(|error| PersonalGraphError::Excluded(error.to_string()))?;
            if !self.selection.projects(event) {
                return Err(PersonalGraphError::NotSelected(event_target(event)));
            }
        }
        if self.writer.persona().is_some() && !self.has_presented().await? {
            return Err(PersonalGraphError::NotPresented);
        }
        self.write(events).await
    }

    pub async fn accept(
        &self,
        operation: &Operation<PersonalGraphExt>,
    ) -> Result<bool, ProcessError> {
        accept_into(
            &self.store,
            self.graph,
            &self.roster,
            self.keyring.as_ref(),
            operation,
        )
        .await
    }

    pub async fn projection_with<G: SessionGraph, F: PersonalFold<G> + ?Sized>(
        &self,
        fold: &F,
    ) -> Result<SyncProjection<G>, PersonalGraphError> {
        materialize_with(
            &self.store,
            self.graph,
            &self.roster,
            self.keyring.as_ref(),
            &self.selection,
            fold,
        )
        .await
    }
}

pub async fn key_agreement<B: Backend + Clone + Send + Sync + 'static>(
    store: &MunimentStore<B, PersonalGraphExt>,
    graph: [u8; 32],
) -> Result<Vec<KeyAgreementStep>, PersonalGraphError> {
    let (records, left_out) = drops::keyless(store, graph).await?;
    let mut steps = Vec::new();
    for (index, stored) in records.iter().enumerate() {
        if left_out.contains_key(&index) {
            continue;
        }
        let (operation, record) = (&stored.operation, &stored.record);
        let Ok(subject) = stable_subject(operation, record) else {
            continue;
        };
        for event in &record.events {
            let step = match event {
                PersonalGraphEvent::PublishPrekey { bundle } => {
                    KeyAgreementEvent::Prekey(bundle.clone())
                },
                PersonalGraphEvent::GroupDispatch { dispatch } => {
                    KeyAgreementEvent::Dispatch(dispatch.clone())
                },
                _ => continue,
            };
            steps.push((
                operation.header.seq_num,
                KeyAgreementStep {
                    operation: *operation.hash.as_bytes(),
                    author_root: subject,
                    step,
                },
            ));
        }
    }
    steps.sort_by(|left, right| {
        left.0
            .cmp(&right.0)
            .then_with(|| left.1.operation.cmp(&right.1.operation))
    });
    Ok(steps.into_iter().map(|(_, step)| step).collect())
}

pub async fn materialize_with<B, G, F>(
    store: &MunimentStore<B, PersonalGraphExt>,
    graph_id: [u8; 32],
    roster: &SyncRoster,
    keyring: Option<&Arc<DataKeyring>>,
    selection: &SyncSelection,
    fold: &F,
) -> Result<SyncProjection<G>, PersonalGraphError>
where
    B: Backend + Clone + Send + Sync + 'static,
    G: SessionGraph,
    F: PersonalFold<G> + ?Sized,
{
    let (records, unreadable) = load_records(store, graph_id, keyring).await?;
    let entries = causal_entries(&records);
    let entries_by_hash = causal_entry_index(&entries);
    let causal = causal_projection(&entries)?;
    let policy = PersonalGraphPolicy {
        graph: graph_id,
        roster: roster.clone(),
        keyring: keyring.map(Arc::clone),
        openings: listed::openings(graph_id, roster, &records),
    };
    let processor = OperationProcessor::new(store.clone(), policy);
    let refused = drops::refused(&records, &causal.order, |operation| {
        processor.preflight(operation).map(|_| ())
    })?;
    let checked: Vec<usize> = causal
        .order
        .iter()
        .copied()
        .filter(|index| !refused.contains_key(index))
        .collect();
    let graph_writers = GraphWriters::from_presentations(
        graph_id,
        records
            .iter()
            .enumerate()
            .filter(|(index, _)| !refused.contains_key(index))
            .map(|(_, stored)| (&stored.operation, &stored.record)),
    );
    let mut left_out = drops::left_out(graph_id, &records, &checked, &entries_by_hash);
    left_out.extend(refused);
    let order: Vec<usize> = causal
        .order
        .iter()
        .copied()
        .filter(|index| !left_out.contains_key(index))
        .collect();
    let conflicts = collect_conflicts(&records, &entries, &order, selection);
    let mut graph = G::default();
    let mut access = BTreeMap::<Uuid, AccessRecord>::new();
    let mut scenes = BTreeMap::new();
    let mut handlers = BTreeMap::new();
    let mut blob_availability = BTreeMap::<Uuid, BlobAvailabilityObservation>::new();
    let mut writers = Vec::new();
    let mut key_agreement = Vec::new();
    let mut assertion_ids = assertions::IdentityIndex::default();
    let mut shared_keys = Vec::new();
    let mut reading_messages = Vec::new();

    for &index in &causal.order {
        let stored = &records[index];
        if left_out.contains_key(&index) {
            continue;
        }
        let subject = stable_subject(&stored.operation, &stored.record)
            .map_err(|error| PersonalGraphError::Excluded(error.to_string()))?;
        let asserter_iri = Author::person(hex32(&subject)).asserter_iri();
        writers.push(WriterReceipt {
            operation: *stored.operation.hash.as_bytes(),
            signer: *stored.operation.header.verifying_key.as_bytes(),
            stable_subject: subject,
        });
        let has_retraction = stored
            .record
            .events
            .iter()
            .any(|event| matches!(event, PersonalGraphEvent::RetractAssertion { .. }));
        let causally_known = if has_retraction {
            causal_known_operations(
                &entries_by_hash,
                *stored.operation.hash.as_bytes(),
                stored.record.parents.iter().copied().chain(
                    stored
                        .operation
                        .header
                        .backlink
                        .as_ref()
                        .map(|hash| *hash.as_bytes()),
                ),
            )
        } else {
            std::collections::HashSet::new()
        };
        for (event_index, event) in stored.record.events.iter().enumerate() {
            let fallback_id = format!(
                "urn:mere:statement:personal:{}:{event_index}",
                hex32(stored.operation.hash.as_bytes()),
            );
            assertion_ids.observe(
                event,
                &asserter_iri,
                &fallback_id,
                *stored.operation.hash.as_bytes(),
                &causally_known,
            )?;
            match event {
                PersonalGraphEvent::PublishPrekey { bundle } => {
                    key_agreement.push(KeyAgreementStep {
                        operation: *stored.operation.hash.as_bytes(),
                        author_root: subject,
                        step: KeyAgreementEvent::Prekey(bundle.clone()),
                    });
                    continue;
                },
                PersonalGraphEvent::GroupDispatch { dispatch } => {
                    key_agreement.push(KeyAgreementStep {
                        operation: *stored.operation.hash.as_bytes(),
                        author_root: subject,
                        step: KeyAgreementEvent::Dispatch(dispatch.clone()),
                    });
                    continue;
                },
                PersonalGraphEvent::PassSharedKey { copy } => {
                    shared_keys::keep(&mut shared_keys, copy);
                    continue;
                },
                PersonalGraphEvent::FriendReading { mail } => {
                    reading_messages.push(ReadingMessage {
                        writer: *stored.operation.header.verifying_key.as_bytes(),
                        mail: mail.clone(),
                    });
                    continue;
                },
                _ => {},
            }
            if selection.projects(event) {
                apply_event(
                    fold,
                    &mut graph,
                    &mut access,
                    &mut scenes,
                    &mut handlers,
                    &mut blob_availability,
                    &asserter_iri,
                    &fallback_id,
                    event,
                )?;
            }
        }
    }

    let mut access_records: Vec<_> = access.into_values().collect();
    access_records.sort_by_key(|record| (record.at_ms, record.device.clone(), record.record_id));
    if selection.access_records {
        let mut by_node = BTreeMap::<Uuid, Vec<AccessRecord>>::new();
        for record in &access_records {
            by_node
                .entry(record.container_id)
                .or_default()
                .push(record.clone());
        }
        for (node, records) in by_node {
            fold.set_access_history(&mut graph, node, AccessHistory { records });
        }
    }

    let mut blob_availability = blob_availability.into_values().collect::<Vec<_>>();
    blob_availability.sort_by_key(|observation| {
        (
            observation.at_ms,
            observation.device.clone(),
            observation.record_id,
        )
    });
    let mut latest = BTreeMap::<([u8; 32], String), &BlobAvailabilityObservation>::new();
    for observation in &blob_availability {
        let key = (observation.blob, observation.device.clone());
        let replace = latest.get(&key).is_none_or(|current| {
            (observation.at_ms, observation.record_id) > (current.at_ms, current.record_id)
        });
        if replace {
            latest.insert(key, observation);
        }
    }
    let mut available_blobs = BTreeMap::<[u8; 32], BTreeSet<String>>::new();
    for ((blob, device), observation) in latest {
        if observation.available {
            available_blobs.entry(blob).or_default().insert(device);
        }
    }

    Ok(SyncProjection {
        graph,
        access_records,
        scenes,
        handler_preferences: handlers,
        blob_availability,
        available_blobs,
        readers: fold_readers(&records, &order),
        unreadable,
        key_agreement,
        pending: causal.pending,
        conflicts,
        writers,
        graph_writers,
        left_out: drops::by_operation(left_out),
        shared_keys,
        reading_messages,
    })
}

pub trait PersonalFold<G: SessionGraph> {
    fn apply(
        &self,
        graph: &mut G,
        asserter_iri: &str,
        fallback_id: &str,
        event: &PersonalGraphEvent,
    ) -> Result<(), PersonalGraphError>;

    fn set_access_history(&self, graph: &mut G, node: Uuid, history: AccessHistory);
}

#[allow(clippy::too_many_arguments)]
fn apply_event<G: SessionGraph, F: PersonalFold<G> + ?Sized>(
    fold: &F,
    graph: &mut G,
    access: &mut BTreeMap<Uuid, AccessRecord>,
    scenes: &mut BTreeMap<Uuid, SavedSceneV2>,
    handlers: &mut BTreeMap<String, String>,
    blob_availability: &mut BTreeMap<Uuid, BlobAvailabilityObservation>,
    asserter_iri: &str,
    fallback_id: &str,
    event: &PersonalGraphEvent,
) -> Result<(), PersonalGraphError> {
    match event {
        PersonalGraphEvent::AppendAccess { record } => {
            access
                .entry(record.record_id)
                .or_insert_with(|| record.clone());
        },
        PersonalGraphEvent::SaveScene { node, scene } => {
            scenes.insert(*node, scene.clone());
            fold.apply(graph, asserter_iri, fallback_id, event)?;
        },
        PersonalGraphEvent::SetHandlerPreference { key, handler } => {
            handlers.insert(key.clone(), handler.clone());
        },
        PersonalGraphEvent::ObserveBlobAvailability { observation } => {
            blob_availability
                .entry(observation.record_id)
                .or_insert_with(|| observation.clone());
        },
        PersonalGraphEvent::PublishPrekey { .. }
        | PersonalGraphEvent::GroupDispatch { .. }
        | PersonalGraphEvent::AdmitReader { .. }
        | PersonalGraphEvent::RetireReader { .. }
        | PersonalGraphEvent::PresentDevice { .. }
        | PersonalGraphEvent::GivePermit { .. }
        | PersonalGraphEvent::PassSharedKey { .. }
        | PersonalGraphEvent::FriendReading { .. } => {},
        _ => fold.apply(graph, asserter_iri, fallback_id, event)?,
    }
    Ok(())
}

fn fold_readers(records: &[StoredRecord], order: &[usize]) -> BTreeMap<[u8; 32], String> {
    let mut readers: BTreeMap<[u8; 32], String> = BTreeMap::new();
    for &index in order {
        let stored = &records[index];
        let Ok(author) = stable_subject(&stored.operation, &stored.record) else {
            continue;
        };
        for event in &stored.record.events {
            match event {
                PersonalGraphEvent::AdmitReader { root, label } => {
                    if readers.is_empty() {
                        readers.insert(author, String::new());
                    }
                    if readers.contains_key(&author) {
                        readers.insert(*root, label.clone());
                    }
                },
                PersonalGraphEvent::RetireReader { root } => {
                    if readers.contains_key(&author) && readers.len() > 1 {
                        readers.remove(root);
                    }
                },
                _ => {},
            }
        }
    }
    readers
}

fn collect_conflicts(
    records: &[StoredRecord],
    entries: &[CausalEntry<u64>],
    order: &[usize],
    selection: &SyncSelection,
) -> Vec<SyncConflict> {
    let effective: BTreeSet<_> = order.iter().copied().collect();
    let mut conflicts = BTreeMap::<String, BTreeSet<[u8; 32]>>::new();
    let causal = CausalIndex::new(entries);
    let targets: Vec<Vec<Option<String>>> = records
        .iter()
        .map(|record| {
            record
                .record
                .events
                .iter()
                .map(|event| selection.projects(event).then(|| event_target(event)))
                .collect()
        })
        .collect();
    for left in 0..records.len() {
        if !effective.contains(&left) {
            continue;
        }
        for right in (left + 1)..records.len() {
            if !effective.contains(&right)
                || causal.happens_before(entries[left].operation, entries[right].operation)
                || causal.happens_before(entries[right].operation, entries[left].operation)
            {
                continue;
            }
            for (left_index, left_event) in records[left].record.events.iter().enumerate() {
                let Some(left_target) = targets[left][left_index].as_ref() else {
                    continue;
                };
                for (right_index, right_event) in records[right].record.events.iter().enumerate() {
                    let Some(right_target) = targets[right][right_index].as_ref() else {
                        continue;
                    };
                    if left_event == right_event || left_target != right_target {
                        continue;
                    }
                    conflicts.entry(left_target.clone()).or_default().extend([
                        *records[left].operation.hash.as_bytes(),
                        *records[right].operation.hash.as_bytes(),
                    ]);
                }
            }
        }
    }
    conflicts
        .into_iter()
        .map(|(target, operations)| SyncConflict {
            target,
            operations: operations.into_iter().collect(),
        })
        .collect()
}

fn event_target(event: &PersonalGraphEvent) -> String {
    match event {
        PersonalGraphEvent::AddNode { id, .. } | PersonalGraphEvent::RemoveNode { id } => {
            format!("node/{id}")
        },
        PersonalGraphEvent::SetTitle { node, .. } => format!("node/{node}/title"),
        PersonalGraphEvent::AddTag { node, tag } | PersonalGraphEvent::RemoveTag { node, tag } => {
            format!("node/{node}/tag/{tag}")
        },
        PersonalGraphEvent::AssertRelation {
            from, to, relation, ..
        } => format!("relation/{from}/{to}/{}", relation.predicate),
        PersonalGraphEvent::RetractRelation { from, to, selector } => {
            format!("relation/{from}/{to}/{selector:?}")
        },
        PersonalGraphEvent::RetractAssertion {
            from,
            to,
            statement_id,
            ..
        } => {
            format!("assertion/{from}/{to}/{statement_id}")
        },
        PersonalGraphEvent::SetFacet { node, facet, .. }
        | PersonalGraphEvent::RemoveFacet { node, facet } => {
            format!("node/{node}/facet/{facet}")
        },
        PersonalGraphEvent::AppendAccess { record } => {
            format!("access/{}", record.record_id)
        },
        PersonalGraphEvent::SaveScene { node, .. } => format!("scene/{node}"),
        PersonalGraphEvent::SetHandlerPreference { key, .. } => format!("handler/{key}"),
        PersonalGraphEvent::ObserveBlobAvailability { observation } => {
            format!("blob-availability/{}", observation.record_id)
        },
        PersonalGraphEvent::PublishPrekey { bundle } => {
            format!("group-prekey/{}", Hash::digest(bundle))
        },
        PersonalGraphEvent::GroupDispatch { dispatch } => {
            format!("group-dispatch/{}", Hash::digest(dispatch))
        },
        PersonalGraphEvent::AdmitReader { root, .. }
        | PersonalGraphEvent::RetireReader { root } => {
            format!("reader/{}", hex32(root))
        },
        PersonalGraphEvent::PresentDevice {
            device_document, ..
        } => format!("presentation/{}", Hash::digest(device_document.as_bytes())),
        PersonalGraphEvent::GivePermit { permit } => {
            format!("permit/{}", Hash::digest(permit))
        },
        PersonalGraphEvent::PassSharedKey { copy } => {
            format!("shared-key/{}", Hash::digest(copy))
        },
        PersonalGraphEvent::FriendReading { mail } => format!("friend-reading/{}", mail.id()),
    }
}

fn hex32(bytes: &[u8; 32]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn names_semantic(selector: &RelationSelector) -> bool {
    match selector {
        RelationSelector::Family(family) => family == core_pack::iri(ids::FAMILY_SEMANTIC),
        RelationSelector::Predicate(predicate) => {
            core_pack::terms().family(predicate) == Some(ids::FAMILY_SEMANTIC)
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_surface::{StatementFold, Surface};
    use identity::{IdentityProvider, InMemoryProvider};
    use mere::model::relation::legacy;
    use mere::model::{GraphScope, SemanticStatement};
    use mere::profile::intern::TermId;
    use muniment::MemoryBackend;
    use std::sync::Arc;

    const GRAPH: [u8; 32] = [0x77; 32];
    const A: Uuid = Uuid::from_u128(0xa1);
    const B: Uuid = Uuid::from_u128(0xb2);

    fn relation() -> RelationClaim {
        RelationClaim::new(core_pack::iri(ids::REL_CITES), None)
    }

    fn tile_group() -> String {
        legacy::predicate_iri("Arrangement", "TileGroup")
    }

    async fn assertion_fixture() -> (PersonalGraphReplica<MemoryBackend>, String, String) {
        let alice = Arc::new(InMemoryProvider::from_seed([0xa1; 32]));
        let bob = Arc::new(InMemoryProvider::from_seed([0xb2; 32]));
        let roots = [
            alice.master_public_key().to_bytes(),
            bob.master_public_key().to_bytes(),
        ];
        let roster = SyncRoster::new(roots);
        let mut replica = PersonalGraphReplica::for_identity(
            MemoryBackend::new(),
            GRAPH,
            alice.clone(),
            roster.clone(),
            selection(),
        )
        .unwrap();
        let mut peer = PersonalGraphReplica::for_identity(
            MemoryBackend::new(),
            GRAPH,
            bob.clone(),
            roster,
            selection(),
        )
        .unwrap();
        let seed = replica
            .author(vec![
                PersonalGraphEvent::AddNode {
                    id: A,
                    address: "https://a.test/".into(),
                    title: "A".into(),
                },
                PersonalGraphEvent::AddNode {
                    id: B,
                    address: "https://b.test/".into(),
                    title: "B".into(),
                },
            ])
            .await
            .unwrap();
        peer.accept(&seed).await.unwrap();
        replica
            .author(vec![PersonalGraphEvent::AssertRelation {
                from: A,
                to: B,
                relation: relation(),
                assertion_version: None,
                statement_id: None,
                asserted_at_ms: None,
                basis: None,
            }])
            .await
            .unwrap();
        let assertion = peer
            .author(vec![PersonalGraphEvent::AssertRelation {
                from: A,
                to: B,
                relation: relation(),
                assertion_version: None,
                statement_id: None,
                asserted_at_ms: None,
                basis: None,
            }])
            .await
            .unwrap();
        replica.accept(&assertion).await.unwrap();
        (
            replica,
            Author::person(hex32(&roots[0])).asserter_iri(),
            Author::person(hex32(&roots[1])).asserter_iri(),
        )
    }

    fn assertion_statements(projection: &SyncProjection<Surface>) -> Vec<SemanticStatement> {
        projection.graph.held_statements(A, B)
    }

    #[tokio::test]
    async fn p6_sync_authors_and_replays_exact_ids_for_every_relation_family() {
        let (mut replica, alice, _) = assertion_fixture().await;
        let baseline =
            assertion_statements(&replica.projection_with(&StatementFold).await.unwrap())
                .into_iter()
                .map(|statement| (statement.statement_id.clone(), statement))
                .collect::<std::collections::BTreeMap<_, _>>();
        assert_eq!(
            baseline.len(),
            2,
            "the fixture begins with two signed citations"
        );
        assert!(
            baseline
                .values()
                .all(|statement| { statement.predicate == core_pack::iri(ids::REL_CITES) })
        );
        let assertions = [
            RelationClaim::new(
                core_pack::iri(ids::REL_SUPPORTS),
                Some("supports the source passage".into()),
            ),
            RelationClaim::new(core_pack::iri(ids::REL_CONTAINMENT_COLLECTION_MEMBER), None),
            RelationClaim::new(core_pack::iri(ids::REL_CONTAINMENT_COLLECTION_MEMBER), None),
            RelationClaim::new(tile_group(), None),
            RelationClaim::new(core_pack::iri(ids::REL_IMPORTED_BOOKMARK_FOLDER), None),
            RelationClaim::new(core_pack::iri(ids::REL_PROVENANCE_CLIPPED_FROM), None),
        ];
        let operation = replica
            .author(
                assertions
                    .iter()
                    .cloned()
                    .map(|relation| PersonalGraphEvent::AssertRelation {
                        from: A,
                        to: B,
                        relation,
                        assertion_version: None,
                        statement_id: None,
                        asserted_at_ms: None,
                        basis: Some(AssertionBasis {
                            note: Some("signed sync fixture".into()),
                            evidence: vec!["urn:evidence:fixture".into()],
                            ..Default::default()
                        }),
                    })
                    .collect(),
            )
            .await
            .unwrap();
        let authored = from_operation(&operation, None).unwrap();
        assert!(authored.events.iter().all(|event| matches!(
            event,
            PersonalGraphEvent::AssertRelation {
                assertion_version: Some(1),
                statement_id: Some(_),
                asserted_at_ms: Some(_),
                ..
            }
        )));
        let authored_ids = authored
            .events
            .iter()
            .filter_map(|event| match event {
                PersonalGraphEvent::AssertRelation {
                    assertion_version: Some(1),
                    statement_id: Some(id),
                    ..
                } => Some(id.clone()),
                _ => None,
            })
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(authored_ids.len(), assertions.len());
        let authored_records = |projection: &SyncProjection<Surface>| {
            assertion_statements(projection)
                .into_iter()
                .filter(|statement| authored_ids.contains(&statement.statement_id))
                .collect::<Vec<_>>()
        };
        let baseline_records = |projection: &SyncProjection<Surface>| {
            assertion_statements(projection)
                .into_iter()
                .filter(|statement| !authored_ids.contains(&statement.statement_id))
                .map(|statement| (statement.statement_id.clone(), statement))
                .collect::<std::collections::BTreeMap<_, _>>()
        };
        let initial_projection = replica.projection_with(&StatementFold).await.unwrap();
        let held = assertion_statements(&initial_projection);
        let authored_held = authored_records(&initial_projection);
        assert_eq!(held.len(), assertions.len() + 2);
        assert_eq!(authored_held.len(), assertions.len());
        assert_eq!(
            baseline_records(&initial_projection),
            baseline,
            "adding all-family assertions preserves both existing signed citations exactly"
        );
        let ids: Vec<_> = authored_held
            .iter()
            .map(|statement| statement.statement_id.clone())
            .collect();
        assert_eq!(
            ids.iter().collect::<std::collections::BTreeSet<_>>().len(),
            assertions.len()
        );
        for statement in &authored_held {
            assert_eq!(statement.provenance_iri.as_deref(), Some(alice.as_str()));
            assert_eq!(statement.asserted_at_ms, statement.first_asserted_ms);
            assert!(statement.asserted_at_ms.is_some());
            assert_eq!(statement.graph_scope, GraphScope::Default);
            assert_eq!(statement.basis.note.as_deref(), Some("signed sync fixture"));
            assert_eq!(
                statement.basis.evidence,
                vec!["urn:evidence:fixture".to_owned()]
            );
            assert!(statement.withdrawn.is_none());
        }

        let collection_ids: Vec<_> = authored_held
            .iter()
            .filter(|statement| {
                statement.predicate == core_pack::iri(ids::REL_CONTAINMENT_COLLECTION_MEMBER)
            })
            .map(|statement| statement.statement_id.clone())
            .collect();
        assert_eq!(collection_ids.len(), 2);
        let collection_id = collection_ids[0].clone();
        let sibling_id = collection_ids[1].clone();
        replica
            .author(vec![PersonalGraphEvent::RetractAssertion {
                from: A,
                to: B,
                statement_id: collection_id.clone(),
                withdrawn_at_ms: Some(777),
            }])
            .await
            .unwrap();
        let history = replica.projection_with(&StatementFold).await.unwrap();
        let retained = history.graph.find_statement(&collection_id).unwrap();
        assert_eq!(retained.withdrawn.as_ref().unwrap().at_ms, Some(777));
        assert_eq!(
            retained.withdrawn.as_ref().unwrap().by.as_deref(),
            Some(alice.as_str())
        );
        assert_eq!(assertion_statements(&history).len(), assertions.len() + 1);
        assert_eq!(authored_records(&history).len(), assertions.len() - 1);
        assert_eq!(
            baseline_records(&history),
            baseline,
            "withdrawing one new assertion preserves both prior signed citations exactly"
        );
        assert!(history.graph.find_statement(&sibling_id).unwrap().is_held());
        for before in authored_held
            .iter()
            .filter(|claim| claim.statement_id != collection_id)
        {
            assert_eq!(
                history.graph.find_statement(&before.statement_id).as_ref(),
                Some(before),
                "withdrawing one exact reason preserves every other authored record"
            );
        }

        let receiver = PersonalGraphReplica::new(
            MemoryBackend::new(),
            GRAPH,
            [0x5e; 32],
            replica.roster.clone(),
            selection(),
        );
        let (records, _) = load_records(&replica.store, GRAPH, None).await.unwrap();
        let order = causal_projection(&causal_entries(&records)).unwrap().order;
        for index in order {
            receiver.accept(&records[index].operation).await.unwrap();
        }
        let replayed = receiver.projection_with(&StatementFold).await.unwrap();
        assert_eq!(assertion_statements(&replayed).len(), assertions.len() + 1);
        assert_eq!(authored_records(&replayed).len(), assertions.len() - 1);
        assert_eq!(baseline_records(&replayed), baseline);
        let replayed_tombstone = replayed.graph.find_statement(&collection_id).unwrap();
        assert_eq!(
            replayed_tombstone.withdrawn.as_ref().unwrap().at_ms,
            Some(777)
        );
        assert_eq!(
            replayed_tombstone.withdrawn.as_ref().unwrap().by.as_deref(),
            Some(alice.as_str())
        );
        assert_eq!(
            replayed.graph.find_statement(&sibling_id).unwrap(),
            history.graph.find_statement(&sibling_id).unwrap()
        );
    }

    #[tokio::test]
    async fn p6_legacy_selector_retracts_only_source_authored_nonsemantic_records() {
        let (mut replica, alice, bob) = assertion_fixture().await;
        let alice_identity = InMemoryProvider::from_seed([0xa1; 32]);
        let bob_identity = Arc::new(InMemoryProvider::from_seed([0xb2; 32]));
        let roster = SyncRoster::new([
            alice_identity.master_public_key().to_bytes(),
            bob_identity.master_public_key().to_bytes(),
        ]);
        let create = |id: &str| PersonalGraphEvent::AssertRelation {
            from: A,
            to: B,
            relation: RelationClaim::new(tile_group(), None),
            assertion_version: Some(1),
            statement_id: Some(id.into()),
            asserted_at_ms: Some(50),
            basis: Some(AssertionBasis {
                note: Some("tile grouping".into()),
                ..Default::default()
            }),
        };
        let alice_event = create("urn:assertion:alice-arrangement");
        replica.author(vec![alice_event]).await.unwrap();
        let mut bob_replica = PersonalGraphReplica::for_identity(
            MemoryBackend::new(),
            GRAPH,
            bob_identity.clone(),
            roster,
            selection(),
        )
        .unwrap();
        let (records, _) = load_records(&replica.store, GRAPH, None).await.unwrap();
        for index in causal_projection(&causal_entries(&records)).unwrap().order {
            bob_replica.accept(&records[index].operation).await.unwrap();
        }
        let bob_event = PersonalGraphEvent::AssertRelation {
            from: A,
            to: B,
            relation: RelationClaim::new(tile_group(), None),
            assertion_version: Some(1),
            statement_id: Some("urn:assertion:bob-arrangement".into()),
            asserted_at_ms: Some(51),
            basis: Some(AssertionBasis {
                note: Some("tile grouping".into()),
                ..Default::default()
            }),
        };
        let bob_operation = bob_replica.author(vec![bob_event]).await.unwrap();
        replica.accept(&bob_operation).await.unwrap();
        assert!(
            replica
                .author(vec![PersonalGraphEvent::RetractRelation {
                    from: A,
                    to: B,
                    selector: RelationSelector::predicate(tile_group()),
                }])
                .await
                .is_ok()
        );
        let projection = replica.projection_with(&StatementFold).await.unwrap();
        let graph = &projection.graph;
        let alice_statement = graph
            .find_statement("urn:assertion:alice-arrangement")
            .unwrap();
        let bob_statement = graph
            .find_statement("urn:assertion:bob-arrangement")
            .unwrap();
        assert_eq!(
            alice_statement.provenance_iri.as_deref(),
            Some(alice.as_str())
        );
        assert!(alice_statement.withdrawn.is_some());
        assert_eq!(bob_statement.provenance_iri.as_deref(), Some(bob.as_str()));
        assert!(bob_statement.withdrawn.is_none());
    }

    #[tokio::test]
    async fn p1_sync_retraction_preserves_the_other_asserter() {
        let (replica, alice, bob) = assertion_fixture().await;
        let before = assertion_statements(&replica.projection_with(&StatementFold).await.unwrap());
        let alice_id = before
            .iter()
            .find(|s| s.provenance_iri.as_deref() == Some(&alice))
            .unwrap()
            .statement_id
            .clone();
        assert_eq!(
            before.len(),
            2,
            "positive control: both sources asserted the relation"
        );
        assert!(
            before
                .iter()
                .any(|s| s.provenance_iri.as_deref() == Some(&alice))
        );
        assert!(
            before
                .iter()
                .any(|s| s.provenance_iri.as_deref() == Some(&bob))
        );
        legacy_signed(
            &replica,
            vec![PersonalGraphEvent::RetractRelation {
                from: A,
                to: B,
                selector: RelationSelector::predicate(core_pack::iri(ids::REL_CITES)),
            }],
        )
        .await;
        let after = assertion_statements(&replica.projection_with(&StatementFold).await.unwrap());
        assert!(
            !after
                .iter()
                .any(|s| s.provenance_iri.as_deref() == Some(&alice)),
            "positive control: the writer's assertion was retracted"
        );
        assert_eq!(after.len(), 1, "another asserter's assertion must remain");
        assert_eq!(after[0].provenance_iri.as_deref(), Some(bob.as_str()));
        let withdrawn = replica
            .projection_with(&StatementFold)
            .await
            .unwrap()
            .graph
            .find_statement(&alice_id)
            .expect("legacy sync retraction retains exact history");
        assert_eq!(
            withdrawn.withdrawn.as_ref().unwrap().at_ms,
            None,
            "legacy retraction events carry no recorded time"
        );
    }

    async fn legacy_signed(
        replica: &PersonalGraphReplica<MemoryBackend>,
        events: Vec<PersonalGraphEvent>,
    ) -> Operation<PersonalGraphExt> {
        let (records, _) = load_records(&replica.store, GRAPH, replica.keyring.as_ref())
            .await
            .unwrap();
        let entries = causal_entries(&records);
        let (seq_num, backlink) =
            author_head(&entries, replica.writer.public_key(), &PERSONAL_GRAPH_LOG).unwrap();
        let operation = to_operation(
            &replica.writer,
            GRAPH,
            &PersonalGraphRecord {
                events,
                parents: observed_frontier(&entries).unwrap(),
                writer_attestation: replica.writer_attestation.clone(),
            },
            seq_num,
            backlink,
            replica.keyring.as_deref(),
        )
        .unwrap();
        replica.accept(&operation).await.unwrap();
        operation
    }

    fn statement_event(kind: TermId, id: &str, time: u64) -> PersonalGraphEvent {
        PersonalGraphEvent::AssertRelation {
            from: A,
            to: B,
            relation: RelationClaim::new(core_pack::iri(kind), None),
            assertion_version: None,
            statement_id: Some(id.into()),
            asserted_at_ms: Some(time),
            basis: None,
        }
    }

    #[tokio::test]
    async fn p1_sync_caller_ids_times_and_exact_retractions_survive_replication() {
        let (mut replica, _, _) = assertion_fixture().await;
        let id = "urn:co-op:assertion:one";
        let operation = replica
            .author(vec![statement_event(ids::REL_SUPPORTS, id, 100)])
            .await
            .unwrap();
        let record = from_operation(&operation, None).unwrap();
        let mut newly_authored = statement_event(ids::REL_SUPPORTS, id, 100);
        if let PersonalGraphEvent::AssertRelation {
            assertion_version, ..
        } = &mut newly_authored
        {
            *assertion_version = Some(1);
        }
        assert_eq!(record.events, vec![newly_authored]);
        replica
            .author(vec![statement_event(
                ids::REL_SUPPORTS,
                "urn:co-op:unused",
                200,
            )])
            .await
            .unwrap();
        let before = assertion_statements(&replica.projection_with(&StatementFold).await.unwrap());
        assert_eq!(before.len(), 4);
        assert_eq!(
            before
                .iter()
                .find(|s| s.statement_id == id)
                .unwrap()
                .asserted_at_ms,
            Some(100),
            "an explicit signed ID is not merged with another ID for the same reason"
        );
        assert_eq!(
            before
                .iter()
                .find(|s| s.statement_id == "urn:co-op:unused")
                .unwrap()
                .asserted_at_ms,
            Some(200)
        );

        let receiver = PersonalGraphReplica::new(
            MemoryBackend::new(),
            GRAPH,
            [0x5e; 32],
            replica.roster.clone(),
            selection(),
        );
        let (records, _) = load_records(&replica.store, GRAPH, None).await.unwrap();
        let order = causal_projection(&causal_entries(&records)).unwrap().order;
        for index in order {
            receiver.accept(&records[index].operation).await.unwrap();
        }
        assert_eq!(
            assertion_statements(&receiver.projection_with(&StatementFold).await.unwrap()),
            before
        );
        assert!(
            replica
                .author(vec![PersonalGraphEvent::RetractAssertion {
                    from: A,
                    to: B,
                    statement_id: "urn:co-op:missing".into(),
                    withdrawn_at_ms: None,
                }])
                .await
                .is_err(),
            "unknown-ID withdrawal is rejected before signing or causal admission"
        );
        assert_eq!(
            assertion_statements(&replica.projection_with(&StatementFold).await.unwrap()),
            before
        );
        let retract = replica
            .author(vec![PersonalGraphEvent::RetractAssertion {
                from: A,
                to: B,
                statement_id: id.into(),
                withdrawn_at_ms: None,
            }])
            .await
            .unwrap();
        receiver.accept(&retract).await.unwrap();
        let after = assertion_statements(&receiver.projection_with(&StatementFold).await.unwrap());
        assert_eq!(after.len(), 3, "the other exact IDs remain held");
        assert!(!after.iter().any(|s| s.statement_id == id));
        assert!(after.iter().any(|s| s.statement_id == "urn:co-op:unused"));
        let withdrawn = receiver
            .projection_with(&StatementFold)
            .await
            .unwrap()
            .graph
            .find_statement(id)
            .expect("exact withdrawal remains in retained history");
        assert!(withdrawn.withdrawn.as_ref().unwrap().at_ms.is_some());
        assert_eq!(
            after,
            before
                .into_iter()
                .filter(|s| s.statement_id != id)
                .collect::<Vec<_>>()
        );
    }

    #[tokio::test]
    async fn p1_sync_an_event_signed_before_l7_is_refused_by_name() {
        #[derive(Serialize)]
        enum OldAssertion {
            Semantic {
                sub_kind: &'static str,
                label: Option<String>,
            },
        }
        #[derive(Serialize)]
        #[serde(tag = "type", rename_all = "snake_case")]
        enum OldEvent {
            AssertRelation {
                from: Uuid,
                to: Uuid,
                assertion: OldAssertion,
            },
            #[serde(rename = "assert_relation")]
            AssertRelationText {
                from: Uuid,
                to: Uuid,
                predicate: String,
            },
        }
        #[derive(Serialize)]
        struct OldRecord {
            events: Vec<OldEvent>,
        }
        let (mut replica, _, _) = assertion_fixture().await;
        let mut operation = replica
            .author(vec![statement_event(ids::REL_SUPPORTS, "urn:co-op:held", 100)])
            .await
            .unwrap();
        assert!(from_operation(&operation, None).is_ok());
        let cases = [
            (
                OldEvent::AssertRelation {
                    from: A,
                    to: B,
                    assertion: OldAssertion::Semantic {
                        sub_kind: "Cites",
                        label: None,
                    },
                },
                mere::model::old_form::FAMILY_NAMES,
            ),
            (
                OldEvent::AssertRelationText {
                    from: A,
                    to: B,
                    predicate: core_pack::iri(ids::REL_CITES).into(),
                },
                mere::model::old_form::PREDICATE_TEXT,
            ),
        ];
        for (event, form) in cases {
            let bytes = encode_cbor(&OldRecord {
                events: vec![event],
            })
            .unwrap();
            operation.body = Some(Body::from_bytes(&bytes));
            match from_operation(&operation, None) {
                Err(PersonalGraphWireError::OldForm {
                    operation: hash,
                    form: named,
                }) => {
                    assert_eq!(hash, hex32(operation.hash.as_bytes()));
                    assert_eq!(named, form);
                },
                other => panic!("expected an old-form refusal, got {other:?}"),
            }
        }
    }

    #[tokio::test]
    async fn p1_sync_legacy_family_retraction_withdraws_only_its_root() {
        let (mut replica, alice, bob) = assertion_fixture().await;
        replica
            .author(vec![statement_event(
                ids::REL_SUPPORTS,
                "urn:co-op:extra",
                100,
            )])
            .await
            .unwrap();
        assert_eq!(
            assertion_statements(&replica.projection_with(&StatementFold).await.unwrap()).len(),
            3
        );
        let event = PersonalGraphEvent::RetractRelation {
            from: A,
            to: B,
            selector: RelationSelector::family(ids::FAMILY_SEMANTIC),
        };
        assert!(
            replica.author(vec![event.clone()]).await.is_err(),
            "new withdrawals must name an id"
        );
        legacy_signed(&replica, vec![event]).await;
        let remaining =
            assertion_statements(&replica.projection_with(&StatementFold).await.unwrap());
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].provenance_iri.as_deref(), Some(bob.as_str()));
        assert!(
            remaining
                .iter()
                .all(|s| s.provenance_iri.as_deref() != Some(alice.as_str()))
        );
    }

    fn selection() -> SyncSelection {
        SyncSelection::default()
            .with_facets(["graphshell.test/v1"])
            .with_access_records(true)
            .with_saved_scenes(true)
            .with_handler_preferences(true)
            .with_blob_availability(true)
    }

    fn keyring() -> Arc<DataKeyring> {
        let mut keyring = DataKeyring::new();
        keyring.rotate_random().expect("a fresh secret");
        Arc::new(keyring)
    }

    #[test]
    fn the_header_fields_added_since_do_not_change_an_old_header() {
        #[derive(Serialize)]
        struct ExtensionAsItWasBeforeEncryption {
            graph: [u8; 32],
        }

        let before = encode_cbor(&ExtensionAsItWasBeforeEncryption { graph: GRAPH }).unwrap();
        let after = encode_cbor(&PersonalGraphExt {
            graph: GRAPH,
            encryption: PersonalEncryption::Plaintext,
            parents: Vec::new(),
            writer_attestation: None,
            persona: None,
        })
        .unwrap();
        assert_eq!(
            before, after,
            "a plaintext extension must encode exactly as it did before the field existed"
        );

        let sealed = encode_cbor(&PersonalGraphExt {
            graph: GRAPH,
            encryption: PersonalEncryption::GroupV1,
            parents: Vec::new(),
            writer_attestation: None,
            persona: None,
        })
        .unwrap();
        assert_ne!(before, sealed);

        let with_parents = encode_cbor(&PersonalGraphExt {
            graph: GRAPH,
            encryption: PersonalEncryption::Plaintext,
            parents: vec![[0x01; 32]],
            writer_attestation: None,
            persona: None,
        })
        .unwrap();
        assert_ne!(before, with_parents);
    }

    #[tokio::test]
    async fn a_foreign_keyring_cannot_open_another_graphs_operations() {
        let seed = [0x73; 32];
        let subject = *SigningKey::from_bytes(&seed).verifying_key().as_bytes();
        let roster = SyncRoster::new([subject]);
        let mut sealing =
            PersonalGraphReplica::new(MemoryBackend::new(), GRAPH, seed, roster, selection());
        sealing.set_keyring(keyring());
        let sealed = sealing
            .author(vec![PersonalGraphEvent::AddNode {
                id: A,
                address: "https://sealed.test/".into(),
                title: "Sealed".into(),
            }])
            .await
            .unwrap();

        let stranger = keyring();
        let read = from_operation(&sealed, Some(stranger.as_ref()));
        assert!(
            matches!(read, Err(PersonalGraphWireError::Unsealable(_))),
            "expected an unsealable error, got {read:?}"
        );
    }

    #[tokio::test]
    async fn key_agreement_stays_readable_when_everything_else_is_sealed() {
        let seed = [0x74; 32];
        let subject = *SigningKey::from_bytes(&seed).verifying_key().as_bytes();
        let roster = SyncRoster::new([subject]);
        let backend = MemoryBackend::new();
        let mut replica =
            PersonalGraphReplica::new(backend.clone(), GRAPH, seed, roster, selection());
        replica.set_keyring(keyring());

        replica
            .author(vec![PersonalGraphEvent::AddNode {
                id: A,
                address: "https://sealed.test/".into(),
                title: "Sealed".into(),
            }])
            .await
            .unwrap();
        let (_, bundle) = stickleback::GroupSession::new(
            stickleback::GroupSessionId(GRAPH),
            &identity::InMemoryProvider::from_seed([0x75; 32]),
        )
        .unwrap();
        let published = replica
            .author(vec![PersonalGraphEvent::PublishPrekey {
                bundle: bundle.to_bytes().unwrap(),
            }])
            .await
            .unwrap();

        assert_eq!(
            published.header.extensions.encryption,
            PersonalEncryption::Plaintext,
            "key agreement must not be sealed even by a device that holds a key"
        );

        let steps = key_agreement(&replica.sync_store(), GRAPH).await.unwrap();
        assert_eq!(
            steps.len(),
            1,
            "the sealed content is skipped, the pre-key is not"
        );
        assert!(matches!(steps[0].step, KeyAgreementEvent::Prekey(_)));
        assert_eq!(
            steps[0].author_root, subject,
            "the lane authenticates the author"
        );
    }

    #[tokio::test]
    async fn an_operation_carrying_keys_may_not_also_carry_content() {
        let seed = [0x76; 32];
        let subject = *SigningKey::from_bytes(&seed).verifying_key().as_bytes();
        let mut replica = PersonalGraphReplica::new(
            MemoryBackend::new(),
            GRAPH,
            seed,
            SyncRoster::new([subject]),
            selection(),
        );
        let (_, bundle) = stickleback::GroupSession::new(
            stickleback::GroupSessionId(GRAPH),
            &identity::InMemoryProvider::from_seed([0x77; 32]),
        )
        .unwrap();
        let mixed = replica
            .author(vec![
                PersonalGraphEvent::PublishPrekey {
                    bundle: bundle.to_bytes().unwrap(),
                },
                PersonalGraphEvent::AddNode {
                    id: A,
                    address: "https://would-be-public.test/".into(),
                    title: "Content beside a key".into(),
                },
            ])
            .await;
        assert!(
            mixed.is_err(),
            "mixing must be refused, not merely discouraged"
        );
    }

    #[tokio::test]
    async fn a_prekey_that_does_not_authenticate_is_refused() {
        let seed = [0x78; 32];
        let subject = *SigningKey::from_bytes(&seed).verifying_key().as_bytes();
        let mut replica = PersonalGraphReplica::new(
            MemoryBackend::new(),
            GRAPH,
            seed,
            SyncRoster::new([subject]),
            selection(),
        );
        let refused = replica
            .author(vec![PersonalGraphEvent::PublishPrekey {
                bundle: b"not a bundle".to_vec(),
            }])
            .await;
        assert!(refused.is_err());
    }

    #[test]
    fn a_version_4_scene_travels_as_an_opaque_facet() {
        use crate::SAVED_SCENE_FACET;
        assert!(validate_facet_name(SAVED_SCENE_FACET).is_ok());
        for reserved in [SAVED_SCENE_FACET_V3, SAVED_SCENE_FACET_V2] {
            assert_eq!(
                validate_facet_name(reserved).unwrap_err().code,
                "reserved-personal-graph-facet"
            );
        }
        let scene = serde_json::json!({ "name": "v4", "dynamics": { "version": 9 } });
        let record = PersonalGraphRecord {
            events: vec![PersonalGraphEvent::SetFacet {
                node: A,
                facet: SAVED_SCENE_FACET.into(),
                value: scene.clone(),
            }],
            parents: Vec::new(),
            writer_attestation: None,
        };
        let bytes = encode_cbor(&record).expect("encodes");
        let back: PersonalGraphRecord =
            decode_cbor_strict(bytes.as_slice()).expect("a spec this reader refuses still decodes");
        let PersonalGraphEvent::SetFacet { value, .. } = &back.events[0] else {
            panic!("the event comes back as it went");
        };
        assert_eq!(value, &scene);
        assert_eq!(encode_cbor(&back).unwrap(), bytes, "byte for byte");
    }
}
