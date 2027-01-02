#![cfg(not(target_arch = "wasm32"))]

mod support;

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use mere::dataset::{IndexedDataset, View};
use mere::model::{Author, JournalDelta};
use mere::query::{UpdateOptions, UpdateStep, sparql_update_on};
use mere::reifier::statement_id_from_reifier;
use mere::session::{ChangeEdits, ChangeSet, LeftReason, SessionGraph};
use muniment::MemoryBackend;
use oxrdf::{GraphName, NamedNode, NamedOrBlankNode, Quad, Term};
use pandect::{GraphSession, MereSessions, SessionId};
use support::Surface;

type Sessions = MereSessions<MemoryBackend, Surface>;
type Session = GraphSession<MemoryBackend, Surface>;

const AT_MS: u64 = 1_700_000_000_000;

fn ada() -> Author {
    Author::person("https://people.test/ada")
}

fn ben() -> Author {
    Author::person("https://people.test/ben")
}

async fn minted() -> (Sessions, SessionId, Session) {
    let sessions = Sessions::new_with(MemoryBackend::new());
    let id = sessions.mint(ada(), None).await.unwrap().session_id;
    let session = sessions.open_with(id).await.unwrap();
    (sessions, id, session)
}

fn changes(session: &GraphSession<impl muniment::Backend, Surface>, update: &str) -> ChangeSet {
    let dataset = IndexedDataset::for_graph(session.graph());
    let options = UpdateOptions {
        base_iri: Some("https://update.test/".into()),
        ..UpdateOptions::default()
    };
    match sparql_update_on(Arc::new(dataset), update, options).unwrap() {
        UpdateStep::Ready(changes) => changes,
        UpdateStep::Needs(paused) => panic!("still waiting for {:?}", paused.request()),
    }
}

async fn apply(
    session: &mut GraphSession<impl muniment::Backend + Clone, Surface>,
    author: Author,
    changes: &ChangeSet,
) -> ChangeEdits {
    let outcome = changes.edits(session.graph().resources(), &author, Some(AT_MS));
    let edits = outcome.edits.iter().cloned();
    let at = UNIX_EPOCH + Duration::from_millis(AT_MS);
    session
        .transact_deltas(author, edits.map(JournalDelta::Resource).collect(), at)
        .await
        .unwrap();
    outcome
}

fn named(iri: String) -> NamedNode {
    NamedNode::new(iri).unwrap()
}

fn recorded(quad: &Quad) -> Quad {
    let iri = |label: &str| named(format!("urn:mere:bnode:change:{label}"));
    let mut quad = quad.clone();
    if let NamedOrBlankNode::BlankNode(node) = &quad.subject {
        quad.subject = iri(node.as_str()).into();
    }
    if let Term::BlankNode(node) = &quad.object {
        quad.object = iri(node.as_str()).into();
    }
    if let GraphName::BlankNode(node) = &quad.graph_name {
        quad.graph_name = iri(node.as_str()).into();
    }
    quad
}

fn is_metadata(quad: &Quad) -> bool {
    match &quad.subject {
        NamedOrBlankNode::NamedNode(node) => {
            !matches!(statement_id_from_reifier(node.as_str()), Ok(None))
        },
        NamedOrBlankNode::BlankNode(_) => false,
    }
}

fn statements(graph: &Surface) -> BTreeSet<String> {
    IndexedDataset::for_graph(graph)
        .quads(View::Live)
        .filter(|quad| !is_metadata(quad))
        .map(|quad| quad.to_string())
        .collect()
}

fn expected(before: &BTreeSet<String>, changes: &ChangeSet) -> BTreeSet<String> {
    let mut rows = before.clone();
    for quad in changes.withdrawn.iter().filter(|quad| !is_metadata(quad)) {
        assert!(rows.remove(&quad.to_string()), "{quad} was held");
    }
    rows.extend(changes.asserted.iter().map(|q| recorded(q).to_string()));
    rows
}

const FIRST: &str = r#"
    PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>
    INSERT DATA {
        <ada> a <Person>; <name> "Ada", "Ada"@en; <age> 36; <knows> <ben>, <cy>, _:someone.
        _:someone <name> "Unknown".
        <ben> <name> "Ben"; <joined> "2026-01-02"^^xsd:date.
        GRAPH <notes> { <ada> <likes> <tea>. <tea> <name> "Tea" }
    }
"#;

