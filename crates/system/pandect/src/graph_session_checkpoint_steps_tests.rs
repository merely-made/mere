use std::cell::Cell;

use muniment::{Hash, MemoryBackend};
use serde_json::json;

use super::*;
use crate::test_surface::{Surface, show_edits};

type Sessions = MereSessions<MemoryBackend, Surface>;
type Session = GraphSession<MemoryBackend, Surface>;

fn person() -> Author {
    Author::person("checkpoint")
}

async fn show(session: &mut Session, page: u128) {
    let (_, edits) = show_edits(Uuid::from_u128(page), &format!("https://{page}.test/"));
    session.apply(person(), edits).await.unwrap();
}

async fn session(sessions: &Sessions, pages: u128) -> Session {
    let mut session = sessions.begin_recorded_with(person(), None);
    for page in 1..=pages {
        show(&mut session, page).await;
        let text = json!({ "text": "a \"quoted\" café, ".repeat(200), "at": page as u64 });
        session
            .edit_now(person(), |graph| {
                graph.set_facet(Uuid::from_u128(page), "web.text", text)
            })
            .unwrap();
    }
    session.flush(SystemTime::UNIX_EPOCH).await.unwrap();
    session
}

fn whole(graph: &Surface) -> (serde_json::Value, serde_json::Value) {
    (
        serde_json::to_value(graph.to_snapshot()).unwrap(),
        serde_json::to_value(graph.facets()).unwrap(),
    )
}

async fn stored(session: &Session) -> Option<Checkpoint> {
    read(&session.slots, &session.keys.at(CHECKPOINT))
        .await
        .unwrap()
}

#[test]
fn facets_written_in_steps_join_into_the_file_one_write_makes() {
    pollster::block_on(async {
        let sessions = Sessions::new_with(MemoryBackend::new());
        let session = session(&sessions, 90).await;
        let rests = Cell::new(0);
        let rest = async || rests.set(rests.get() + 1);

        let facets = session.graph().facets();
        let bytes = facets_json(facets, &rest).await.unwrap();
        assert_eq!(bytes, serde_json::to_vec(facets).unwrap());
        assert!(rests.get() >= 3, "{} rests in {}", rests.get(), bytes.len());

        let none = NodeFacetStore::default();
        let bytes = facets_json(&none, &rest).await.unwrap();
        assert_eq!(bytes, serde_json::to_vec(&none).unwrap());
    });
}

#[test]
fn contents_hashed_in_steps_have_the_digest_of_both_parts_framed() {
    let part = |len: usize| (0..len).map(|n| (n % 251) as u8).collect::<Vec<u8>>();
    for (graph, facets) in [(0, 0), (1, 0), (STEP_BYTES, 3), (7, 2 * STEP_BYTES + 5)] {
        let (graph, facets) = (part(graph), part(facets));
        let mut framed = Vec::new();
        for bytes in [&graph, &facets] {
            framed.extend((bytes.len() as u64).to_le_bytes());
            framed.extend(bytes);
        }
        assert_eq!(
            contents_digest(&graph, &facets),
            Hash::of(&framed).to_hex()
        );
    }
}

#[test]
fn a_checkpoint_written_ahead_opens_with_the_changes_after_it() {
    pollster::block_on(async {
        let sessions = Sessions::new_with(MemoryBackend::new());
        let mut session = session(&sessions, 40).await;
        let entries = session.journal().len() as u64;

        session.set_checkpoint_interval(2 * entries + 1);
        assert!(!session.checkpoint_ahead(async || {}).await.unwrap());
        assert!(stored(&session).await.is_none(), "not half the interval yet");

        session.set_checkpoint_interval(2 * entries);
        assert!(session.checkpoint_ahead(async || {}).await.unwrap());
        assert_eq!(stored(&session).await.unwrap().cursor, Seq(entries));
        let point = session.replay_point_for(Seq(entries)).unwrap();
        assert_eq!(point.cursor(), Seq(entries));
        assert_eq!(whole(point.graph()), whole(session.graph()));
        assert!(!session.checkpoint_ahead(async || {}).await.unwrap());

        show(&mut session, 99).await;
        let reopened = sessions.open_with(session.id()).await.unwrap();
        assert_eq!(reopened.checkpointed, Seq(entries));
        assert_eq!(whole(reopened.graph()), whole(session.graph()));
    });
}

#[test]
fn unstored_changes_wait_for_their_own_write_before_a_checkpoint() {
    pollster::block_on(async {
        let sessions = Sessions::new_with(MemoryBackend::new());
        let mut session = session(&sessions, 5).await;
        session.set_checkpoint_interval(2);
        session
            .edit_now(person(), |graph| {
                graph.show(Uuid::from_u128(6), "https://6.test/")
            })
            .unwrap();
        assert!(!session.checkpoint_ahead(async || {}).await.unwrap());
        assert!(stored(&session).await.is_none());
    });
}

#[test]
fn a_checkpoint_is_dropped_when_another_view_wrote_between_its_steps() {
    pollster::block_on(async {
        let sessions = Sessions::new_with(MemoryBackend::new());
        let mut session = session(&sessions, 5).await;
        session.set_checkpoint_interval(2);
        let other = Cell::new(Some(sessions.open_with(session.id()).await.unwrap()));
        let written = session
            .checkpoint_ahead(async || {
                if let Some(mut other) = other.take() {
                    show(&mut other, 77).await;
                }
            })
            .await;
        assert!(matches!(written, Err(SessionError::Validation(_))));
        assert!(stored(&session).await.is_none());
        assert_eq!(session.checkpointed, Seq(0));
        let reopened = sessions.open_with(session.id()).await.unwrap();
        assert!(reopened.graph().shown(Uuid::from_u128(77)).is_some());
    });
}
