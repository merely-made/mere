// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::profile::schema;
use super::*;
use disclose::{Disclosure, verify_public};
use eidetic::{
    BlobManifest, PayloadSealer, Store, TypedPayload,
    bundle::{Bundle, BundleLimits, BundleMember},
    custody::{replicate_scoped_bundle, save_scoped_payload},
};

const NOTE: &str = "# Field note\r\nA green leaf in December.\r\n";
const IMAGE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="46"><path fill="green" d="M5 41Q7 2 75 3Q70 40 5 41"/></svg>"#;
const QUOTE: &str = r#"{"type":"TextQuoteSelector","exact":"green leaf"}"#;
const PRIVATE: &[u8] = b"unselected journal entry";

struct Selection(ManifestId, ManifestId);
impl Disclosure for Selection {
    fn header(&self, b: &Binding, _: &Scope) -> bool {
        b.format == "text/markdown"
    }
    fn statement(&self, _: &oxrdf::Quad) -> bool {
        true
    }
    fn member(&self, _: &str, p: &Part) -> bool {
        p.bytes != PRIVATE
    }
    fn dependency(&self, role: &str, held: ManifestId, disclosed: ManifestId) -> bool {
        role == "clip" && (held, disclosed) == (self.0, self.1)
    }
}

async fn rows(db: &dyn Store) -> BTreeMap<String, Vec<u8>> {
    let mut snapshot = BTreeMap::new();
    for key in db.list("").await.unwrap() {
        snapshot.insert(key.clone(), db.get(&key).await.unwrap().unwrap());
    }
    snapshot
}

async fn clip(db: &mut dyn Store, scope: CustodyScope, graph: &str) -> (ManifestId, ManifestId) {
    let seal = sealer();
    let (privacy, key) = if scope == CustodyScope::Public {
        (PrivacyClass::PublicPortable, None)
    } else {
        (
            PrivacyClass::LocalOnly,
            Some(seal.as_ref() as &dyn PayloadSealer),
        )
    };
    let mut b = Bundle {
        bundle_id: "leaf".into(),
        bundle_kind: "document-clip".into(),
        description: String::new(),
        members: Vec::new(),
    };
    for (kind, mime, bytes) in [
        ("image", "image/svg+xml", IMAGE),
        ("selector", "application/json", QUOTE),
        ("relationships", "application/n-quads", graph),
    ] {
        let manifest = save_scoped_payload(db, key, scope, schema(mime), bytes.as_bytes(), privacy)
            .await
            .unwrap();
        b.members.push(BundleMember {
            kind: kind.into(),
            manifest,
            required: true,
            note: None,
        });
    }
    let bytes = b.serialize_to_bytes().unwrap();
    (
        save_scoped_payload(db, key, scope, Bundle::schema_ref(), &bytes, privacy)
            .await
            .unwrap(),
        b.members[0].manifest,
    )
}

