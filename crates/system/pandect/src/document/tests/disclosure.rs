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
