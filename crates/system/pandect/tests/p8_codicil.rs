// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Codicils over the D245 surface (engine split D265, D266): saved and opened
//! through an installed hook naming the surface's own schemas.

mod support;

use eidetic::Timestamp;
use mere::model::{Author, ResourceNode};
use mere::session::SessionGraph;
use muniment::MemoryBackend;
use pandect::graph_codicil::{
    CodicilHook, GRAPH_SNAPSHOT_SCHEMA_ID, LEGACY_GRAPH_SNAPSHOT_SCHEMA_ID,
    PROFILED_GRAPH_SNAPSHOT_SCHEMA_ID, RedactionPolicy, V2_GRAPH_SNAPSHOT_SCHEMA_ID,
    V3_PROFILED_GRAPH_SNAPSHOT_SCHEMA_ID, list_graph_codicils_with,
    load_profiled_graph_codicil_sealed_with, open_codicil_as_session_sealed_with,
    save_graph_snapshot_codicil_sealed_with,
};
use pandect::{MereSessions, SessionError};
use uuid::Uuid;

use support::{CODICIL as SURFACE, Surface};

/// A hook naming Mere's own graph schemas over the surface: the control
/// that another hook's schemas neither read nor list the surface's codicil.
static FOREIGN: CodicilHook<Surface> = CodicilHook {
    graph_schema: GRAPH_SNAPSHOT_SCHEMA_ID,
    profiled_schema: PROFILED_GRAPH_SNAPSHOT_SCHEMA_ID,
    v3_profiled_schema: V3_PROFILED_GRAPH_SNAPSHOT_SCHEMA_ID,
    v2_schema: V2_GRAPH_SNAPSHOT_SCHEMA_ID,
    v1_schema: LEGACY_GRAPH_SNAPSHOT_SCHEMA_ID,
    redact: |_, _| {},
};