pub(super) async fn export(out: &mut dyn Store) -> (ManifestId, ManifestId, Capture) {
    let mut c = sample();
    c.working = Source::single(schema("text/markdown"), NOTE.as_bytes().to_vec());
    c.baseline = Baseline::SameAsWorking;
    c.owned_facets.clear();
    c.evidence.clear();
    c.context = Context::import_rdf(
        concat!(
            "<urn:note> <urn:includes> <urn:clip> <urn:selection> .\n",
            "<urn:clip> <urn:attributedTo> <urn:writer> <urn:selection> .\n",
            "<urn:clip> <urn:external> <https://example.invalid/leaf> <urn:selection> .\n"
        ),
        Syntax::NQuads,
        c.context.scope().clone(),
    )
    .unwrap();
    let graph = c.context.export_rdf(Syntax::NQuads).unwrap();
    let mut req = request();
    req.trigger = Trigger::Manual;
    let mut db = MemoryBackend::default();
    let (private, id) = clip(&mut db, req.claimant, &graph).await;
    c.dependencies.insert("clip".into(), private);
    let private_unselected = save_scoped_payload(
        &mut db,
        Some(sealer().as_ref()),
        req.claimant,
        schema("text/plain"),
        PRIVATE,
        PrivacyClass::LocalOnly,
    )
    .await
    .unwrap();
    let mut gate = Gate::default();
    let mut service = owner(&mut db);
    service
        .prepare(req.clone(), &c, None, |_, _| true)
        .await
        .unwrap();
    let event = service.complete(req.id, &mut gate).await.unwrap();
    let version = service.historical(event.root).await.unwrap();
    let before = rows(&db).await;
    let (public, image) = clip(out, CustodyScope::Public, &graph).await;
    assert_ne!(image, id);
    let policy = Selection(private, public);
    let deps = BTreeMap::from([("clip".to_string(), public)]);
    assert!(
        version
            .disclose(out, BTreeMap::new(), &policy)
            .await
            .is_err()
    );
    assert!(
        version
            .disclose(out, deps.clone(), &Selection(private, image))
            .await
            .is_err()
    );
    let root = version.disclose(out, deps.clone(), &policy).await.unwrap();
    assert_eq!(
        version.disclose(out, deps.clone(), &policy).await.unwrap(),
        root
    );
    let derivative = version.portable_document(Uuid::new_v4(), &policy).unwrap();
    assert_ne!(derivative.binding.document, c.binding.document);
    assert!(derivative.dependencies.is_empty() && derivative.context.quads().is_empty());
    assert_eq!(
        before,
        rows(&db).await,
        "private manifests and physical seals changed"
    );
    assert_eq!(owner(&mut db).open(event.root).await.unwrap(), c);
    for excluded in [private_unselected, event.root, private, id] {
        assert!(
            eidetic::manifest::load_manifest(out, excluded)
                .await
                .unwrap()
                .is_none()
        );
    }
    c.dependencies = deps;
    (root, image, c)
}

#[test]
fn offline_collection_reopens_without_an_origin() {
    pollster::block_on(async {
        let dir = tempfile::tempdir().unwrap();
        let (root, image, c) = {
            let mut source = MemoryBackend::default();
            let result = export(&mut source).await;
            let mut target = muniment::DirectoryBackend::open(dir.path()).unwrap();
            for _ in 0..2 {
                replicate_scoped_bundle(
                    &mut source,
                    None,
                    &mut target,
                    None,
                    CustodyScope::Public,
                    result.0,
                    Default::default(),
                    &|_| Ok(()),
                )
                .await
                .unwrap();
            }
            result
        };
        let mut db = muniment::DirectoryBackend::open(dir.path()).unwrap();
        assert_eq!(
            verify_public(&mut db, root, Default::default(), &|_| Ok(()))
                .await
                .unwrap(),
            c
        );
        let snapshot = rows(&db).await;
        if let Some(path) = std::env::var_os("MERE_TEST_OUTGOING") {
            // Only the reviewed public store is the input to the browser run.
            std::fs::write(path, serde_json::to_vec(&(root, &snapshot)).unwrap()).unwrap();
        }
        for limits in [
            BundleLimits {
                max_bytes: 1,
                ..Default::default()
            },
            BundleLimits {
                max_members: 2,
                ..Default::default()
            },
            BundleLimits {
                max_depth: 1,
                ..Default::default()
            },
        ] {
            assert!(
                verify_public(&mut db, root, limits, &|_| Ok(()))
                    .await
                    .is_err()
            );
        }
        let unsupported = |m: &BlobManifest| {
            if m.schema == schema("image/svg+xml") {
                Err(eidetic::Error::new("unsupported image schema"))
            } else {
                Ok(())
            }
        };
        assert!(
            verify_public(&mut db, root, Default::default(), &unsupported)
                .await
                .unwrap_err()
                .contains("unsupported image")
        );
        let revoked = |m: &BlobManifest| {
            if m.id == image {
                Err(eidetic::Error::new("access withdrawn"))
            } else {
                Ok(())
            }
        };
        assert!(
            verify_public(&mut db, root, Default::default(), &revoked)
                .await
                .unwrap_err()
                .contains("withdrawn")
        );
        let (key, bytes) = snapshot
            .iter()
            .find(|(k, _)| {
                k.starts_with("eidetic/copies/") && k.contains(&Hash::of(IMAGE.as_bytes()).to_hex())
            })
            .unwrap();
        db.delete(key).await.unwrap();
        assert!(
            verify_public(&mut db, root, Default::default(), &|_| Ok(()))
                .await
                .is_err()
        );
        let mut corrupt = bytes.clone();
        *corrupt.last_mut().unwrap() ^= 1;
        db.put(key, &corrupt).await.unwrap();
        assert!(
            verify_public(&mut db, root, Default::default(), &|_| Ok(()))
                .await
                .is_err()
        );
        db.put(key, bytes).await.unwrap();
        assert_eq!(
            verify_public(&mut db, root, Default::default(), &|_| Ok(()))
                .await
                .unwrap(),
            c
        );
    })
}

