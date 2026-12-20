use eidetic::manifest::load_manifest;
use eidetic::{
    BlobManifest, BlobSource, Error, NoFetcher, PayloadSealer, PrivacyClass, TrustEnvelope,
    list_payloads, load_payload_sealed, save_payload_sealed,
};
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::*;

pub struct CodicilHook<G: SessionGraph> {
    pub graph_schema: &'static [u8],
    pub profiled_schema: &'static [u8],
    pub v3_profiled_schema: &'static [u8],
    pub v2_schema: &'static [u8],
    pub v1_schema: &'static [u8],
    pub redact: fn(&RedactionPolicy, &mut G::Snapshot),
}

pub const BARE_SNAPSHOT: &str = "a bare snapshot, codicil version 1";

fn schema(id: &[u8]) -> SchemaRef {
    SchemaRef::from_id(ManifestId::of_blob(id))
}

impl<G: SessionGraph> ProfiledGraphCodicil<G> {
    pub fn into_graph_with(self) -> Result<G> {
        checked_graph_with(&self.codicil.snapshot, self.codicil.facets, self.placement)
    }
}

pub(super) fn checked_graph_with<G: SessionGraph>(
    snapshot: &G::Snapshot,
    facets: NodeFacetStore,
    placement: Option<PlacementProfile>,
) -> Result<G> {
    let mut graph = crate::graph_placement::materialize_snapshot_with::<G>(snapshot, placement)
        .map_err(|error| Error::new(format!("invalid graph codicil snapshot: {error}")))?;
    graph
        .install_facets(facets)
        .map_err(|error| Error::new(format!("invalid graph codicil facets: {error}")))?;
    Ok(graph)
}

async fn save_payload<T: Serialize>(
    store: &mut dyn Store,
    sealer: Option<&dyn PayloadSealer>,
    id: &[u8],
    value: &T,
    provenance: ProvenanceRecord,
    created_at: Timestamp,
) -> Result<ManifestId> {
    let bytes =
        serde_json::to_vec(value).map_err(|e| Error::new(format!("typed serialize: {e}")))?;
    save_payload_sealed(
        store,
        sealer,
        schema(id),
        &bytes,
        Vec::<BlobSource>::new(),
        PrivacyClass::LocalOnly,
        provenance,
        TrustEnvelope::self_asserted(),
        created_at,
    )
    .await
}

async fn load_payload<T: DeserializeOwned>(
    store: &mut dyn Store,
    sealer: Option<&dyn PayloadSealer>,
    id: &[u8],
    manifest: ManifestId,
) -> Result<Option<T>> {
    let mut fetcher = NoFetcher;
    load_payload_sealed(store, &mut fetcher, sealer, schema(id), manifest)
        .await?
        .map(|bytes| {
            serde_json::from_slice(&bytes).map_err(|e| {
                let e = e.to_string();
                Error::new(match mere::model::old_form::form_in(&e) {
                    Some(form) => format!(
                        "codicil {manifest} is in an old form this build does not read ({form}); it is left as it is"
                    ),
                    None => format!("typed deserialize: {e}"),
                })
            })
        })
        .transpose()
}

pub async fn save_graph_snapshot_codicil_sealed_with<G: SessionGraph>(
    store: &mut dyn Store,
    sealer: Option<&dyn PayloadSealer>,
    hook: &CodicilHook<G>,
    mut snapshot: G::Snapshot,
    mut facets: NodeFacetStore,
    redaction: RedactionPolicy,
    created_at: Timestamp,
) -> Result<ManifestId> {
    checked_graph_with::<G>(&snapshot, facets.clone(), None)?;
    (hook.redact)(&redaction, &mut snapshot);
    redaction.apply_facets(&mut facets);
    save_payload(
        store,
        sealer,
        hook.graph_schema,
        &GraphCodicil::<G> {
            snapshot,
            facets,
            sessions: Vec::new(),
        },
        graph_codicil_provenance(created_at),
        created_at,
    )
    .await
}

pub async fn save_profiled_graph_codicil_sealed_with<G: SessionGraph>(
    store: &mut dyn Store,
    sealer: Option<&dyn PayloadSealer>,
    hook: &CodicilHook<G>,
    mut input: ProfiledGraphCodicil<G>,
    redaction: RedactionPolicy,
    created_at: Timestamp,
) -> Result<ManifestId> {
    checked_graph_with::<G>(
        &input.codicil.snapshot,
        input.codicil.facets.clone(),
        input.placement,
    )?;
    (hook.redact)(&redaction, &mut input.codicil.snapshot);
    redaction.apply_facets(&mut input.codicil.facets);
    if redaction != RedactionPolicy::include_all() {
        input.codicil.sessions.clear();
    }
    save_payload(
        store,
        sealer,
        hook.profiled_schema,
        &input,
        graph_codicil_provenance(created_at),
        created_at,
    )
    .await
}