const SECOND: &str = r#"
    DELETE { ?who <age> ?age } INSERT { ?who <age> ?next }
    WHERE { ?who <age> ?age BIND(?age + 1 AS ?next) };
    DELETE WHERE { <ada> <knows> <cy> };
    DELETE DATA { <ada> a <Person>; <name> "Ada"@en };
    CLEAR GRAPH <notes>;
    INSERT DATA { GRAPH <notes> { <ada> <likes> <coffee> } }
"#;

#[test]
fn an_update_goes_through_the_journal_and_leaves_what_it_computed() {
    pollster::block_on(async {
        let (sessions, id, mut session) = minted().await;
        let empty = statements(session.graph());
        let mut index = IndexedDataset::for_graph(session.graph());
        let mut history = vec![empty];
        for (text, asserted, withdrawn) in [(FIRST, 12, 0), (SECOND, 2, 6)] {
            let changes = changes(&session, text);
            let outcome = apply(&mut session, ada(), &changes).await;
            assert_eq!(outcome.left, []);
            assert_eq!((outcome.asserted, outcome.withdrawn), (asserted, withdrawn));
            let after = statements(session.graph());
            assert_eq!(after, expected(history.last().unwrap(), &changes));
            index.refresh(session.graph(), &[]);
            index.verify_against_fresh(session.graph()).unwrap();
            history.push(after);
        }

        let at = UNIX_EPOCH + Duration::from_millis(AT_MS);
        for steps in [1, 0] {
            session.transact_history(ada(), false, at).await.unwrap();
            assert_eq!(statements(session.graph()), history[steps]);
        }
        session.transact_history(ada(), true, at).await.unwrap();
        drop(session);
        let reopened = sessions.open_with(id).await.unwrap();
        assert_eq!(statements(reopened.graph()), history[1]);
    });
}

#[test]
fn a_statement_someone_else_asserted_stays_and_is_reported() {
    pollster::block_on(async {
        let (_, _, mut session) = minted().await;
        let shared = changes(
            &session,
            r#"INSERT DATA { <a> <p> <b>; <q> "both"; <r> <c> }"#,
        );
        apply(&mut session, ben(), &shared).await;
        let twice = ChangeSet {
            asserted: shared.asserted[..2].to_vec(),
            ..ChangeSet::default()
        };
        apply(&mut session, ada(), &twice).await;
        let before = statements(session.graph());

        let removal = changes(&session, "DELETE WHERE { <a> ?p ?o }");
        assert_eq!(removal.withdrawn.len(), 3);
        let outcome = apply(&mut session, ada(), &removal).await;
        assert_eq!((outcome.withdrawn, outcome.left.len()), (0, 3));
        for left in &outcome.left {
            let others = LeftReason::AssertedByOthers(vec![ben().asserter_iri()]);
            assert_eq!(left.reason, others, "{}", left.quad);
        }
        assert_eq!(statements(session.graph()), before);

        let graph = uuid::Uuid::from_u128(1);
        let mut personal = mere::session::PersonalView::new(graph, &ada());
        let dataset = IndexedDataset::for_graph(session.graph());
        let statement = &outcome.left[0].quad;
        assert!(dataset.quads(View::Live).any(|q| q == *statement));
        assert!(personal.hide(statement));
        assert!(!personal.hide(statement));
        assert!(
            !personal
                .visible(graph, &ada(), &dataset)
                .any(|q| q == *statement)
        );
        assert!(
            personal
                .visible(graph, &ben(), &dataset)
                .any(|q| q == *statement)
        );
        assert!(
            personal
                .visible(uuid::Uuid::nil(), &ada(), &dataset)
                .any(|q| q == *statement)
        );
        assert!(personal.show(statement));
        assert!(
            personal
                .index(graph, &ada(), &dataset)
                .quads(View::Live)
                .any(|q| q == *statement)
        );
        assert_eq!(statements(session.graph()), before);
        assert!(personal.hide(statement));
        let outcome = apply(&mut session, ben(), &removal).await;
        assert!(personal.show(statement));
        let current = IndexedDataset::for_graph(session.graph());
        assert!(
            !personal
                .visible(graph, &ada(), &current)
                .any(|q| q == *statement)
        );
        assert_eq!((outcome.withdrawn, outcome.left.len()), (3, 0));
        assert_eq!(statements(session.graph()), BTreeSet::new());
    });
}