#[test]
fn deferred_private_fetch_and_rotation_survive_restarts() {
    use eidetic::custody::{physical_copies, retire_rotated_copy};
    use muniment::DirectoryBackend;
    pollster::block_on(async {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recipient");
        let restart = || DirectoryBackend::open(&path).unwrap();
        let mut origin = DirectoryBackend::open(dir.path().join("origin")).unwrap();
        let c = sample();
        let mut request = request();
        request.trigger = Trigger::Manual;
        let scope = request.claimant;
        let mut service = owner(&mut origin);
        service
            .prepare(request.clone(), &c, None, |_, _| true)
            .await
            .unwrap();
        let root = service
            .complete(request.id, &mut Gate::default())
            .await
            .unwrap()
            .root;
        let local = sealer();
        let epoch = |n: u8| -> catchment::SharedSealer {
            Arc::new(sporran::WalletEpochSealer::from_epoch(
                crate::PersonaId(Uuid::from_u128(17)),
                sporran::KeyEpochId(Uuid::from_u128(n.into())),
                &[n; 32],
            ))
        };
        let old = epoch(20);
        let new = epoch(21);
        let mut target = restart();
        assert!(owner(&mut target).open(root).await.is_err());
        for (i, source_key) in [None, Some(new.as_ref()), Some(local.as_ref())]
            .into_iter()
            .enumerate()
        {
            let denied = replicate_scoped_bundle(
                &mut origin,
                source_key.map(|k| k as &dyn PayloadSealer),
                &mut target,
                Some(old.as_ref()),
                scope,
                root,
                Default::default(),
                &|m| {
                    if m.id != root {
                        Err(eidetic::Error::new("withdrawn child"))
                    } else {
                        Ok(())
                    }
                },
            )
            .await
            .unwrap_err();
            if i == 2 {
                assert!(denied.to_string().contains("withdrawn child"));
            }
            assert!(rows(&target).await.is_empty());
        }
        let mut rotations = Vec::new();
        for key in [&old, &new] {
            let copied = replicate_scoped_bundle(
                &mut origin,
                Some(local.as_ref()),
                &mut target,
                Some(key.as_ref()),
                scope,
                root,
                Default::default(),
                &|_| Ok(()),
            )
            .await
            .unwrap();
            drop(target);
            target = restart();
            let mut opened = owner(&mut target);
            opened.sealer = key.clone();
            assert_eq!(opened.open(root).await.unwrap(), c);
            assert!(owner(&mut target).open(root).await.is_err());
            if rotations.is_empty() {
                for member in copied.members {
                    let copies = physical_copies(&target, &member.manifest).await.unwrap();
                    assert_eq!(copies.len(), 1);
                    rotations.push((member.manifest, copies[0].clone()));
                }
            }
        }
        drop(origin);
        // A damaged replacement cannot release the old copy. Corrupt only
        // the new physical source and verify the old read still succeeds.
        let snapshot = rows(&target).await;
        let source_hash = Hash::of(&c.working.parts["source"].bytes);
        let (source, prior) = rotations
            .iter()
            .find(|(m, _)| m.content_hash == source_hash)
            .unwrap();
        let copies = physical_copies(&target, source).await.unwrap();
        let next = copies.iter().find(|p| *p != prior).unwrap();
        let mut damaged = false;
        for (k, body) in snapshot
            .iter()
            .filter(|(k, _)| k.starts_with("eidetic/copies/") && k.contains(&source_hash.to_hex()))
        {
            let mut bad = body.clone();
            *bad.last_mut().unwrap() ^= 1;
            target.put(k, &bad).await.unwrap();
            let mut opened = owner(&mut target);
            opened.sealer = new.clone();
            if opened.open(root).await.is_err() {
                assert!(
                    retire_rotated_copy(&target, source, new.as_ref(), prior, next, &|_, _| Ok(()))
                        .await
                        .is_err()
                );
                let mut fallback = owner(&mut target);
                fallback.sealer = old.clone();
                assert_eq!(fallback.open(root).await.unwrap(), c);
                damaged = true;
            }
            target.put(k, body).await.unwrap();
        }
        assert!(damaged);
        for (manifest, prior) in rotations {
            let copies = physical_copies(&target, &manifest).await.unwrap();
            // Several logical manifests can share the same physical content.
            if !copies.contains(&prior) {
                continue;
            }
            let replacement = copies.iter().find(|p| **p != prior).unwrap();
            assert!(
                retire_rotated_copy(
                    &target,
                    &manifest,
                    new.as_ref(),
                    &prior,
                    replacement,
                    &|_, _| Err(eidetic::Error::new("outstanding hold"))
                )
                .await
                .is_err()
            );
            retire_rotated_copy(
                &target,
                &manifest,
                new.as_ref(),
                &prior,
                replacement,
                &|_, _| Ok(()),
            )
            .await
            .unwrap();
            drop(target);
            target = restart();
            let mut opened = owner(&mut target);
            opened.sealer = new.clone();
            assert_eq!(opened.open(root).await.unwrap(), c);
        }
        let mut opened = owner(&mut target);
        opened.sealer = old;
        assert!(opened.open(root).await.is_err());
    })
}

