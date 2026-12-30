#![cfg(not(target_arch = "wasm32"))]

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use mere::model::Author;
use mere::projection::resource_quads;
use mere::session::{ChangeSet, LeftReason, SessionGraph};
use mere_test_surface::Surface;
use muniment::MemoryBackend;
use oxrdf::{NamedNode, NamedOrBlankNode};
use pandect::authoring::{Refusal, Statements, assertion, checked_edits};
use pandect::{GraphSession, MereSessions};

type Session = GraphSession<MemoryBackend, Surface>;
fn at() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(12345)
}
fn relation(destination: &str) -> ChangeSet {
    assertion("urn:test:note", "urn:test:cites", destination).unwrap()
}
fn ada() -> Author {
    Author::person("urn:test:ada")
}
fn grant(session: &Session, batch: &ChangeSet) -> Statements {
    Statements::capture(session, ada(), batch.clone()).unwrap()
}
fn present(session: &Session, batch: &ChangeSet) -> bool {
    resource_quads(session.graph().resources()).any(|q| q == batch.asserted[0])
}

#[test]
fn review_and_commit_follow_session_admission_history_and_reopen() {
    pollster::block_on(async {
        let sessions = MereSessions::<_, Surface>::new_with(MemoryBackend::new());
        let id = sessions.mint(ada(), None).await.unwrap().session_id;
        let mut session = sessions.open_with(id).await.unwrap();
        let batch = relation("urn:test:source");
        let choice = grant(&session, &batch);
        let before = session.revision();
        choice.check(&session, &batch, at()).unwrap();
        assert_eq!(session.revision(), before);
        assert!(!present(&session, &batch));
        let mut denied = session
            .detached_candidate()
            .with_admission_validator(Arc::new(|_, _| Err("denied by owner".into())));
        assert!(matches!(
            choice.check(&denied, &batch, at()),
            Err(Refusal::Session(_))
        ));
        assert!(choice.transact(&mut denied, &batch, at()).await.is_err());
        assert_eq!(denied.revision(), before);
        let mut observing = session.detached_candidate().observe();
        assert!(choice.apply(&mut observing, &batch, at()).is_err());
        assert!(matches!(
            choice.apply(&mut session, &relation("urn:test:other"), at()),
            Err(Refusal::OutsideGrant)
        ));
        let result = choice.transact(&mut session, &batch, at()).await.unwrap();
        assert_eq!(result.revision, before + 1);
        assert_eq!(session.revision(), result.revision);
        assert!(present(&session, &batch));
        assert!(matches!(
            choice.apply(&mut session, &batch, at()),
            Err(Refusal::Stale)
        ));
        let newer = grant(&session, &batch);
        let mut reopened = sessions.open_with(id).await.unwrap();
        assert!(matches!(
            newer.check(&reopened, &batch, at()),
            Err(Refusal::Stale)
        ));
        assert!(present(&reopened, &batch));
        reopened.transact_history(ada(), false, at()).await.unwrap();
        assert!(!present(&reopened, &batch));
        reopened.transact_history(ada(), true, at()).await.unwrap();
        assert!(present(&reopened, &batch));
    });
}

#[test]
fn all_legal_edits_stay_unapplied_when_other_authors_still_assert_a_statement() {
    let mut session =
        MereSessions::<_, Surface>::new_with(MemoryBackend::new()).begin_with(ada(), None);
    let held = relation("urn:test:held");
    let fresh = relation("urn:test:fresh");
    for author in [ada(), Author::person("urn:test:ben")] {
        Statements::capture(&session, author, held.clone())
            .unwrap()
            .apply(&mut session, &held, at())
            .unwrap();
    }
    let mixed = ChangeSet {
        withdrawn: held.asserted.clone(),
        ..fresh.clone()
    };
    let offer = grant(&session, &mixed);
    let before = (session.revision(), session.changes().len());
    assert!(matches!(
        offer.check(&session, &mixed, at()),
        Err(Refusal::Incomplete { .. })
    ));
    let Err(Refusal::Incomplete { statements, .. }) = offer.apply(&mut session, &mixed, at())
    else {
        panic!("partial write accepted")
    };
    assert!(
        matches!(&statements[0].reason,LeftReason::AssertedByOthers(others) if others==&["urn:test:ben"])
    );
    assert!(!present(&session, &fresh));
    assert!(present(&session, &held));
    assert_eq!((session.revision(), session.changes().len()), before);
    // The rejected batch did not even remove Ada's assertion.
    let reason = offer
        .apply(&mut session, &mixed, at())
        .unwrap_err()
        .to_string();
    assert!(reason.contains("urn:test:ben"));
}

#[test]
fn exact_statement_and_independent_named_graph_permissions_are_required() {
    let mut session =
        MereSessions::<_, Surface>::new_with(MemoryBackend::new()).begin_with(ada(), None);
    let graph: NamedOrBlankNode = NamedNode::new("urn:test:notes").unwrap().into();
    let mut create = relation("urn:test:source");
    create.asserted[0].graph_name = graph.clone().into();
    let only_statement = grant(&session, &create);
    assert_eq!(
        only_statement.check(&session, &create, at()),
        Err(Refusal::OutsideGrant)
    );
    create.graphs_created.push(graph.clone());
    assert_eq!(
        only_statement.check(&session, &create, at()),
        Err(Refusal::OutsideGrant)
    );
    let empty = ChangeSet {
        graphs_created: vec![graph.clone()],
        ..Default::default()
    };
    assert!(matches!(
        grant(&session, &empty).check(&session, &empty, at()),
        Err(Refusal::Incomplete { .. })
    ));
    grant(&session, &create)
        .apply(&mut session, &create, at())
        .unwrap();
    assert!(present(&session, &create));
    let mut drop = ChangeSet {
        withdrawn: create.asserted.clone(),
        ..Default::default()
    };
    let only_statement = grant(&session, &drop);
    assert_eq!(
        only_statement.check(&session, &drop, at()),
        Err(Refusal::OutsideGrant)
    );
    drop.graphs_dropped.push(graph);
    assert_eq!(
        only_statement.check(&session, &drop, at()),
        Err(Refusal::OutsideGrant)
    );
    let allowed = grant(&session, &drop);
    let incomplete = ChangeSet {
        graphs_dropped: drop.graphs_dropped.clone(),
        ..Default::default()
    };
    assert!(allowed.check(&session, &incomplete, at()).is_err());
    allowed.apply(&mut session, &drop, at()).unwrap();
    assert!(!present(&session, &create));
}

#[test]
fn canvas_lowering_rechecks_the_resource_revision_and_refuses_conflicting_rows() {
    let resources = mere::ResourceGraph::new();
    let batch = relation("urn:test:source");
    let select = |version, allowed: &ChangeSet, requested: &ChangeSet| {
        checked_edits(&resources, version, &ada(), allowed, requested, None)
    };
    assert_eq!(select(0, &batch, &batch), Err(Refusal::Stale));
    assert!(
        select(resources.version(), &batch, &batch)
            .unwrap()
            .asserted
            == 1
    );
    let mut duplicate = batch.clone();
    duplicate.asserted.extend(batch.asserted.clone());
    assert!(select(resources.version(), &duplicate, &duplicate).is_err());
    let opposing = ChangeSet {
        withdrawn: batch.asserted.clone(),
        ..batch.clone()
    };
    assert!(select(resources.version(), &opposing, &opposing).is_err());
}