pub async fn open_codicil_as_session_sealed_with<G: SessionGraph>(
    store: &mut dyn Store,
    sealer: Option<&dyn PayloadSealer>,
    hook: &CodicilHook<G>,
    id: ManifestId,
) -> Result<Option<G>> {
    load_profiled_graph_codicil_sealed_with(store, sealer, hook, id)
        .await?
        .map(ProfiledGraphCodicil::into_graph_with)
        .transpose()
}

pub async fn list_graph_codicils_with<G: SessionGraph>(
    store: &mut dyn Store,
    hook: &CodicilHook<G>,
) -> Result<Vec<BlobManifest>> {
    let mut manifests = Vec::new();
    for id in [
        hook.graph_schema,
        hook.v1_schema,
        hook.v2_schema,
        hook.v3_profiled_schema,
        hook.profiled_schema,
    ] {
        manifests.extend(list_payloads(store, schema(id)).await?);
    }
    Ok(manifests)
}

pub async fn save_profiled_session_codicil_checked_with<G: SessionGraph>(
    store: &mut dyn Store,
    hook: &CodicilHook<G>,
    payload: ProfiledGraphCodicil<G>,
    created_at: Timestamp,
    validate: impl FnOnce(&G) -> std::result::Result<(), String>,
) -> Result<ManifestId> {
    validate(&payload.clone().into_graph_with()?).map_err(Error::new)?;
    let mut provenance = graph_codicil_provenance(created_at);
    for source in &payload.codicil.sessions {
        if let Some(source) = &source.manifest.source_codicil {
            let id = parse_codicil_id(&source.0).map_err(Error::new)?;
            if !provenance.upstream.contains(&id) {
                provenance.upstream.push(id);
            }
        }
    }
    if !provenance.upstream.is_empty() {
        provenance.origin = ProvenanceOrigin::Derived;
    }
    save_archive_codicil_payload_with(store, hook, payload, provenance, created_at).await
}

pub(super) async fn save_archive_codicil_payload_with<G: SessionGraph>(
    store: &mut dyn Store,
    hook: &CodicilHook<G>,
    payload: ProfiledGraphCodicil<G>,
    provenance: ProvenanceRecord,
    created_at: Timestamp,
) -> Result<ManifestId> {
    if payload.placement.is_some() {
        save_payload(
            store,
            None,
            hook.profiled_schema,
            &payload,
            provenance,
            created_at,
        )
        .await
    } else {
        save_payload(
            store,
            None,
            hook.graph_schema,
            &payload.codicil,
            provenance,
            created_at,
        )
        .await
    }
}

fn opens<G: SessionGraph>(snapshot: &G::Snapshot, what: &str) -> Result<()> {
    G::from_snapshot(snapshot, false)
        .map(|_| ())
        .map_err(|error| Error::new(format!("invalid {what}snapshot: {error}")))
}

pub async fn load_profiled_graph_codicil_sealed_with<G: SessionGraph>(
    store: &mut dyn Store,
    sealer: Option<&dyn PayloadSealer>,
    hook: &CodicilHook<G>,
    id: ManifestId,
) -> Result<Option<ProfiledGraphCodicil<G>>> {
    let Some(manifest) = load_manifest(store, id).await? else {
        return Ok(None);
    };
    if manifest.schema == schema(hook.profiled_schema) {
        let payload: Option<ProfiledGraphCodicil<G>> =
            load_payload(store, sealer, hook.profiled_schema, id).await?;
        if let Some(input) = &payload {
            opens::<G>(&input.codicil.snapshot, "graph codicil ")?;
        }
        return Ok(payload);
    }
    if manifest.schema == schema(hook.v3_profiled_schema) {
        let payload: Option<ProfiledGraphCodicil<G>> =
            load_payload(store, sealer, hook.v3_profiled_schema, id).await?;
        if let Some(input) = &payload {
            opens::<G>(&input.codicil.snapshot, "v3 graph codicil ")?;
        }
        return Ok(payload);
    }
    for (schema_id, what) in [
        (hook.graph_schema, "graph codicil "),
        (hook.v2_schema, "v2 graph codicil "),
    ] {
        if manifest.schema == schema(schema_id) {
            let payload: Option<GraphCodicil<G>> =
                load_payload(store, sealer, schema_id, id).await?;
            if let Some(codicil) = &payload {
                opens::<G>(&codicil.snapshot, what)?;
            }
            return Ok(payload.map(|codicil| ProfiledGraphCodicil {
                codicil,
                placement: None,
            }));
        }
    }
    if manifest.schema == schema(hook.v1_schema) {
        return Err(Error::new(format!(
            "codicil {id} is in an old form this build does not read ({BARE_SNAPSHOT}); \
             it is left as it is"
        )));
    }
    Err(Error::new(format!(
        "manifest {} is not a graph codicil",
        id
    )))
}
