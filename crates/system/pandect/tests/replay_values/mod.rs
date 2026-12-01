// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use std::sync::Barrier;

use mere::rules::{EvalOptions, ValidatedRuleSet};
use muniment::Backend;
use oxrdf::Term;
use pandect::{GraphSession, SessionError};

use super::*;

const VALUES: &str = "RULE <urn:p6:stamp> {
    <urn:stamp> <urn:first> ?first ; <urn:second> ?second ; <urn:when> ?time ; <urn:text> ?text
} WHERE {
    SET (?time := NOW()) SET (?first := UUID()) SET (?second := UUID()) SET (?text := STRUUID())
}";

async fn values(
    session: &GraphSession<DirectoryBackend, Surface>,
    pin: &PinnedView<Surface>,
    rules: &ValidatedRuleSet,
) -> Result<BTreeMap<String, Term>, SessionError> {
    let (key, data) = session
        .materialize_pin_rules(pin, rules, &EvalOptions::default())
        .await?;
    let values: BTreeMap<_, _> = data
        .derived_view(&key)
        .unwrap()
        .quads()
        .filter(|q| q.subject == NamedNode::new_unchecked("urn:stamp").into())
        .map(|q| (q.predicate.as_str().to_owned(), q.object))
        .collect();
    Ok(values)
}

#[test]
fn evaluation_failure_and_a_pure_read_leave_the_replay_slot_empty() {
    pollster::block_on(async {
        let root = tempfile::tempdir().unwrap();
        let store = DirectoryBackend::open(root.path()).unwrap();
        let sessions = MereSessions::<_, Surface>::new_with(store.clone());
        let id = sessions
            .mint(Author::person("replay"), None)
            .await
            .unwrap()
            .session_id;
        let writer = sessions.open_with(id).await.unwrap();
        let observer = sessions.open_with(id).await.unwrap().observe();
        let pin = writer.pin(writer.journal().live_cursor()).unwrap();
        let rules = rules::admit(VALUES, None).unwrap();
        let limits = EvalOptions {
            max_passes_per_stratum: 0,
        };
        assert!(matches!(
            writer.materialize_pin_rules(&pin, &rules, &limits).await,
            Err(SessionError::Validation(_))
        ));
        assert!(matches!(
            values(&observer, &pin, &rules).await,
            Err(SessionError::Observing(_))
        ));
        let pure = rules::admit(
            "RULE { <urn:stamp> <urn:source> <urn:page> } WHERE {}",
            None,
        )
        .unwrap();
        assert_eq!(
            values(&observer, &pin, &pure).await.unwrap()["urn:source"],
            Term::from(NamedNode::new_unchecked("urn:page"))
        );
        assert!(
            store
                .list(&format!("sessions/{}/rule-replay/", id.as_uuid()))
                .await
                .unwrap()
                .is_empty()
        );
    });
}

#[test]
fn concurrent_first_evaluations_and_a_directory_reopen_reproduce_the_original_values() {
    let root = tempfile::tempdir().unwrap();
    let backend = DirectoryBackend::open(root.path()).unwrap();
    let sessions = MereSessions::<_, Surface>::new_with(backend.clone());
    let id = pollster::block_on(sessions.mint(Author::person("replay"), None))
        .unwrap()
        .session_id;
    let start = Barrier::new(2);
    let evaluate = || {
        let session = pollster::block_on(sessions.open_with(id)).unwrap();
        let pin = session.pin(session.journal().live_cursor()).unwrap();
        let rules = rules::admit(VALUES, None).unwrap();
        start.wait();
        let observed = pollster::block_on(values(&session, &pin, &rules)).unwrap();
        (pin.revision_identity(), observed)
    };
    let ((revision, original), (again, concurrent)) = std::thread::scope(|threads| {
        let worker = threads.spawn(evaluate);
        (evaluate(), worker.join().unwrap())
    });
    assert_eq!(revision, again);
    assert_eq!(original, concurrent);
    assert_eq!(original.len(), 4);
    let uuid = |predicate: &str| match &original[predicate] {
        Term::NamedNode(term) => {
            Uuid::parse_str(term.as_str().strip_prefix("urn:uuid:").unwrap()).unwrap()
        },
        Term::Literal(term) => Uuid::parse_str(term.value()).unwrap(),
        term => panic!("expected a UUID, found {term}"),
    };
    let first = uuid("urn:first");
    let second = uuid("urn:second");
    let text = uuid("urn:text");
    assert!(first != second && first != text && second != text);
    assert!(
        matches!(&original["urn:when"], Term::Literal(time) if time.datatype() == oxrdf::vocab::xsd::DATE_TIME)
    );
    let mut writer = pollster::block_on(sessions.open_with(id)).unwrap();
    writer
        .edit_now(Author::person("replay"), |graph| {
            graph.show(Uuid::from_u128(8), PAGE)
        })
        .unwrap();
    pollster::block_on(writer.flush(UNIX_EPOCH)).unwrap();
    drop(writer);
    drop(sessions);
    drop(backend);

    pollster::block_on(async {
        let store = DirectoryBackend::open(root.path()).unwrap();
        let sessions = MereSessions::<_, Surface>::new_with(store.clone());
        let writer = sessions.open_with(id).await.unwrap();
        let reader = sessions.open_with(id).await.unwrap().observe();
        let rules = rules::admit(VALUES, None).unwrap();
        let pin = reader.pin(revision.cursor).unwrap();
        assert_eq!(pin.revision_identity(), revision);
        assert_eq!(values(&reader, &pin, &rules).await.unwrap(), original);
        let later = writer.pin(writer.journal().live_cursor()).unwrap();
        assert_ne!(later.cursor(), revision.cursor);
        let later_values = values(&writer, &later, &rules).await.unwrap();
        assert_ne!(later_values["urn:first"], original["urn:first"]);
        let prefix = format!("sessions/{}/rule-replay/", id.as_uuid());
        let slots = store.list(&prefix).await.unwrap();
        assert_eq!(slots.len(), 2);
        let original_slot = slots
            .iter()
            .find(|slot| slot.contains(pin.digest()))
            .unwrap();
        store
            .put(original_slot, br#"{"version":"unknown"}"#)
            .await
            .unwrap();
        assert!(matches!(
            values(&writer, &pin, &rules).await,
            Err(SessionError::Corrupt(_))
        ));
        assert_eq!(
            store.get(original_slot).await.unwrap().as_deref(),
            Some(br#"{"version":"unknown"}"#.as_slice())
        );
        let other_id = sessions
            .mint(Author::person("other"), None)
            .await
            .unwrap()
            .session_id;
        let other = sessions.open_with(other_id).await.unwrap();
        assert!(matches!(
            values(&other, &pin, &rules).await,
            Err(SessionError::Validation(_))
        ));
    });
}
