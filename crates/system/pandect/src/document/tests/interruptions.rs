// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Walk both sides of each durable mutation, including retries of admission,
//! claim publication and collection. Reopen the real directory after each cut.
use super::*;
use eidetic::custody::holds;
use muniment::{Backend, DirectoryBackend, StoreError, TransactFn, WriteOp};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Interrupted {
    db: DirectoryBackend,
    position: AtomicUsize,
    cut: usize,
}

impl Interrupted {
    fn barrier(&self) -> Result<(), StoreError> {
        if self.position.fetch_add(1, Ordering::SeqCst) == self.cut {
            Err(StoreError::NotTransactional)
        } else {
            Ok(())
        }
    }
}

#[async_trait::async_trait]
impl Backend for Interrupted {
    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.db.get(key).await
    }
    async fn list(&self, prefix: &str) -> Result<Vec<String>, StoreError> {
        self.db.list(prefix).await
    }
    async fn scan(&self, start: &str, end: &str) -> Result<Vec<String>, StoreError> {
        self.db.scan(start, end).await
    }
    async fn put(&self, key: &str, bytes: &[u8]) -> Result<(), StoreError> {
        self.barrier()?;
        self.db.put(key, bytes).await?;
        self.barrier()
    }
    async fn delete(&self, key: &str) -> Result<(), StoreError> {
        self.barrier()?;
        self.db.delete(key).await?;
        self.barrier()
    }
    async fn apply(&self, ops: &[WriteOp]) -> Result<(), StoreError> {
        self.barrier()?;
        self.db.apply(ops).await?;
        self.barrier()
    }
    async fn transact(&self, f: TransactFn) -> Result<(), StoreError> {
        self.barrier()?;
        self.db.transact(f).await?;
        self.barrier()
    }
    fn accepts_key(&self, key: &str) -> bool {
        self.db.accepts_key(key)
    }
    fn single_owner(&self) -> bool {
        self.db.single_owner()
    }
}

async fn write(
    db: &mut dyn eidetic::retention::CustodyStore,
    gate: &mut Gate,
    req: &Request,
    c: &Capture,
    path: &std::path::Path,
    accept: bool,
) -> Result<Option<Retained>, String> {
    let mut service = owner(db);
    let source = &c.working.parts["source"].bytes;
    let expected = Hash::of(b"saved");
    let result = Hash::of(source);
    let state = service
        .prepare(req.clone(), c, Some((Some(expected), result)), |_, _| true)
        .await?;
    if matches!(state, State::AwaitWrite { .. }) {
        let actual = Hash::of(&std::fs::read(path).unwrap());
        if actual == result {
            service.reconcile(req.id, Some(actual)).await?;
        } else {
            assert_eq!(actual, expected);
            service.reserve_save(req.id).await?;
            if accept {
                std::fs::write(path, source).unwrap();
            }
            service.written(req.id, accept).await?;
        }
    }
    if accept {
        Ok(Some(service.complete(req.id, gate).await?))
    } else {
        // Includes the cut after Cancelled landed but before stage abandonment.
        assert_eq!(service.written(req.id, false).await?, State::Cancelled);
        Ok(None)
    }
}

async fn release(
    db: &dyn eidetic::retention::CustodyStore,
    event: &Retained,
) -> Result<(), String> {
    let scope = event.request.claimant;
    holds::release_claim(db, scope, scope, event.event()?, Hash::of(b"withdraw"))
        .await
        .map_err(err)?;
    holds::collect_released(db, scope, &[]).await.map_err(err)?;
    Ok(())
}

