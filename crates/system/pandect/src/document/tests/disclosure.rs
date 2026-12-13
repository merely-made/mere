// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use super::*;

#[test]
fn export_authority_is_distinct_from_open_and_public_bytes_are_independent() {
    struct Allow(bool);
    impl disclose::Disclosure for Allow {
        fn header(&self, _: &Binding, _: &Scope) -> bool {
            true
        }
        fn statement(&self, _: &oxrdf::Quad) -> bool {
            self.0
        }
        fn member(&self, _: &str, _: &Part) -> bool {
            true
        }
    }
    pollster::block_on(async {
        let mut db = MemoryBackend::default();
        let mut request = request();
        request.trigger = Trigger::Manual;
        let c = sample();
        let mut service = owner(&mut db);
        service
            .prepare(request.clone(), &c, None, |_, _| true)
            .await
            .unwrap();
        let retained = service
            .complete(request.id, &mut Gate::default())
            .await
            .unwrap();
        let historical = service.historical(retained.root).await.unwrap();
        assert!(historical.rdf(Syntax::TriG, &Allow(false)).is_err());
        assert_eq!(historical.native(&Allow(true)).unwrap(), c.working);
        let dir = tempfile::tempdir().unwrap();
        let store = muniment::DirectoryBackend::open(dir.path()).unwrap();
        assert!(
            historical
                .disclose(&mut &store, BTreeMap::new(), &Allow(false))
                .await
                .is_err()
        );
        let id = historical
            .disclose(&mut &store, BTreeMap::new(), &Allow(true))
            .await
            .unwrap();
        assert_ne!(id, retained.root);
        assert_eq!(service.open(retained.root).await.unwrap(), c);
        assert!(historical.group_copy(&Allow(false)).is_err());
        let (digest, mut copy) = historical.group_copy(&Allow(true)).unwrap();
        assert_eq!(disclose::open_group_copy(&copy, digest).unwrap(), c);
        assert!(disclose::open_group_copy(&copy, Hash::of(b"another version")).is_err());
        copy[0] ^= 1;
        assert!(disclose::open_group_copy(&copy, digest).is_err());
        let new_doc = Uuid::new_v4();
        let reduced = historical.portable_document(new_doc, &Allow(true)).unwrap();
        assert_ne!(reduced.binding.document, c.binding.document);
        assert!(reduced.context.quads().is_empty() && reduced.evidence.is_empty());
        assert_eq!(reduced.baseline, Baseline::NeverSaved);
        assert_eq!(reduced.working, c.working);
        assert_eq!(reduced.owned_facets, c.owned_facets);
        let mut portable = MemoryBackend::default();
        let new_root = historical
            .disclose_portable(new_doc, &mut portable, &Allow(true), &Allow(true))
            .await
            .unwrap();
        let received =
            disclose::verify_public(&mut portable, new_root, Default::default(), &|_| Ok(()))
                .await
                .unwrap();
        assert_eq!(received, reduced);
        assert_ne!(new_root, id);
        drop(store);
        drop(db);
        let receiver = muniment::DirectoryBackend::open(dir.path()).unwrap();
        let limits = eidetic::bundle::BundleLimits::default;
        let opened = disclose::verify_public(&mut &receiver, id, limits(), &|_| Ok(()))
            .await
            .unwrap();
        assert_eq!(opened, c);
        let deny_leaf = |m: &eidetic::BlobManifest| {
            if m.id == id {
                Ok(())
            } else {
                Err(eidetic::Error::new("recipient refuses leaf"))
            }
        };
        assert!(
            disclose::verify_public(&mut &receiver, id, limits(), &deny_leaf)
                .await
                .is_err()
        );
        assert!(
            disclose::verify_public(&mut &receiver, retained.root, limits(), &|_| Ok(()))
                .await
                .is_err()
        );
    })
}

#[test]
fn withdrawing_any_required_role_refuses_exact_public_and_group_exports() {
    struct Deny<'a>(&'a str);
    impl disclose::Disclosure for Deny<'_> {
        fn header(&self, _: &Binding, _: &Scope) -> bool {
            self.0 != "binding"
        }
        fn statement(&self, _: &oxrdf::Quad) -> bool {
            true
        }
        fn member(&self, role: &str, _: &Part) -> bool {
            self.0 != role
        }
    }
    pollster::block_on(async {
        for (format, extension) in [("text/markdown", "md"), ("text/djot", "djot")] {
            let mut c = sample();
            c.binding.format = format.to_owned();
            let bytes = b"# Winter\r\n\r\nA green leaf in December.\r\n";
            c.working = Source::single(profile::schema(format), bytes.to_vec());
            c.baseline =
                Baseline::Distinct(Source::single(profile::schema(format), b"saved".to_vec()));
            c.evidence.clear();
            let mut request = request();
            request.trigger = Trigger::Manual;
            let mut private = MemoryBackend::default();
            let mut service = owner(&mut private);
            service
                .prepare(request.clone(), &c, None, |_, _| true)
                .await
                .unwrap();
            let event = service
                .complete(request.id, &mut Gate::default())
                .await
                .unwrap();
            let kept = service.historical(event.root).await.unwrap();
            let mut outgoing = MemoryBackend::default();
            let mut roles: Vec<_> = c.members().unwrap().into_keys().collect();
            roles.push("binding".into());
            for role in roles {
                let deny = Deny(&role);
                assert!(
                    kept.disclose(&mut outgoing, BTreeMap::new(), &deny)
                        .await
                        .is_err(),
                    "{role}"
                );
                assert!(kept.group_copy(&deny).is_err(), "{role}");
                assert!(
                    eidetic::Store::list(&outgoing, "")
                        .await
                        .unwrap()
                        .is_empty()
                );
            }
            let native = kept.native(&Deny("")).unwrap();
            assert_eq!(native.parts[&native.entry].bytes, bytes);
            assert!(kept.native(&Deny("binding")).is_err());
            assert!(kept.native(&Deny("working/source")).is_err());
            if let Some(dir) = std::env::var_os("MERE_TEST_PLAIN") {
                let path = std::path::Path::new(&dir).join(format!("winter.{extension}"));
                std::fs::write(path, &native.parts[&native.entry].bytes).unwrap();
            }
        }
    })
}
