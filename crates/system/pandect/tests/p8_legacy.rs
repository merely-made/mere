// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! A session holding a legacy translation, or only its legacy placement, is
//! an old form (long-runs D78), as is a manifest holding the host's fields at
//! the top level (D88, B-M1) and a view state with no schema (B-M2): open
//! refuses it by name, leaves its files as
//! they are, and never reads it as empty.

mod support;

use std::time::UNIX_EPOCH;

use mere::model::Author;
use muniment::{Backend, MemoryBackend};
use pandect::{MereSessions, SessionError, SessionId};
use support::Surface;
use uuid::Uuid;

type Sessions = MereSessions<MemoryBackend, Surface>;

const RECEIPT: &str = "legacy-translation.json";
const PLACEMENT: &str = "placement.json";

/// What a legacy session stored beside its journal: its placement, and the
/// receipt translating its first entries. The receipt's body is never read.
const LEGACY_PLACEMENT: &str =
    r#"{"baseline":"legacy-surface-v1","legacy_journal_until":1,"origins":[]}"#;
const LEGACY_RECEIPT: &str = r#"{"version":1,"entry_effects":[[]]}"#;

fn key(id: SessionId, file: &str) -> String {
    format!("sessions/{}/{file}", id.as_uuid())
}

/// A stored session with one shown node, then given `files`.
async fn session_with(backend: &MemoryBackend, files: &[(&str, &str)]) -> SessionId {
    let sessions = Sessions::new_with(backend.clone());
    let mut baseline = Surface::default();
    baseline.show(Uuid::from_u128(0x5b), "https://p8.test/baseline");
    let mut session = sessions.begin_with(Author::person("p8-legacy"), Some(baseline));
    let id = session.id();
    session.flush(UNIX_EPOCH).await.unwrap();
    drop(session);
    for (file, body) in files {
        backend.put(&key(id, file), body.as_bytes()).await.unwrap();
    }
    id
}

/// Open `id` and return the refusal's text, checking `file` is left as it was.
async fn refusal(backend: &MemoryBackend, id: SessionId, file: &str, body: &str) -> String {
    let opened = Sessions::new_with(backend.clone()).open_with(id).await;
    let why = match opened {
        Err(SessionError::Corrupt(why)) => why,
        Err(other) => panic!("refused as {other:?}"),
        Ok(session) => panic!(
            "opened, showing {:?}",
            session.graph().shown(Uuid::from_u128(0x5b))
        ),
    };
    assert_eq!(
        backend.get(&key(id, file)).await.unwrap().as_deref(),
        Some(body.as_bytes()),
        "the old file is left as it is"
    );
    why
}

#[test]
fn a_legacy_translation_is_refused_by_name() {
    pollster::block_on(async {
        let backend = MemoryBackend::new();
        let id = session_with(
            &backend,
            &[(PLACEMENT, LEGACY_PLACEMENT), (RECEIPT, LEGACY_RECEIPT)],
        )
        .await;
        assert_eq!(
            refusal(&backend, id, RECEIPT, LEGACY_RECEIPT).await,
            format!(
                "{} is in an old form this build does not read (a legacy translation \
                 receipt); it is left as it is",
                key(id, RECEIPT)
            )
        );
        // A receipt with no legacy placement is refused the same way.
        let alone = session_with(&backend, &[(RECEIPT, LEGACY_RECEIPT)]).await;
        assert!(
            refusal(&backend, alone, RECEIPT, LEGACY_RECEIPT)
                .await
                .starts_with(&format!("{} is in an old form", key(alone, RECEIPT)))
        );
        // Control: the same session without the old files opens.
        let current = session_with(&backend, &[]).await;
        let session = Sessions::new_with(backend).open_with(current).await.unwrap();
        assert_eq!(
            session.graph().shown(Uuid::from_u128(0x5b)),
            Some(mere::model::ResourceNode::for_term("https://p8.test/baseline").id())
        );
    });
}

#[test]
fn a_legacy_placement_without_its_receipt_is_refused_by_name() {
    pollster::block_on(async {
        let backend = MemoryBackend::new();
        let id = session_with(&backend, &[(PLACEMENT, LEGACY_PLACEMENT)]).await;
        assert_eq!(
            refusal(&backend, id, PLACEMENT, LEGACY_PLACEMENT).await,
            format!(
                "{} is in an old form this build does not read (the legacy-surface-v1 \
                 placement); it is left as it is",
                key(id, PLACEMENT)
            )
        );
    });
}

#[test]
fn a_manifest_with_host_fields_at_the_top_level_is_refused_by_name() {
    pollster::block_on(async {
        let backend = MemoryBackend::new();
        let id = session_with(&backend, &[]).await;
        let file = "manifest.json";
        let stored = backend.get(&key(id, file)).await.unwrap().unwrap();
        let mut manifest: serde_json::Value = serde_json::from_slice(&stored).unwrap();
        manifest["engine_profile"] = "SessionScoped".into();
        let old = serde_json::to_string(&manifest).unwrap();
        backend.put(&key(id, file), old.as_bytes()).await.unwrap();
        assert_eq!(
            refusal(&backend, id, file, &old).await,
            format!(
                "{} is in an old form this build does not read ({}); it is left as it is",
                key(id, file),
                pandect::HOST_FIELDS_AT_TOP_LEVEL
            )
        );
    });
}

#[test]
fn a_view_state_with_no_schema_is_refused_by_name() {
    pollster::block_on(async {
        let backend = MemoryBackend::new();
        let file = "views/p8/main.json";
        let old = r#"{"hidden_relations":[],"focus":"n1"}"#;
        let id = session_with(&backend, &[(file, old)]).await;
        assert_eq!(
            refusal(&backend, id, file, old).await,
            format!(
                "{} is in an old form this build does not read ({}); it is left as it is",
                key(id, file),
                pandect::UNTAGGED_VIEW_STATE
            )
        );
        // Control: the same view tagged opens.
        let tagged = r#"{"schema":"p8.view/v1","value":{"focus":"n1"}}"#;
        let current = session_with(&backend, &[(file, tagged)]).await;
        assert!(Sessions::new_with(backend).open_with(current).await.is_ok());
    });
}
