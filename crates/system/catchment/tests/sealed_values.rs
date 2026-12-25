use std::sync::Arc;

use catchment::SealedValues;
use eidetic::{Hash, PayloadSealer};
use identity::PersonaId;
use muniment::{Backend, MemoryBackend};
use serde_json::{Value, json};
use uuid::Uuid;

fn sealer() -> sporran::WalletEpochSealer {
    sporran::WalletEpochSealer::from_epoch(
        PersonaId::from_uuid(Uuid::from_u128(0x5336)),
        sporran::wallet_store::KeyEpochId(Uuid::nil()),
        b"sealed value fixture",
    )
}

fn body(bytes: usize) -> Vec<u8> {
    (0..bytes).map(|n| (n * 7 % 251) as u8).collect()
}

/// A part as it was written before the compact form.
fn old_part(cleartext: &[u8]) -> Value {
    let hash = Hash::of(cleartext);
    let (ciphertext, seal) = sealer().seal(&hash, cleartext).unwrap();
    json!({
        "format": "pandect-retained-value-v1",
        "hash": hash,
        "seal": seal,
        "ciphertext": ciphertext,
    })
}

fn old_value(key: &str, bytes: &[u8]) -> Vec<u8> {
    let inner = json!({ "key": key, "salt": ([7; 16]), "bytes": bytes });
    let inner = serde_json::to_vec(&inner).unwrap();
    let size = 256 * 1024;
    if inner.len() <= size {
        return serde_json::to_vec(&old_part(&inner)).unwrap();
    }
    let count = (inner.len().div_ceil(size) as u64).to_be_bytes();
    let parts = inner.chunks(size).zip(0_u64..).map(|(bytes, at)| {
        let at = at.to_be_bytes();
        old_part(&[b"\0mere.part.1", &[9; 16][..], &at, &count, bytes].concat())
    });
    let parts: Vec<Value> = parts.collect();
    let whole = json!({ "format": "mere.custody-chunks/v1", "parts": parts });
    serde_json::to_vec(&whole).unwrap()
}

#[test]
fn a_sealed_value_is_about_as_large_as_what_it_holds() {
    pollster::block_on(async {
        let raw = MemoryBackend::new();
        let store = SealedValues::new(raw.clone(), Arc::new(sealer())).with_chunking();
        for bytes in [0, 1, 1_000, 256 * 1024, 700_000] {
            store.put("value", &body(bytes)).await.unwrap();
            assert_eq!(store.get("value").await.unwrap(), Some(body(bytes)));
            let held = raw.get("value").await.unwrap().unwrap().len();
            assert!(held < bytes + bytes / 100 + 400, "{bytes} took {held}");
        }
    });
}

#[test]
fn values_sealed_before_the_compact_form_still_open() {
    pollster::block_on(async {
        let raw = MemoryBackend::new();
        let plain = SealedValues::new(raw.clone(), Arc::new(sealer()));
        let chunking = plain.clone().with_chunking();
        for bytes in [10, 300_000] {
            let old = old_value("value", &body(bytes));
            raw.put("value", &old).await.unwrap();
            raw.put("moved", &old).await.unwrap();
            for store in [&plain, &chunking] {
                assert_eq!(store.get("value").await.unwrap(), Some(body(bytes)));
                assert!(store.get("moved").await.is_err(), "it is bound to its key");
            }
        }
    });
}

#[test]
fn a_value_opens_whole_or_not_at_all_whichever_way_its_store_writes() {
    pollster::block_on(async {
        let raw = MemoryBackend::new();
        let plain = SealedValues::new(raw.clone(), Arc::new(sealer()));
        let chunking = plain.clone().with_chunking();
        for (store, other) in [(&plain, &chunking), (&chunking, &plain)] {
            store.put("value", &body(700_000)).await.unwrap();
            assert_eq!(other.get("value").await.unwrap(), Some(body(700_000)));
            let held = raw.get("value").await.unwrap().unwrap();
            raw.put("moved", &held).await.unwrap();
            assert!(other.get("moved").await.is_err(), "it is bound to its key");
            for at in [3, 20, held.len() / 2, held.len() - 1] {
                let mut changed = held.clone();
                changed[at] ^= 1;
                raw.put("value", &changed).await.unwrap();
                assert!(other.get("value").await.is_err(), "byte {at}");
            }
            for wrong in [&held[..held.len() - 1], &[&held[..], b"more"].concat()] {
                raw.put("value", wrong).await.unwrap();
                assert!(other.get("value").await.is_err());
            }
        }
    });
}

#[test]
fn a_line_of_a_log_is_sealed_as_a_line_of_json() {
    pollster::block_on(async {
        let raw = MemoryBackend::new();
        let store = SealedValues::new(raw.clone(), Arc::new(sealer())).with_chunking();
        let vault = store
            .clone()
            .with_domain_vault(Uuid::from_u128(4), Arc::new(sealer()));
        let key = "sessions/a/changes.jsonl/0000000000000000";
        for store in [&store, &vault] {
            store.put(key, &body(300_000)).await.unwrap();
            assert_eq!(store.get(key).await.unwrap(), Some(body(300_000)));
            let held = raw.get(key).await.unwrap().unwrap();
            assert!(!held.contains(&b'\n'));
            let line: String = serde_json::from_slice(&held).unwrap();
            assert!(line.len() < 410_000);
        }
        raw.put(key, &old_value(key, &body(10))).await.unwrap();
        assert_eq!(store.get(key).await.unwrap(), Some(body(10)));
    });
}