async fn round(cut: usize, accept: bool) -> usize {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("native.md");
    let home = dir.path().join("history");
    std::fs::write(&path, b"saved").unwrap();
    let mut db = DirectoryBackend::open(&home).unwrap();
    let mut c = sample();
    let req = request();
    let mut gate = Gate::default();
    // A different document already owns all the same leaf bytes.
    let mut other = c.clone();
    other.binding.document = Uuid::new_v4();
    // Exercise a genuinely new leaf deposit as well as shared leaves.
    c.assets.insert(
        "unique".into(),
        Part {
            schema: profile::schema("text/plain"),
            bytes: b"one version only".to_vec(),
        },
    );
    let mut keep = request();
    keep.trigger = Trigger::Manual;
    let mut service = owner(&mut db);
    service
        .prepare(keep.clone(), &other, None, |_, _| true)
        .await
        .unwrap();
    let independent = service.complete(keep.id, &mut gate).await.unwrap();
    let initial = holds::charged_bytes(&db, req.claimant).await.unwrap();
    let mut broken = Interrupted {
        db,
        cut,
        position: AtomicUsize::new(0),
    };
    let attempt = async {
        if let Some(event) = write(&mut broken, &mut gate, &req, &c, &path, accept).await? {
            release(&broken, &event).await?;
        }
        Ok::<_, String>(())
    }
    .await;
    let count = broken.position.load(Ordering::SeqCst);
    if cut < count {
        assert!(attempt.is_err(), "swallowed interruption {cut}");
    } else {
        attempt.unwrap();
    }
    drop(broken);
    let mut db = DirectoryBackend::open(&home).unwrap();
    let event = write(&mut db, &mut gate, &req, &c, &path, accept)
        .await
        .unwrap();
    assert_eq!(gate.events.len(), if accept { 2 } else { 1 });
    if let Some(event) = event {
        assert_eq!(
            owner(&mut db).status(req.id).await.unwrap(),
            State::Complete(event.root)
        );
        assert_eq!(
            std::fs::read(path).unwrap(),
            c.working.parts["source"].bytes
        );
        release(&db, &event).await.unwrap();
    } else {
        assert_eq!(std::fs::read(path).unwrap(), b"saved");
        assert!(owner(&mut db).complete(req.id, &mut gate).await.is_err());
    }
    holds::collect_unclaimed(&db, req.claimant, &[])
        .await
        .unwrap();
    assert_eq!(
        holds::charged_bytes(&db, req.claimant).await.unwrap(),
        initial
    );
    assert_eq!(owner(&mut db).open(independent.root).await.unwrap(), other);
    count
}

#[test]
fn restart_before_and_after_each_storage_boundary() {
    pollster::block_on(async {
        for accept in [false, true] {
            let count = round(usize::MAX, accept).await;
            assert!(count > 10 && count % 2 == 0);
            eprintln!("accepted={accept}: {count} before/after interruption cases");
            for cut in 0..count {
                assert_eq!(round(cut, accept).await, cut + 1);
            }
        }
    })
}

#[test]
fn public_replica_never_claims_an_incomplete_archive() {
    use eidetic::custody::replicate_scoped_bundle;
    pollster::block_on(async {
        let mut source = MemoryBackend::default();
        let (root, _, selected) = super::collection::export(&mut source).await;
        let mut total = 0;
        for cut in 0.. {
            let dir = tempfile::tempdir().unwrap();
            let mut target = Interrupted {
                db: DirectoryBackend::open(dir.path()).unwrap(),
                cut,
                position: AtomicUsize::new(0),
            };
            let result = replicate_scoped_bundle(
                &mut source,
                None,
                &mut target,
                None,
                CustodyScope::Public,
                root,
                Default::default(),
                &|_| Ok(()),
            )
            .await;
            let count = target.position.load(Ordering::SeqCst);
            drop(target);
            let mut db = DirectoryBackend::open(dir.path()).unwrap();
            // Even if publication succeeded and only the acknowledgement
            // failed, visible roots must already be verifiable offline.
            if eidetic::manifest::load_manifest(&mut db, root)
                .await
                .unwrap()
                .is_some()
            {
                assert_eq!(
                    disclose::verify_public(&mut db, root, Default::default(), &|_| Ok(()))
                        .await
                        .unwrap(),
                    selected
                );
            }
            if count == cut {
                result.unwrap();
                break;
            }
            assert_eq!(count, cut + 1);
            assert!(result.is_err());
            replicate_scoped_bundle(
                &mut source,
                None,
                &mut db,
                None,
                CustodyScope::Public,
                root,
                Default::default(),
                &|_| Ok(()),
            )
            .await
            .unwrap();
            assert_eq!(
                disclose::verify_public(&mut db, root, Default::default(), &|_| Ok(()))
                    .await
                    .unwrap(),
                selected
            );
            total += 1;
        }
        assert!(total >= 20);
        eprintln!("public replication: {total} before/after interruption cases");
    })
}

