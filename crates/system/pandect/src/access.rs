use eidetic::{
    BlobSource, Hash, ManifestId, MereNativeFieldSpec, MereNativeSchemaBuilder, ModerationState,
    NoFetcher, PayloadSealer, PrivacyClass, ProvenanceOrigin, ProvenanceRecord, SchemaDefinition,
    SchemaRef, Timestamp, TrustEnvelope, TrustLevel, TypedPayload, list_typed, load_typed_sealed,
    save_schema, save_typed_sealed,
};
use muniment::Backend;
use periplus::FacetError;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const ACCESS_HISTORY_FACET: &str = "graphshell.access-history/v1";

pub static ACCESS_RECORD_SCHEMA_REF: std::sync::LazyLock<SchemaRef> =
    std::sync::LazyLock::new(|| {
        let bytes = serde_json::to_vec(&access_record_schema())
            .expect("AccessRecord schema definition always serializes");
        SchemaRef::from_id(ManifestId::from_hash(Hash::of(&bytes)))
    });

fn access_record_schema() -> SchemaDefinition {
    MereNativeSchemaBuilder::new("graphshell.AccessRecord/v1")
        .description("One append-only observation of an addressed Mere container.")
        .field("record_id", MereNativeFieldSpec::String, true)
        .field("container_id", MereNativeFieldSpec::String, true)
        .field("address", MereNativeFieldSpec::String, true)
        .field("action", MereNativeFieldSpec::String, true)
        .field("persona", MereNativeFieldSpec::String, true)
        .field("device", MereNativeFieldSpec::String, true)
        .field("application", MereNativeFieldSpec::String, true)
        .field("handler", MereNativeFieldSpec::String, true)
        .field("at_ms", MereNativeFieldSpec::U64, true)
        .field("dwell_ms", MereNativeFieldSpec::U64, false)
        .field("referring_container_id", MereNativeFieldSpec::String, false)
        .field("referring_address", MereNativeFieldSpec::String, false)
        .field("transition", MereNativeFieldSpec::String, true)
        .field("capture_source", MereNativeFieldSpec::String, true)
        .field("source_event_id", MereNativeFieldSpec::String, false)
        .field("privacy", MereNativeFieldSpec::String, true)
        .build()
}

