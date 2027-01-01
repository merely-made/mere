use super::*;
use crate::store::homes::{HomeAccess, HomeId, Replication};

#[test]
fn personal_and_named_homes_reopen_without_moving_existing_records() {
    block_on(async {
        let backend = MemoryBackend::new();
        let mut s = Store::open(backend.clone(), persona(1)).await.unwrap();
        let old = s.ensure(domain("music"), 10).await.unwrap().0;
        let default = s.default_home();
        assert_eq!(s.home_of(old.id), Some(default));
        assert_eq!(s.homes().count(), 1);
        assert!(
            !String::from_utf8(backend.get(RESERVOIR_INDEX_SLOT).await.unwrap().unwrap())
                .unwrap()
                .contains("additional")
        );
        let extra = s
            .create_home(
                "Band".into(),
                HomeAccess {
                    named: Some(["woodshed".into()].into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(extra.replication, Replication::Local);
        let other = s
            .ensure_in(extra.id, domain("music"), 20, None)
            .await
            .unwrap()
            .0;
        let notes = s
            .ensure_in(extra.id, domain("notes"), 21, None)
            .await
            .unwrap()
            .0;
        assert_ne!(old.id, other.id);
        assert_eq!(old.route_key(), "music");
        assert_ne!(other.route_key(), old.route_key());
        assert_eq!(s.meres().count(), 1);
        assert_eq!(s.all_records().count(), 3);
        assert_eq!(s.home_of(notes.id), Some(extra.id));
        assert!(s.allows_record(old.id, "hocket"));
        assert!(!s.allows_record(other.id, "hocket"));
        assert!(s.allows_record(other.id, "woodshed"));
        s.set_application_access(
            other.id,
            "woodshed".into(),
            MereApplicationAccess {
                denied: true,
                ambient: false,
                recorded_at_ms: 10,
                author: json!("owner"),
            },
        )
        .await
        .unwrap();
        assert!(!s.allows_record(other.id, "woodshed"));
        s.save_links(extra.id, &json!({"test":1})).await.unwrap();
        drop(s);
        let mut s = Store::open(backend.clone(), persona(1)).await.unwrap();
        assert_eq!(s.default_home(), default);
        assert_eq!(s.get(&domain("music")), Some(&old));
        assert_eq!(s.home_of(other.id), Some(extra.id));
        assert!(!s.allows_record(other.id, "woodshed"));
        assert_eq!(
            s.load_links::<Value>(extra.id).await.unwrap(),
            Some(json!({"test":1}))
        );
        assert_eq!(s.load_links::<Value>(default).await.unwrap(), None);
        assert!(
            s.ensure_in(HomeId::personal(persona(2)), domain("notes"), 20, None)
                .await
                .is_err()
        );
        assert!(
            s.ensure_in(extra.id, domain("music"), 20, Some(Uuid::new_v4()))
                .await
                .is_err()
        );
        let mut replica = Store::open(MemoryBackend::new(), persona(1)).await.unwrap();
        assert!(
            replica
                .accept_replica(persona(1), extra.clone())
                .await
                .is_err()
        );
        s.configure_home(&extra, extra.access.clone(), Replication::Personal)
            .await
            .unwrap();
        assert!(
            s.configure_home(&extra, HomeAccess::default(), Replication::Personal)
                .await
                .is_err()
        );
        let synced = s.home(extra.id).unwrap();
        assert!(
            replica
                .accept_replica(persona(2), synced.clone())
                .await
                .is_err()
        );
        replica.accept_replica(persona(1), synced).await.unwrap();
        assert_eq!(
            replica
                .ensure_in(extra.id, domain("music"), 99, None)
                .await
                .unwrap()
                .0
                .id,
            other.id
        );
        assert!(!replica.allows_record(other.id, "hocket"));
    });
}

#[test]
fn a_failed_write_does_not_publish_a_home() {
    block_on(async {
        let backend = Fallible {
            memory: MemoryBackend::new(),
            fail: Default::default(),
        };
        let mut store = Store::open(backend.clone(), persona(1)).await.unwrap();
        backend
            .fail
            .store(true, std::sync::atomic::Ordering::SeqCst);
        assert!(
            store
                .create_home("Home".into(), HomeAccess::default())
                .await
                .is_err()
        );
        assert_eq!(store.homes().count(), 1);
    });
}

#[test]
fn concurrent_access_intersects_until_a_review_supersedes_both_and_survives_replay() {
    block_on(async {
        for personal in [false, true] {
            let db = MemoryBackend::new();
            let mut a = Store::open(db.clone(), persona(1)).await.unwrap();
            let mut b = Store::open(MemoryBackend::new(), persona(1)).await.unwrap();
            let id = if personal {
                a.default_home()
            } else {
                let local = a
                    .create_home("Extra".into(), HomeAccess::default())
                    .await
                    .unwrap();
                a.configure_home(&local, local.access.clone(), Replication::Personal)
                    .await
                    .unwrap();
                local.id
            };
            let initial = a.home(id).unwrap();
            b.merge_replica(persona(1), initial.clone()).await.unwrap();
            let names = |s: &[&str]| HomeAccess {
                named: Some(s.iter().map(|n| n.to_string()).collect()),
                ..Default::default()
            };
            a.configure_home(
                &initial,
                names(&["music", "editor", "reader"]),
                Replication::Personal,
            )
            .await
            .unwrap();
            let mut less = names(&["editor", "reader", "writer"]);
            less.denied.insert("reader".into());
            b.configure_home(&initial, less, Replication::Personal)
                .await
                .unwrap();
            let left = a.home(id).unwrap();
            let right = b.home(id).unwrap();
            a.merge_replica(persona(1), right.clone()).await.unwrap();
            b.merge_replica(persona(1), left.clone()).await.unwrap();
            let pending = a.home(id).unwrap();
            assert_eq!(b.home(id).unwrap(), pending);
            assert!(pending.conflicted());
            assert!(pending.access.allows("editor"));
            for app in ["reader", "music", "writer"] {
                assert!(!pending.access.allows(app))
            }
            assert!(
                a.configure_home(&left, HomeAccess::default(), Replication::Personal)
                    .await
                    .is_err()
            );
            drop(a);
            let mut a = Store::open(db, persona(1)).await.unwrap();
            assert_eq!(a.home(id), Some(pending.clone()));
            a.configure_home(&pending, HomeAccess::default(), Replication::Personal)
                .await
                .unwrap();
            let resolved = a.home(id).unwrap();
            assert!(!resolved.conflicted());
            assert!(resolved.access.allows("reader"));
            b.merge_replica(persona(1), resolved.clone()).await.unwrap();
            for old in [right, left, pending, initial] {
                assert!(!b.merge_replica(persona(1), old).await.unwrap())
            }
            assert_eq!(b.home(id), Some(resolved));
        }
    })
}
