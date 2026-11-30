// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Engine split P4's reservoir done-condition: a domain that is not a graph
//! opens through the reservoir with nothing but the reservoir in its path.
//! This crate depends on no graph or host crate, so a test here that opens
//! Woodshed's `music` mere and Knot's operation store is that proof.
#![cfg(not(target_arch = "wasm32"))]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use catchment::{
    Custodied, DomainId, MereId, ReservoirStore, SealedValues, SharedSealer, StoreCustody,
    mere_dir, open_mere_archive_backend, open_mere_backend, open_reservoir_backend,
};
use identity::PersonaId;
use muniment::{Backend, JsonSlots};
use pollster::block_on;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

fn persona() -> PersonaId {
    PersonaId::from_uuid(Uuid::from_u128(0x6d75_7369_63))
}

/// A stand-in for a domain's own record: the reservoir never reads it.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Practice {
    piece: String,
    bars: u32,
}

/// The attribution the access index carries; this domain records none.
type Store<B> = ReservoirStore<B, serde_json::Value>;

#[test]
fn a_music_mere_opens_writes_and_reopens_through_the_reservoir() {
    let root = tempfile::tempdir().unwrap();
    let music = DomainId::new("music").unwrap();
    let mere = block_on(async {
        let index = open_reservoir_backend(root.path(), persona()).unwrap();
        let mut reservoir = Store::open(index, persona()).await.unwrap();
        let (record, created) = reservoir.ensure(music.clone(), 1).await.unwrap();
        assert!(created);
        record.id
    });
    assert_eq!(mere, MereId::derive(persona(), &music));

    let practice = Practice {
        piece: "etude".into(),
        bars: 32,
    };
    block_on(async {
        let store = open_mere_backend(root.path(), persona(), mere).unwrap();
        JsonSlots::new(store)
            .save("practice/current", &practice)
            .await
            .unwrap();
    });
    assert!(mere_dir(root.path(), persona(), mere).is_dir());

    // A second process would be refused while the first holds the store; once
    // it is dropped, the same mere reopens with the record intact.
    block_on(async {
        let index = open_reservoir_backend(root.path(), persona()).unwrap();
        let reservoir = Store::open(index, persona()).await.unwrap();
        assert_eq!(reservoir.get(&music).map(|record| record.id), Some(mere));
        let store = open_mere_backend(root.path(), persona(), mere).unwrap();
        let back: Option<Practice> = JsonSlots::new(store)
            .load("practice/current")
            .await
            .unwrap();
        assert_eq!(back, Some(practice));
    });
}

#[test]
fn an_operation_store_opens_beside_its_mere_as_one_owner() {
    // Knot's store is a muniment redb backend of signed operations; the
    // reservoir opens it with the same lifetime rule as any mere's archive.
    let root = tempfile::tempdir().unwrap();
    let knot = block_on(async {
        let index = open_reservoir_backend(root.path(), persona()).unwrap();
        let mut reservoir = Store::open(index, persona()).await.unwrap();
        let (record, _) = reservoir
            .ensure(DomainId::new("knot").unwrap(), 2)
            .await
            .unwrap();
        record.id
    });
    let store = open_mere_archive_backend(root.path(), persona(), knot).unwrap();
    assert!(
        open_mere_archive_backend(root.path(), persona(), knot).is_err(),
        "an operation store has one owner"
    );
    block_on(async {
        store.put("op/0001", b"signed operation").await.unwrap();
        assert_eq!(
            store.get("op/0001").await.unwrap().as_deref(),
            Some(&b"signed operation"[..])
        );
    });
}

#[test]
fn music_values_can_require_both_persona_and_domain_custody_after_reopen() {
    struct Gate(AtomicBool);

    impl StoreCustody for Gate {
        fn writable(&self) -> Result<(), String> {
            self.0
                .load(Ordering::SeqCst)
                .then_some(())
                .ok_or_else(|| "locked".to_owned())
        }
    }

    fn key(secret: &[u8]) -> SharedSealer {
        Arc::new(sporran::WalletEpochSealer::from_epoch(
            persona(),
            sporran::wallet_store::KeyEpochId(Uuid::from_u128(5)),
            secret,
        ))
    }

    let root = tempfile::tempdir().unwrap();
    let mere = MereId::derive(persona(), &DomainId::new("music").unwrap());
    let persona_gate = Arc::new(Gate(AtomicBool::new(true)));
    let domain_gate = Arc::new(Gate(AtomicBool::new(true)));
    let open = |persona_key: &[u8], domain_key: &[u8]| {
        let raw = open_mere_backend(root.path(), persona(), mere).unwrap();
        let base = Custodied::new(
            SealedValues::new(raw, key(persona_key)),
            persona_gate.clone(),
        );
        Custodied::new(
            SealedValues::new(base, key(domain_key)),
            domain_gate.clone(),
        )
    };
    pollster::block_on(async {
        const SLOT: &str = "practice/current";
        const PRACTICE: &[u8] = b"chromatic etude";
        let store = open(b"persona", b"domain");
        store.put(SLOT, PRACTICE).await.unwrap();
        drop(store);

        assert!(open(b"wrong", b"domain").get(SLOT).await.is_err());
        assert!(open(b"persona", b"wrong").get(SLOT).await.is_err());

        let store = open(b"persona", b"domain");
        for gate in [&persona_gate, &domain_gate] {
            gate.0.store(false, Ordering::SeqCst);
            assert!(store.list("practice/").await.is_err());
            assert!(store.get(SLOT).await.is_err());
            assert!(store.delete(SLOT).await.is_err());
            gate.0.store(true, Ordering::SeqCst);
        }
        assert_eq!(store.get(SLOT).await.unwrap().as_deref(), Some(PRACTICE));
    });
}