#[test]
#[ignore = "requires MERE_TEST_RETURNED from checkpoint_browser.py"]
fn reopen_browser_export_in_a_new_directory() {
    pollster::block_on(async {
        let home = tempfile::tempdir().unwrap();
        let root = {
            let file = std::env::var_os("MERE_TEST_RETURNED").unwrap();
            let (root, records): (ManifestId, BTreeMap<String, Vec<u8>>) =
                serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
            let mut received = MemoryBackend::default();
            for (key, value) in &records {
                received.put(key, value).await.unwrap();
            }
            let mut db = muniment::DirectoryBackend::open(home.path()).unwrap();
            replicate_scoped_bundle(
                &mut received,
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
            assert_eq!(rows(&db).await, records);
            root
        };
        let mut db = muniment::DirectoryBackend::open(home.path()).unwrap();
        let c = verify_public(&mut db, root, Default::default(), &|_| Ok(()))
            .await
            .unwrap();
        assert_eq!(c.working.parts[&c.working.entry].bytes, NOTE.as_bytes());
        let graph = c.context.export_rdf(Syntax::NQuads).unwrap();
        assert!(graph.contains("<urn:attributedTo> <urn:writer>"));
        let nested = eidetic::bundle::verify_bundle_closure(
            &mut db,
            &mut eidetic::NoFetcher,
            None,
            c.dependencies["clip"],
            Default::default(),
            &|_| Ok(()),
        )
        .await
        .unwrap();
        for expected in [IMAGE, QUOTE, &graph] {
            assert!(
                nested
                    .members
                    .iter()
                    .any(|m| m.bytes == expected.as_bytes())
            );
        }
    })
}