#[test]
fn a_codicil_saves_and_opens_through_an_installed_hook() {
    pollster::block_on(async {
        let mut store = MemoryBackend::new();
        let mut graph = Surface::default();
        let shown = Uuid::from_u128(0xf1);
        graph.show(shown, "https://p8.test/codicil");
        let id = save_graph_snapshot_codicil_sealed_with(
            &mut store,
            None,
            &SURFACE,
            graph.to_snapshot(),
            graph.facets().clone(),
            RedactionPolicy::default(),
            Timestamp(1),
        )
        .await
        .unwrap();
        let opened = open_codicil_as_session_sealed_with(&mut store, None, &SURFACE, id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(opened.to_snapshot(), graph.to_snapshot());
        let listed = list_graph_codicils_with(&mut store, &SURFACE)
            .await
            .unwrap();
        assert_eq!(listed.iter().map(|m| m.id).collect::<Vec<_>>(), [id]);

        // A session opens from it through the sessions' installed hook.
        let author = Author::person("p8-codicil");
        let sessions = MereSessions::<_, Surface>::new_with(store.clone()).with_codicil(&SURFACE);
        let manifest = sessions
            .open_codicil_checked_with(id, author.clone(), |graph| {
                graph.shown(shown).map(|_| ()).ok_or("nothing shown".into())
            })
            .await
            .unwrap();
        assert!(manifest.codicil_read_only);
        let session = sessions.open_with(manifest.session_id).await.unwrap();
        assert_eq!(
            session.graph().shown(shown),
            Some(ResourceNode::for_term("https://p8.test/codicil").id())
        );

        // Controls: sessions with no hook refuse; Mere's own schemas do not
        // name the surface's codicil, nor list it.
        let bare = MereSessions::<_, Surface>::new_with(store.clone())
            .open_codicil_checked_with(id, author, |_| Ok(()))
            .await;
        assert!(
            matches!(&bare, Err(SessionError::Validation(why)) if why.contains("no codicil hook")),
            "{bare:?}"
        );
        let foreign =
            load_profiled_graph_codicil_sealed_with(&mut store, None, &FOREIGN, id)
                .await
                .unwrap_err();
        assert!(
            foreign.to_string().contains("is not a graph codicil"),
            "{foreign}"
        );
        assert!(
            list_graph_codicils_with(&mut store, &FOREIGN)
                .await
                .unwrap()
                .is_empty()
        );
    });
}

/// A hook stores exactly what eidetic's typed layer stores under the hook's
/// schema (D266): the same manifest and blob, byte for byte.
#[test]
fn a_hook_stores_what_the_typed_layer_stored() {
    use eidetic::{
        ManifestId, PrivacyClass, ProvenanceOrigin, ProvenanceRecord, SchemaRef, TrustEnvelope,
        TypedPayload, save_typed_sealed,
    };
    use muniment::Backend;
    use pandect::graph_codicil::GraphCodicil;
    use serde::{Deserialize, Serialize};

    /// The surface's codicil as a typed payload under the hook's schema.
    #[derive(Serialize, Deserialize)]
    #[serde(transparent)]
    struct Typed(GraphCodicil<Surface>);

    impl TypedPayload for Typed {
        fn schema_ref() -> SchemaRef {
            SchemaRef::from_id(ManifestId::of_blob(SURFACE.graph_schema))
        }
    }

    async fn contents(store: &MemoryBackend) -> Vec<(String, Vec<u8>)> {
        let mut out = Vec::new();
        for key in store.list("").await.unwrap() {
            out.push((key.clone(), store.get(&key).await.unwrap().unwrap()));
        }
        out.sort();
        out
    }

    pollster::block_on(async {
        let mut graph = Surface::default();
        graph.show(Uuid::from_u128(0xf2), "https://p8.test/typed-codicil");
        let at = Timestamp(5);
        let mut hooked = MemoryBackend::new();
        let id = save_graph_snapshot_codicil_sealed_with(
            &mut hooked,
            None,
            &SURFACE,
            graph.to_snapshot(),
            graph.facets().clone(),
            RedactionPolicy::include_all(),
            at,
        )
        .await
        .unwrap();
        let mut typed = MemoryBackend::new();
        let provenance = ProvenanceRecord {
            origin: ProvenanceOrigin::Generated,
            upstream: Vec::new(),
            tooling: Some(format!(
                "pandect/graph-codicil@{}",
                env!("CARGO_PKG_VERSION")
            )),
            generated_at: at,
        };
        let typed_id = save_typed_sealed(
            &mut typed,
            None,
            &Typed(GraphCodicil {
                snapshot: graph.to_snapshot(),
                facets: graph.facets().clone(),
                sessions: Vec::new(),
            }),
            Vec::new(),
            PrivacyClass::LocalOnly,
            provenance,
            TrustEnvelope::self_asserted(),
            at,
        )
        .await
        .unwrap();
        assert_eq!(id, typed_id);
        assert_eq!(contents(&hooked).await, contents(&typed).await);
        // Control: another moment's save is another manifest.
        let mut later = MemoryBackend::new();
        save_graph_snapshot_codicil_sealed_with(
            &mut later,
            None,
            &SURFACE,
            graph.to_snapshot(),
            graph.facets().clone(),
            RedactionPolicy::include_all(),
            Timestamp(6),
        )
        .await
        .unwrap();
        assert_ne!(contents(&later).await, contents(&typed).await);
    });
}

/// A bare-snapshot codicil under the hook's v1 schema is an old form
/// (graphshell long-runs D88, C-M4): listed, refused by name on load and on
/// open, and left in the store as it is.
#[test]
fn a_bare_snapshot_codicil_is_refused_by_name() {
    use eidetic::{
        ManifestId, PrivacyClass, ProvenanceOrigin, ProvenanceRecord, SchemaRef, TrustEnvelope,
        TypedPayload, save_typed_sealed,
    };
    use muniment::Backend;
    use serde::{Deserialize, Serialize};

    #[derive(Serialize, Deserialize)]
    #[serde(transparent)]
    struct Bare(<Surface as SessionGraph>::Snapshot);

    impl TypedPayload for Bare {
        fn schema_ref() -> SchemaRef {
            SchemaRef::from_id(ManifestId::of_blob(SURFACE.v1_schema))
        }
    }

    pollster::block_on(async {
        let mut graph = Surface::default();
        graph.show(Uuid::from_u128(0xf3), "https://p8.test/bare-codicil");
        let mut store = MemoryBackend::new();
        let id = save_typed_sealed(
            &mut store,
            None,
            &Bare(graph.to_snapshot()),
            Vec::new(),
            PrivacyClass::LocalOnly,
            ProvenanceRecord {
                origin: ProvenanceOrigin::Generated,
                upstream: Vec::new(),
                tooling: None,
                generated_at: Timestamp(1),
            },
            TrustEnvelope::self_asserted(),
            Timestamp(1),
        )
        .await
        .unwrap();
        let before = store.list("").await.unwrap();
        let listed = list_graph_codicils_with(&mut store, &SURFACE)
            .await
            .unwrap();
        assert_eq!(listed.iter().map(|m| m.id).collect::<Vec<_>>(), [id]);
        let refused = load_profiled_graph_codicil_sealed_with(&mut store, None, &SURFACE, id)
            .await
            .unwrap_err()
            .to_string();
        assert!(
            refused.contains(&format!(
                "codicil {id} is in an old form this build does not read ({}); it is left as it is",
                pandect::graph_codicil::BARE_SNAPSHOT
            )),
            "{refused}"
        );
        assert!(
            open_codicil_as_session_sealed_with(&mut store, None, &SURFACE, id)
                .await
                .is_err()
        );
        assert_eq!(store.list("").await.unwrap(), before, "left as it is");
    });
}