#[test]
fn large_values_reopen_through_bounded_custody_calls() {
    use eidetic::{Hash, PayloadSealer, SealedBlobRef};

    struct Bounded(sporran::WalletEpochSealer);
    impl PayloadSealer for Bounded {
        fn seal(&self, hash: &Hash, bytes: &[u8]) -> eidetic::Result<(Vec<u8>, SealedBlobRef)> {
            assert!(bytes.len() <= 512 * 1024);
            self.0.seal(hash, bytes)
        }
        fn unseal(
            &self,
            hash: &Hash,
            marker: &SealedBlobRef,
            bytes: &[u8],
        ) -> eidetic::Result<Vec<u8>> {
            assert!(bytes.len() <= 512 * 1024 + 40);
            self.0.unseal(hash, marker, bytes)
        }
    }

    let raw = muniment::MemoryBackend::new();
    let sealer: SharedSealer = Arc::new(Bounded(sporran::WalletEpochSealer::from_epoch(
        persona(),
        sporran::wallet_store::KeyEpochId(Uuid::nil()),
        b"large value fixture",
    )));
    let large = vec![123; 140 * 1024];
    block_on(async {
        let writer = SealedValues::new(raw.clone(), sealer.clone()).with_chunking();
        writer.put("archive", &large).await.unwrap();
        let reader = SealedValues::new(raw.clone(), sealer);
        assert_eq!(reader.get("archive").await.unwrap(), Some(large));
        let original = raw.get("archive").await.unwrap().unwrap();
        let mut stored: serde_json::Value = serde_json::from_slice(&original).unwrap();
        let parts = stored["parts"].as_array_mut().unwrap();
        assert!(parts.len() > 2);
        parts.swap(0, 1);
        raw.put("archive", &serde_json::to_vec(&stored).unwrap())
            .await
            .unwrap();
        assert!(reader.get("archive").await.is_err());
        let mut truncated: serde_json::Value = serde_json::from_slice(&original).unwrap();
        truncated["parts"].as_array_mut().unwrap().pop();
        raw.put("archive", &serde_json::to_vec(&truncated).unwrap())
            .await
            .unwrap();
        assert!(reader.get("archive").await.is_err());
    });
}

#[test]
fn vault_binding_survives_reopen_and_neither_key_alone_opens_domain_records() {
    let root = tempfile::tempdir().unwrap();
    let domain = DomainId::new("music").unwrap();
    let vault = Uuid::new_v4();
    let other = Uuid::new_v4();
    let key = |secret: &[u8]| -> SharedSealer {
        Arc::new(sporran::WalletEpochSealer::from_epoch(
            persona(),
            sporran::wallet_store::KeyEpochId(vault),
            secret,
        ))
    };
    block_on(async {
        let catalog = open_reservoir_backend(root.path(), persona()).unwrap();
        let mut store = Store::open(catalog.clone(), persona()).await.unwrap();
        let (record, created) = store
            .ensure_with_vault(domain.clone(), 1, Some(vault))
            .await
            .unwrap();
        assert!(created);
        drop(store);
        let mut reopened = Store::open(catalog, persona()).await.unwrap();
        assert_eq!(
            reopened.ensure(domain.clone(), 2).await.unwrap(),
            (record.clone(), false)
        );
        assert!(
            reopened
                .ensure_with_vault(domain, 2, Some(other))
                .await
                .is_err()
        );
        let raw = open_mere_archive_backend(root.path(), persona(), record.id).unwrap();
        let base = SealedValues::new(raw.clone(), key(b"persona"));
        let both = base.clone().with_domain_vault(vault, key(b"domain"));
        both.put("take", b"audio").await.unwrap();
        assert!(base.get("take").await.is_err());
        assert!(
            base.clone()
                .with_domain_vault(vault, key(b"another"))
                .get("take")
                .await
                .is_err()
        );
        assert!(
            base.with_domain_vault(other, key(b"domain"))
                .get("take")
                .await
                .is_err()
        );
        assert!(
            SealedValues::new(raw, key(b"wrong"))
                .with_domain_vault(vault, key(b"domain"))
                .get("take")
                .await
                .is_err()
        );
        assert_eq!(both.get("take").await.unwrap().unwrap(), b"audio");
    });
}