#[test]
fn what_has_no_record_is_reported_and_the_rest_is_applied() {
    pollster::block_on(async {
        let (_, _, mut session) = minted().await;
        let first = changes(
            &session,
            r#"INSERT DATA { <a> <p> <b>, "one", <<( <x> <y> <z> )>>, "left"@en--ltr };
               CREATE GRAPH <empty>"#,
        );
        let outcome = apply(&mut session, ada(), &first).await;
        assert_eq!((outcome.asserted, outcome.left.len()), (2, 2));
        assert!(
            outcome
                .left
                .iter()
                .all(|left| left.reason == LeftReason::NoRecordForm)
        );
        let empty = named("https://update.test/empty".into());
        assert_eq!(outcome.empty_graphs, [NamedOrBlankNode::NamedNode(empty)]);
        let before = statements(session.graph());
        assert_eq!(before.len(), 2);

        let described = changes(
            &session,
            "PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
             DELETE { ?r ?p ?o } WHERE { ?r rdf:reifies ?t ; ?p ?o }",
        );
        assert!(!described.withdrawn.is_empty());
        let outcome = apply(&mut session, ada(), &described).await;
        assert_eq!((outcome.edits.len(), outcome.withdrawn), (0, 0));
        assert_eq!(outcome.left.len(), described.withdrawn.len());
        assert!(
            outcome
                .left
                .iter()
                .all(|left| left.reason == LeftReason::DescribesStatement)
        );
        assert_eq!(statements(session.graph()), before);
    });
}

#[test]
fn hiding_is_local_to_one_person_and_graph_even_after_a_restart() {
    use muniment::{Backend, DirectoryBackend};
    pollster::block_on(async {
        let root = tempfile::tempdir().unwrap();
        let open = || {
            MereSessions::<DirectoryBackend, Surface>::new_with(
                DirectoryBackend::open(root.path()).unwrap(),
            )
        };
        let (id, quad, first_revision, original) = {
            let store = open();
            let id = store.mint(ada(), None).await.unwrap().session_id;
            let mut graph = store.open_with(id).await.unwrap();
            let added = changes(&graph, "INSERT DATA { <a> <p> <b> }");
            apply(&mut graph, ben(), &added).await;
            let quad = added.asserted[0].clone();
            let rev = graph.live_revision().unwrap();
            let before = store.backend().list("sessions/").await.unwrap();
            let original = store.backend().get_many(&before).await.unwrap();
            graph.hide_statement(&ada(), &quad).await.unwrap();
            graph.hide_statement(&ada(), &quad).await.unwrap();
            assert_eq!(graph.live_revision().unwrap(), rev);
            assert_eq!(store.backend().list("sessions/").await.unwrap(), before);
            assert_eq!(store.backend().get_many(&before).await.unwrap(), original);
            assert!(!before.is_empty());
            (id, quad, rev, statements(graph.graph()))
        };
        {
            let store = open();
            let graph = store.open_with(id).await.unwrap();
            assert_eq!(graph.live_revision().unwrap(), first_revision);
            assert_eq!(statements(graph.graph()), original);
            let hidden = graph.personal_view(&ada()).await.unwrap();
            assert_eq!(hidden.hidden().collect::<Vec<_>>(), [&quad]);
            assert!(
                !graph
                    .personal_index(&ada())
                    .await
                    .unwrap()
                    .quads(View::Live)
                    .any(|q| q == quad)
            );
            assert!(
                graph
                    .personal_index(&ben())
                    .await
                    .unwrap()
                    .quads(View::Live)
                    .any(|q| q == quad)
            );
            let other = store.mint(ada(), None).await.unwrap().session_id;
            let second = store.open_with(other).await.unwrap();
            assert_eq!(
                second.personal_view(&ada()).await.unwrap().hidden().count(),
                0
            );
            graph.show_statement(&ada(), &quad).await.unwrap();
        }
        let store = open();
        let graph = store.open_with(id).await.unwrap();
        assert!(
            graph
                .personal_index(&ada())
                .await
                .unwrap()
                .quads(View::Live)
                .any(|q| q == quad)
        );
        assert_eq!(graph.live_revision().unwrap(), first_revision);
        let term: Quad = r#"<urn:s> <urn:p> <<( _:a <urn:q> "α"@el--ltr )>> <urn:g> ."#
            .parse()
            .unwrap();
        graph.hide_statement(&ada(), &term).await.unwrap();
        assert_eq!(
            graph.personal_view(&ada()).await.unwrap().hidden().next(),
            Some(&term)
        );
        let key = &store
            .backend()
            .list("local/hidden-statements/")
            .await
            .unwrap()[0];
        store.backend().put(key, b"broken").await.unwrap();
        assert!(graph.personal_view(&ada()).await.is_err());
        assert!(graph.personal_view(&ben()).await.is_ok());
    });
}
