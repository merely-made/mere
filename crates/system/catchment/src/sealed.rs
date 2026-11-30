// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Sealing a store's values: a muniment backend whose values are sealed by
//! the persona's custody before they reach the inner backend. A mere's
//! retained store is sealed this way when its owner composes it over custody.

use std::cell::RefCell;
use std::sync::{Arc, Mutex};

use muniment::Backend;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use async_trait::async_trait;
use eidetic::{Hash, PayloadSealer, SealedBlobRef};
use muniment::{StoreError, TransactFn, TransactionReader, WriteOp};

const CHUNKED_FORMAT: &str = "mere.custody-chunks/v1";
// Each custody request carries one authenticated part, below the 512 KiB door limit.
const PART_BYTES: usize = 256 * 1024;
const FRAME_TAG: &[u8] = b"\0mere.part.1";

const SEALED_FORMAT: &str = "pandect-retained-value-v1";

/// A sealer shared across the store's handles. Custody-backed sealers are
/// `Send + Sync`; the seal and unseal calls may block briefly on custody.
pub type SharedSealer = Arc<dyn PayloadSealer + Send + Sync>;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    format: String,
    hash: Hash,
    seal: SealedBlobRef,
    ciphertext: Vec<u8>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Chunked {
    format: String,
    parts: Vec<Envelope>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Stored {
    Single(Envelope),
    Chunked(Chunked),
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Inner {
    key: String,
    // Inside the ciphertext, so the exposed digest cannot be used to guess a
    // small page or to correlate two identical writes.
    salt: [u8; 16],
    bytes: Vec<u8>,
}

fn refusal(message: &str) -> StoreError {
    StoreError::Backend(message.to_owned())
}

/// A backend whose values are sealed by a [`PayloadSealer`] before they reach
/// the inner backend, and authenticated against their key on the way out.
///
/// Keys stay visible (the BLAKE3 of an address and of a text are visible; the
/// text, the title-bearing records and the setting are not). There is no
/// cleartext fallback: an unreadable value is an error, never an empty slot.
/// Authentication detects tampering and transplantation between keys; it does
/// not detect replay of an older valid value at the same key.
#[derive(Clone)]
pub struct SealedValues<B> {
    backend: B,
    codec: StoreCodec,
}

#[derive(Clone)]
pub struct ValueCodec {
    sealer: SharedSealer,
    chunk_large_values: bool,
}

#[derive(Clone)]
struct StoreCodec {
    persona: ValueCodec,
    vault: Option<(Uuid, ValueCodec)>,
}

impl StoreCodec {
    fn seal(&self, key: &str, bytes: &[u8]) -> Result<Vec<u8>, StoreError> {
        match &self.vault {
            None => self.persona.seal(key, bytes),
            Some((id, vault)) => {
                let bound = format!("\0mere.domain-vault/v1/{id}/{key}");
                self.persona.seal(&bound, &vault.seal(&bound, bytes)?)
            },
        }
    }

    fn unseal(&self, key: &str, bytes: &[u8]) -> Result<Vec<u8>, StoreError> {
        match &self.vault {
            None => self.persona.unseal(key, bytes),
            Some((id, vault)) => {
                let bound = format!("\0mere.domain-vault/v1/{id}/{key}");
                vault.unseal(&bound, &self.persona.unseal(&bound, bytes)?)
            },
        }
    }
}

impl<B> SealedValues<B> {
    pub fn new(backend: B, sealer: SharedSealer) -> Self {
        Self {
            backend,
            codec: StoreCodec {
                persona: ValueCodec {
                    sealer,
                    chunk_large_values: false,
                },
                vault: None,
            },
        }
    }

    /// Add the independently released key chosen when this domain was created.
    /// The persona's outer envelope binds both the vault id and the slot.
    /// A reader with only the persona key cannot read this as an ordinary value.
    pub fn with_domain_vault(mut self, id: Uuid, sealer: SharedSealer) -> Self {
        self.codec.vault = Some((
            id,
            ValueCodec {
                sealer,
                chunk_large_values: true,
            },
        ));
        self.with_chunking()
    }

    /// Use bounded custody requests for large values. Small values keep the
    /// existing envelope, including when reopened by another implementation.
    pub fn with_chunking(mut self) -> Self {
        self.codec.persona.chunk_large_values = true;
        self
    }
}

impl ValueCodec {
    /// Authenticate a portable payload against its purpose inside custody.
    /// Each call to the supplied sealer stays within the custody wire bound.
    pub fn chunked(sealer: SharedSealer) -> Self {
        Self {
            sealer,
            chunk_large_values: true,
        }
    }
    fn seal_part(&self, cleartext: &[u8]) -> Result<Envelope, StoreError> {
        let hash = Hash::of(cleartext);
        let (ciphertext, seal) = self
            .sealer
            .seal(&hash, cleartext)
            .map_err(|error| refusal(&format!("seal value: {error}")))?;
        Ok(Envelope {
            format: SEALED_FORMAT.to_owned(),
            hash,
            seal,
            ciphertext,
        })
    }

    pub fn seal(&self, key: &str, bytes: &[u8]) -> Result<Vec<u8>, StoreError> {
        let cleartext = serde_json::to_vec(&Inner {
            key: key.to_owned(),
            salt: *Uuid::new_v4().as_bytes(),
            bytes: bytes.to_vec(),
        })
        .map_err(|_| refusal("encode sealed value"))?;
        if !self.chunk_large_values || cleartext.len() <= PART_BYTES {
            return serde_json::to_vec(&self.seal_part(&cleartext)?)
                .map_err(|_| refusal("encode sealed envelope"));
        }
        // Every encrypted frame binds its position, total count and a fresh
        // record id. The id stays inside custody, so a part's exposed digest
        // cannot be used to guess its bytes.
        let record = Uuid::new_v4();
        let count = cleartext.len().div_ceil(PART_BYTES);
        let mut parts = Vec::with_capacity(count);
        for (i, bytes) in cleartext.chunks(PART_BYTES).enumerate() {
            let frame = [
                FRAME_TAG,
                record.as_bytes(),
                &(i as u64).to_be_bytes(),
                &(count as u64).to_be_bytes(),
                bytes,
            ]
            .concat();
            parts.push(self.seal_part(&frame)?);
        }
        serde_json::to_vec(&Chunked {
            format: CHUNKED_FORMAT.into(),
            parts,
        })
        .map_err(|_| refusal("encode sealed chunks"))
    }

    fn unseal_part(&self, envelope: Envelope) -> Result<Vec<u8>, StoreError> {
        if envelope.format != SEALED_FORMAT {
            return Err(refusal("unsupported sealed value format"));
        }
        let cleartext = self
            .sealer
            .unseal(&envelope.hash, &envelope.seal, &envelope.ciphertext)
            .map_err(|error| refusal(&format!("unseal value: {error}")))?;
        if Hash::of(&cleartext) != envelope.hash {
            return Err(refusal("sealed value content hash mismatch"));
        }
        Ok(cleartext)
    }

    pub fn unseal(&self, key: &str, bytes: &[u8]) -> Result<Vec<u8>, StoreError> {
        let stored: Stored =
            serde_json::from_slice(bytes).map_err(|_| refusal("value is not sealed"))?;
        let cleartext = match stored {
            Stored::Single(envelope) => self.unseal_part(envelope)?,
            Stored::Chunked(chunks) => self.unseal_chunks(chunks)?,
        };
        let inner: Inner =
            serde_json::from_slice(&cleartext).map_err(|_| refusal("decode sealed value"))?;
        if inner.key != key {
            return Err(refusal("sealed value key mismatch"));
        }
        Ok(inner.bytes)
    }

    fn unseal_chunks(&self, chunks: Chunked) -> Result<Vec<u8>, StoreError> {
        let count = chunks.parts.len();
        if chunks.format != CHUNKED_FORMAT || count < 2 {
            return Err(refusal("invalid sealed chunks"));
        }
        let mut record = None;
        let mut clear = Vec::new();
        for (i, part) in chunks.parts.into_iter().enumerate() {
            let frame = self.unseal_part(part)?;
            let (header, payload) = frame
                .strip_prefix(FRAME_TAG)
                .and_then(|frame| frame.split_at_checked(32))
                .ok_or_else(|| refusal("invalid sealed chunk frame"))?;
            let id = Uuid::from_slice(&header[..16]).map_err(|_| refusal("invalid chunk id"))?;
            if *record.get_or_insert(id) != id
                || header[16..24] != (i as u64).to_be_bytes()
                || header[24..32] != (count as u64).to_be_bytes()
                || payload.is_empty()
                || payload.len() > PART_BYTES
                || (i + 1 < count && payload.len() != PART_BYTES)
            {
                return Err(refusal("sealed chunk does not belong at this position"));
            }
            clear.extend_from_slice(payload);
        }
        Ok(clear)
    }
}

impl StoreCodec {
    fn seal_ops(&self, ops: &[WriteOp]) -> Result<Vec<WriteOp>, StoreError> {
        ops.iter()
            .map(|op| match op {
                WriteOp::Put { key, value } => Ok(WriteOp::Put {
                    key: key.clone(),
                    value: self.seal(key, value)?,
                }),
                WriteOp::Delete { key } => Ok(WriteOp::Delete { key: key.clone() }),
            })
            .collect()
    }
}

struct SealedReader<'a> {
    inner: &'a dyn TransactionReader,
    codec: &'a StoreCodec,
    failure: RefCell<Option<StoreError>>,
}

impl TransactionReader for SealedReader<'_> {
    fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.inner
            .get(key)
            .and_then(|stored| {
                stored
                    .map(|bytes| self.codec.unseal(key, &bytes))
                    .transpose()
            })
            .inspect_err(|error| *self.failure.borrow_mut() = Some(error.clone()))
    }

    fn list(&self, prefix: &str) -> Result<Vec<String>, StoreError> {
        self.inner
            .list(prefix)
            .inspect_err(|error| *self.failure.borrow_mut() = Some(error.clone()))
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
impl<B: Backend + Sync> Backend for SealedValues<B> {
    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.backend
            .get(key)
            .await?
            .map(|bytes| self.codec.unseal(key, &bytes))
            .transpose()
    }

    async fn put(&self, key: &str, bytes: &[u8]) -> Result<(), StoreError> {
        self.backend.put(key, &self.codec.seal(key, bytes)?).await
    }

    async fn delete(&self, key: &str) -> Result<(), StoreError> {
        self.backend.delete(key).await
    }

    async fn list(&self, prefix: &str) -> Result<Vec<String>, StoreError> {
        self.backend.list(prefix).await
    }

    async fn scan(&self, start: &str, end: &str) -> Result<Vec<String>, StoreError> {
        self.backend.scan(start, end).await
    }

    async fn apply(&self, ops: &[WriteOp]) -> Result<(), StoreError> {
        self.backend.apply(&self.codec.seal_ops(ops)?).await
    }

    async fn transact(&self, transaction: TransactFn) -> Result<(), StoreError> {
        let codec = self.codec.clone();
        // The transaction interface aborts by returning an empty batch. Carry
        // the custody error back to the caller after the backend releases its lock.
        let failure = Arc::new(Mutex::new(None));
        let outcome = Arc::clone(&failure);
        self.backend
            .transact(Box::new(move |inner| {
                let reader = SealedReader {
                    inner,
                    codec: &codec,
                    failure: RefCell::new(None),
                };
                let ops = transaction(&reader);
                let result = match reader.failure.into_inner() {
                    Some(error) => Err(error),
                    None => codec.seal_ops(&ops),
                };
                match result {
                    Ok(writes) => writes,
                    Err(error) => {
                        *outcome.lock().expect("transaction result") = Some(error);
                        Vec::new()
                    },
                }
            }))
            .await?;
        match failure.lock().expect("transaction result").take() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    fn single_owner(&self) -> bool {
        self.backend.single_owner()
    }
}