#[test]
fn reseal_and_retire_are_retryable_at_every_replica_write() {
    use eidetic::custody::{physical_copies, replicate_scoped_bundle, retire_rotated_copy};
    pollster::block_on(async {
        let c = sample();
        let mut origin = MemoryBackend::default();
        let mut request = request();
        request.trigger = Trigger::Manual;
        let mut o = owner(&mut origin);
        o.prepare(request.clone(), &c, None, |_, _| true)
            .await
            .unwrap();
        let root = o
            .complete(request.id, &mut Gate::default())
            .await
            .unwrap()
            .root;
        let old = sealer();
        let new: catchment::SharedSealer = Arc::new(sporran::WalletEpochSealer::from_epoch(
            crate::PersonaId(Uuid::from_u128(17)),
            sporran::KeyEpochId(Uuid::from_u128(71)),
            &[71; 32],
        ));
        let scope = request.claimant;
        let mut total = 0;
        for cut in 0.. {
            let dir = tempfile::tempdir().unwrap();
            let mut db = DirectoryBackend::open(dir.path()).unwrap();
            let members = replicate_scoped_bundle(
                &mut origin,
                Some(old.as_ref()),
                &mut db,
                Some(old.as_ref()),
                scope,
                root,
                Default::default(),
                &|_| Ok(()),
            )
            .await
            .unwrap()
            .members;
            let mut originals = Vec::new();
            let mut seen = BTreeSet::new();
            for m in members {
                let copies = physical_copies(&db, &m.manifest).await.unwrap();
                assert_eq!(copies.len(), 1);
                if seen.insert(m.manifest.content_hash.to_hex()) {
                    originals.push((m.manifest, copies[0].clone()));
                }
            }
            let mut target = Interrupted {
                db,
                cut,
                position: AtomicUsize::new(0),
            };
            let mut rotate = async |db: &mut Interrupted| -> eidetic::Result<()> {
                replicate_scoped_bundle(
                    &mut origin,
                    Some(old.as_ref()),
                    db,
                    Some(new.as_ref()),
                    scope,
                    root,
                    Default::default(),
                    &|_| Ok(()),
                )
                .await?;
                for (manifest, prior) in &originals {
                    let copies = physical_copies(db, manifest).await?;
                    if copies.contains(prior) {
                        let replacement = copies.iter().find(|p| *p != prior).unwrap();
                        retire_rotated_copy(
                            db,
                            manifest,
                            new.as_ref(),
                            prior,
                            replacement,
                            &|_, _| Ok(()),
                        )
                        .await?;
                    }
                }
                Ok(())
            };
            let attempt = rotate(&mut target).await;
            let count = target.position.load(Ordering::SeqCst);
            drop(target);
            let mut db = DirectoryBackend::open(dir.path()).unwrap();
            // Before the first retirement, the full old copy is usable.
            // From that point on, the full replacement must already open.
            let mut current = owner(&mut db);
            current.sealer = new.clone();
            if current.open(root).await.is_err() {
                assert_eq!(owner(&mut db).open(root).await.unwrap(), c);
            }
            if count == cut {
                attempt.unwrap();
                break;
            }
            assert!(attempt.is_err());
            assert_eq!(count, cut + 1);
            let mut retry = Interrupted {
                db,
                cut: usize::MAX,
                position: AtomicUsize::new(0),
            };
            rotate(&mut retry).await.unwrap();
            drop(retry);
            let mut db = DirectoryBackend::open(dir.path()).unwrap();
            for (manifest, prior) in &originals {
                let copies = physical_copies(&db, manifest).await.unwrap();
                assert_eq!(copies.len(), 1);
                assert_ne!(&copies[0], prior);
            }
            let mut current = owner(&mut db);
            current.sealer = new.clone();
            assert_eq!(current.open(root).await.unwrap(), c);
            total += 1;
        }
        assert!(total >= 20);
        eprintln!("sealed replication and retirement: {total} before/after interruption cases");
    })
}