pub async fn bootstrap_access_record_schema<B: Backend>(
    store: &mut B,
    tooling: &str,
) -> Result<(), eidetic::Error> {
    if eidetic::manifest::load_manifest(store, ACCESS_RECORD_SCHEMA_REF.0)
        .await?
        .is_some()
    {
        return Ok(());
    }
    let id = save_schema(
        store,
        &access_record_schema(),
        PrivacyClass::PublicPortable,
        ProvenanceRecord {
            origin: ProvenanceOrigin::Generated,
            upstream: Vec::new(),
            tooling: Some(tooling.to_string()),
            generated_at: Timestamp::ZERO,
        },
        TrustEnvelope {
            level: TrustLevel::CheckpointAccepted,
            signatures: Vec::new(),
            moderation_state: ModerationState::Accepted,
        },
        Timestamp::ZERO,
    )
    .await?;
    debug_assert_eq!(id, ACCESS_RECORD_SCHEMA_REF.0);
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccessContext {
    pub persona: String,
    pub device: String,
    pub at_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccessAction {
    Examine,
    Open,
    Import,
    Preview,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccessTransition {
    LinkClick,
    UrlTyped,
    Back,
    Forward,
    Reload,
    Redirect,
    TabSpawn,
    Restore,
    Imported,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccessObservation {
    pub record_id: Uuid,
    pub action: AccessAction,
    pub persona: String,
    pub device: String,
    pub application: String,
    pub handler: String,
    pub at_ms: u64,
    pub dwell_ms: Option<u64>,
    pub referring_container_id: Option<Uuid>,
    pub referring_address: Option<String>,
    pub transition: AccessTransition,
    pub capture_source: String,
    pub source_event_id: Option<String>,
    pub privacy: PrivacyClass,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccessRecord {
    pub record_id: Uuid,
    pub container_id: Uuid,
    pub address: String,
    pub action: AccessAction,
    pub persona: String,
    pub device: String,
    pub application: String,
    pub at_ms: u64,
    pub handler: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dwell_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub referring_container_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub referring_address: Option<String>,
    pub transition: AccessTransition,
    pub capture_source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_event_id: Option<String>,
    pub privacy: PrivacyClass,
}

impl TypedPayload for AccessRecord {
    fn schema_ref() -> SchemaRef {
        *ACCESS_RECORD_SCHEMA_REF
    }
}

pub async fn save_access_record<B: Backend>(
    store: &mut B,
    record: &AccessRecord,
    tooling: &str,
) -> Result<ManifestId, eidetic::Error> {
    save_access_record_sealed(store, None, record, tooling).await
}

pub async fn save_access_record_sealed<B: Backend>(
    store: &mut B,
    sealer: Option<&dyn PayloadSealer>,
    record: &AccessRecord,
    tooling: &str,
) -> Result<ManifestId, eidetic::Error> {
    save_typed_sealed(
        store,
        sealer,
        record,
        Vec::<BlobSource>::new(),
        record.privacy,
        ProvenanceRecord {
            origin: ProvenanceOrigin::Generated,
            upstream: Vec::new(),
            tooling: Some(tooling.to_string()),
            generated_at: Timestamp(record.at_ms),
        },
        TrustEnvelope {
            level: TrustLevel::SelfAsserted,
            signatures: Vec::new(),
            moderation_state: ModerationState::Unreviewed,
        },
        Timestamp(record.at_ms),
    )
    .await
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AccessRecordFilter {
    pub start_ms: Option<u64>,
    pub end_ms: Option<u64>,
    pub persona: Option<String>,
    pub device: Option<String>,
}

impl AccessRecordFilter {
    fn matches(&self, record: &AccessRecord) -> bool {
        self.start_ms
            .is_none_or(|start_ms| record.at_ms >= start_ms)
            && self.end_ms.is_none_or(|end_ms| record.at_ms < end_ms)
            && self
                .persona
                .as_ref()
                .is_none_or(|persona| &record.persona == persona)
            && self
                .device
                .as_ref()
                .is_none_or(|device| &record.device == device)
    }
}

pub async fn query_access_records<B: Backend>(
    store: &mut B,
    filter: &AccessRecordFilter,
) -> Result<Vec<AccessRecord>, eidetic::Error> {
    query_access_records_sealed(store, None, filter).await
}

pub async fn query_access_records_sealed<B: Backend>(
    store: &mut B,
    sealer: Option<&dyn PayloadSealer>,
    filter: &AccessRecordFilter,
) -> Result<Vec<AccessRecord>, eidetic::Error> {
    let mut records = Vec::new();
    let mut fetcher = NoFetcher;
    for manifest in list_typed::<AccessRecord>(store).await? {
        let Some(record) =
            load_typed_sealed::<AccessRecord>(store, &mut fetcher, sealer, manifest.id).await?
        else {
            continue;
        };
        if filter.matches(&record) {
            records.push(record);
        }
    }
    records.sort_by_key(|record| (record.at_ms, record.record_id));
    Ok(records)
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccessHistory {
    pub records: Vec<AccessRecord>,
}

#[derive(Debug)]
pub enum AccessError {
    UnknownNode,
    InvalidFacet(serde_json::Error),
    RejectedFacet(FacetError),
}

impl std::fmt::Display for AccessError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownNode => write!(formatter, "access target is not in the Mere graph"),
            Self::InvalidFacet(error) => write!(formatter, "access history is invalid: {error}"),
            Self::RejectedFacet(error) => write!(formatter, "{error}"),
        }
    }
}

impl std::error::Error for AccessError {}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod seal_wiring {
    use super::*;
    use crate::PersonaId;
    use muniment::MemoryBackend;
    use sporran::{KeyEpochId, WalletEpochSealer};

    const ADDRESS: &str = "https://example.invalid/private-lane-probe";
    const SCHEMA_TOOLING: &str = "seal-probe/0.0.0";
    const RECORD_TOOLING: &str = "seal-probe-access/0.0.0";

    fn record(privacy: PrivacyClass) -> AccessRecord {
        AccessRecord {
            record_id: Uuid::from_bytes([7; 16]),
            container_id: Uuid::from_bytes([8; 16]),
            address: ADDRESS.to_string(),
            action: AccessAction::Open,
            persona: "persona:probe".to_string(),
            device: "device:probe".to_string(),
            application: "graphshell.test".to_string(),
            at_ms: 1_700_000_000_000,
            handler: "system.default".to_string(),
            dwell_ms: None,
            referring_container_id: None,
            referring_address: None,
            transition: AccessTransition::UrlTyped,
            capture_source: "graphshell.test".to_string(),
            source_event_id: None,
            privacy,
        }
    }

    fn sealer() -> WalletEpochSealer {
        WalletEpochSealer::from_epoch(
            PersonaId::new(),
            KeyEpochId(Uuid::from_bytes([0xA1; 16])),
            b"probe-epoch-secret",
        )
    }

    async fn blob_bytes(store: &MemoryBackend) -> Vec<u8> {
        let mut all = Vec::new();
        for key in store.list("blob:").await.unwrap() {
            if let Some(bytes) = store.get(&key).await.unwrap() {
                all.extend(bytes);
            }
        }
        all
    }

    #[tokio::test]
    async fn a_private_record_is_unreadable_on_disk_and_reads_back_through_the_sealer() {
        let mut store = MemoryBackend::new();
        bootstrap_access_record_schema(&mut store, SCHEMA_TOOLING)
            .await
            .unwrap();
        let sealer = sealer();
        let record = record(PrivacyClass::LocalOnly);

        save_access_record_sealed(&mut store, Some(&sealer), &record, RECORD_TOOLING)
            .await
            .unwrap();

        let raw = blob_bytes(&store).await;
        assert!(
            !raw.windows(ADDRESS.len()).any(|w| w == ADDRESS.as_bytes()),
            "the visited address survived in cleartext on disk"
        );

        let read =
            query_access_records_sealed(&mut store, Some(&sealer), &AccessRecordFilter::default())
                .await
                .unwrap();
        assert_eq!(read, vec![record], "the sealed record did not round-trip");
    }

    #[tokio::test]
    async fn a_reader_without_the_epoch_says_so_instead_of_reporting_no_history() {
        let mut store = MemoryBackend::new();
        bootstrap_access_record_schema(&mut store, SCHEMA_TOOLING)
            .await
            .unwrap();
        save_access_record_sealed(
            &mut store,
            Some(&sealer()),
            &record(PrivacyClass::LocalOnly),
            RECORD_TOOLING,
        )
        .await
        .unwrap();

        let blind = query_access_records(&mut store, &AccessRecordFilter::default()).await;
        assert!(
            blind.is_err(),
            "a keyless read returned {:?} rather than refusing",
            blind.map(|records| records.len())
        );
    }

    #[tokio::test]
    async fn the_public_lane_stays_cleartext_under_the_same_sealer() {
        let mut store = MemoryBackend::new();
        bootstrap_access_record_schema(&mut store, SCHEMA_TOOLING)
            .await
            .unwrap();
        let record = record(PrivacyClass::PublicPortable);

        save_access_record_sealed(&mut store, Some(&sealer()), &record, RECORD_TOOLING)
            .await
            .unwrap();

        let raw = blob_bytes(&store).await;
        assert!(
            raw.windows(ADDRESS.len()).any(|w| w == ADDRESS.as_bytes()),
            "a public-lane record was sealed; the lane asymmetry is broken"
        );
        let read = query_access_records(&mut store, &AccessRecordFilter::default())
            .await
            .unwrap();
        assert_eq!(read, vec![record], "a cleartext record needed a sealer");
    }
}
