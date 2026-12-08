// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! A mere's signed causal log. The resident supplies live writer admission
//! and custody. Each installed grammar folds its own typed records.

use crate::MereId;
use insigne::DerivedKeyAttestation;
use muniment::{Backend, WriteOp};
use p2panda_core::cbor::{decode_cbor_strict, encode_cbor};
use p2panda_core::{Body, Hash, Header, Operation, Topic, VerifyingKey};
use p2panda_store::topics::TopicStore;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use stickleback::{
    Admission, CausalEntry, CausalLimits, GroupCiphertext, MunimentStore, OperationPolicy,
    OperationProcessor, Reject, StoreTarget, author_head, observed_frontier, sign_elsewhere,
    stable_writer_subject, validate_causal_metadata,
};

#[path = "replica_signer.rs"]
mod signer;
pub use signer::DomainSigner;
const LOG: u64 = 0;

pub fn topic(mere: MereId) -> [u8; 32] {
    *muniment::Hash::of(&[b"mere/domain-log/v1\0".as_slice(), mere.0.as_bytes()].concat())
        .as_bytes()
}

fn writer_salt(topic: [u8; 32], device: [u8; 32]) -> Vec<u8> {
    [b"mere/domain-writer/v1/".as_slice(), &topic, &device].concat()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DomainHeader {
    pub topic: [u8; 32],
    pub device: [u8; 32],
    pub parents: Vec<[u8; 32]>,
    pub writer: DerivedKeyAttestation,
}

pub type DomainOperation = Operation<DomainHeader>;

pub fn envelope(operation: &DomainOperation) -> Result<GroupCiphertext, String> {
    let body = operation.body.as_ref().ok_or("missing domain body")?;
    decode_cbor_strict(body.to_bytes().as_slice()).map_err(|e| e.to_string())
}

pub fn entry(op: &DomainOperation) -> CausalEntry<u64> {
    CausalEntry::from_operation(op, LOG, op.header.extensions.parents.clone())
}

struct Policy<F> {
    topic: [u8; 32],
    admits: F,
}

impl<F> OperationPolicy<DomainHeader> for Policy<F>
where
    F: Fn([u8; 32], &GroupCiphertext) -> Result<(), String> + Send + Sync,
{
    type LogId = u64;
    fn admit(&self, op: &DomainOperation) -> Result<Admission<u64>, Reject> {
        let head = &op.header.extensions;
        if head.topic != self.topic {
            return Err(Reject::new("wrong-mere", "different domain log"));
        }
        validate_causal_metadata(op, &head.parents, CausalLimits::default())
            .map_err(|e| Reject::new("domain-causality", e.to_string()))?;
        let root = stable_writer_subject(
            *op.header.verifying_key.as_bytes(),
            Some(&head.writer),
            &writer_salt(self.topic, head.device),
        )
        .map_err(|e| Reject::new(e.code(), e.to_string()))?;
        let sealed = envelope(op).map_err(|e| Reject::new("domain-envelope", e))?;
        (self.admits)(root, &sealed).map_err(|e| Reject::new("domain-admission", e))?;
        Ok(Admission::keep(StoreTarget::new(
            Topic::from(self.topic),
            LOG,
        )))
    }
}

#[derive(Clone)]
pub struct DomainLog<B: Backend> {
    pub topic: [u8; 32],
    intake: std::sync::Arc<tokio::sync::Mutex<()>>,
    pub store: MunimentStore<B, DomainHeader>,
}

impl<B: Backend + Clone + Send + Sync + 'static> DomainLog<B> {
    pub fn new(mere: MereId, backend: B) -> Self {
        Self {
            intake: Default::default(),
            topic: topic(mere),
            store: MunimentStore::new(backend),
        }
    }

    /// Structural intake before insertion, including on repeats.
    pub async fn accept(
        &self,
        op: &DomainOperation,
        admits: impl Fn([u8; 32], &GroupCiphertext) -> Result<(), String> + Send + Sync,
    ) -> Result<bool, String> {
        let _guard = self.intake.lock().await;
        let processor = OperationProcessor::new(
            self.store.clone(),
            Policy {
                topic: self.topic,
                admits,
            },
        );
        processor.preflight(op).map_err(|e| e.to_string())?;
        let writer = op.header.verifying_key;
        let prefix = format!("mere.pending/v1/{writer}/");
        let slot = format!("{prefix}{:010}/{}", op.header.seq_num, op.hash);
        if self.waits_for_predecessor(op).await? {
            // Never advertise a writer frontier past a hole.
            let bytes =
                encode_cbor(&stickleback::operation_record(op, true)).map_err(|e| e.to_string())?;
            self.store
                .backend()
                .put(&slot, &bytes)
                .await
                .map_err(|e| e.to_string())?;
            return Ok(false);
        }
        let inserted = processor
            .process_with_writes(op, &[WriteOp::Delete { key: slot }])
            .await
            .map_err(|e| e.to_string())?;
        self.drain(&processor, &prefix).await?;
        Ok(inserted)
    }

    async fn waits_for_predecessor(&self, op: &DomainOperation) -> Result<bool, String> {
        let tip = self
            .store
            .get_latest_entry(&op.header.verifying_key, &LOG)
            .await
            .map_err(|e| e.to_string())?;
        let next = tip
            .as_ref()
            .map_or(0, |op| u64::from(op.header.seq_num) + 1);
        Ok(u64::from(op.header.seq_num) > next)
    }

    async fn drain<F>(
        &self,
        processor: &OperationProcessor<B, DomainHeader, Policy<F>>,
        prefix: &str,
    ) -> Result<(), String>
    where
        F: Fn([u8; 32], &GroupCiphertext) -> Result<(), String> + Send + Sync,
    {
        let backend = self.store.backend();
        let mut slots = backend.list(prefix).await.map_err(|e| e.to_string())?;
        slots.sort();
        for slot in slots {
            let Some(raw) = backend.get(&slot).await.map_err(|e| e.to_string())? else {
                continue;
            };
            let record = decode_cbor_strict(raw.as_slice()).map_err(|e| e.to_string())?;
            let stored = stickleback::decode_operation_record(&record)
                .map_err(|e| e.to_string())?
                .ok_or("invalid pending domain record")?;
            if self.waits_for_predecessor(&stored).await? {
                continue;
            }
            match processor
                .process_with_writes(&stored, &[WriteOp::Delete { key: slot.clone() }])
                .await
            {
                Ok(_) => {},
                Err(stickleback::ProcessError::Store(error)) => return Err(error.to_string()),
                Err(stickleback::ProcessError::MissingPredecessor { .. }) => {},
                Err(reason) => {
                    // The writer's predecessor is known. A refused sibling or revoked
                    // writer must never block the next honest writer or a cold restart.
                    backend
                        .apply(&[
                            WriteOp::Put {
                                key: format!("mere.refused/v1/{}", stored.hash),
                                value: reason.to_string().into_bytes(),
                            },
                            WriteOp::Delete { key: slot },
                        ])
                        .await
                        .map_err(|e| e.to_string())?;
                },
            }
        }
        Ok(())
    }

    /// Reconsider parked records after a restart, including a crash between
    /// committing a predecessor and draining its children.
    pub async fn recover(
        &self,
        admits: impl Fn([u8; 32], &GroupCiphertext) -> Result<(), String> + Send + Sync,
    ) -> Result<(), String> {
        let _guard = self.intake.lock().await;
        let processor = OperationProcessor::new(
            self.store.clone(),
            Policy {
                topic: self.topic,
                admits,
            },
        );
        self.drain(&processor, "mere.pending/v1/").await
    }

    /// Durable diagnostics persist when a parked operation leaves the pending queue.
    pub async fn refused_operations(&self) -> Result<BTreeMap<[u8; 32], String>, String> {
        const PREFIX: &str = "mere.refused/v1/";
        let backend = self.store.backend();
        let mut refused = BTreeMap::new();
        for key in backend.list(PREFIX).await.map_err(|e| e.to_string())? {
            let hash = key
                .strip_prefix(PREFIX)
                .and_then(muniment::Hash::from_hex)
                .ok_or("invalid refused operation address")?;
            let bytes = backend
                .get(&key)
                .await
                .map_err(|e| e.to_string())?
                .ok_or("missing refused operation diagnostic")?;
            refused.insert(
                *hash.as_bytes(),
                String::from_utf8(bytes).map_err(|e| e.to_string())?,
            );
        }
        Ok(refused)
    }

    pub async fn pending_operations(&self) -> Result<Vec<DomainOperation>, String> {
        let mut pending = Vec::new();
        for slot in self
            .store
            .backend()
            .list("mere.pending/v1/")
            .await
            .map_err(|e| e.to_string())?
        {
            let Some(bytes) = self
                .store
                .backend()
                .get(&slot)
                .await
                .map_err(|e| e.to_string())?
            else {
                continue;
            };
            let record = decode_cbor_strict(bytes.as_slice()).map_err(|e| e.to_string())?;
            pending.push(
                stickleback::decode_operation_record(&record)
                    .map_err(|e| e.to_string())?
                    .ok_or("invalid pending domain record")?,
            );
        }
        Ok(pending)
    }

    pub async fn operations(&self) -> Result<Vec<DomainOperation>, String> {
        let authors: BTreeMap<VerifyingKey, Vec<u64>> =
            TopicStore::<Topic, VerifyingKey, u64>::resolve(&self.store, &Topic::from(self.topic))
                .await
                .map_err(|e| e.to_string())?;
        let mut ops = Vec::new();
        for (writer, logs) in authors {
            if logs.contains(&LOG) {
                let log = self
                    .store
                    .get_log_entries(&writer, &LOG, None, None)
                    .await
                    .map_err(|e| e.to_string())?
                    .unwrap_or_default();
                ops.extend(log.into_iter().map(|(op, _)| op));
            }
        }
        Ok(ops)
    }

    /// Sign only after the owner has validated the candidate. The caller
    /// serializes local authors from reading their heads until insertion.
    pub fn sign(
        &self,
        identity: &dyn DomainSigner,
        device: [u8; 32],
        history: &[CausalEntry<u64>],
        sealed: &GroupCiphertext,
    ) -> Result<DomainOperation, String> {
        let salt = writer_salt(self.topic, device);
        let writer = identity.attest(&salt)?;
        let checked = writer.check(&salt).map_err(|e| e.to_string())?;
        let public = VerifyingKey::from_bytes(checked.derived()).map_err(|e| e.to_string())?;
        let (seq, back) =
            author_head(history, *public.as_bytes(), &LOG).map_err(|e| e.to_string())?;
        let parents = observed_frontier(history).map_err(|e| e.to_string())?;
        let bytes = encode_cbor(sealed).map_err(|e| e.to_string())?;
        let builder = Header::builder()
            .body(&bytes)
            .seq_num(seq)
            .backlink(back.map(Hash::from));
        let extensions = DomainHeader {
            topic: self.topic,
            device,
            parents,
            writer,
        };
        // Custody signs; a refusal, or a signature that is not the attested
        // writer's, leaves no operation (stickleback checks it).
        let header = sign_elsewhere(builder, extensions, *public.as_bytes(), |message| {
            identity.sign_message(&salt, message)
        })
        .map_err(|refusal| refusal.to_string())?;
        Ok(Operation {
            hash: header.hash(),
            header,
            body: Some(Body::from_bytes(&bytes)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use identity::{IdentityProvider, InMemoryProvider};
    use muniment::MemoryBackend;
    use stickleback::{DataKeyring, causal_projection};

    #[test]
    fn paired_writers_share_one_mere_and_out_of_order_delivery_recovers() {
        pollster::block_on(async {
            let mere = MereId(uuid::Uuid::from_u128(10));
            let origin = DomainLog::new(mere, MemoryBackend::new());
            let replica = DomainLog::new(mere, MemoryBackend::new());
            let other = DomainLog::new(MereId(uuid::Uuid::nil()), MemoryBackend::new());
            // Two local device bindings can even use the same test root.
            let persona = InMemoryProvider::from_seed([7; 32]);
            let mut keys = DataKeyring::new();
            keys.rotate_random().unwrap();
            let admits = |root, _: &GroupCiphertext| {
                if root == persona.master_public_key().to_bytes() {
                    Ok(())
                } else {
                    Err("off roster".into())
                }
            };
            let first = origin
                .sign(&persona, [1; 32], &[], &keys.seal_random(b"mint").unwrap())
                .unwrap();
            assert!(origin.accept(&first, admits).await.unwrap());
            let seen = [entry(&first)];
            let left = origin
                .sign(
                    &persona,
                    [1; 32],
                    &seen,
                    &keys.seal_random(b"first edit").unwrap(),
                )
                .unwrap();
            let right = replica
                .sign(
                    &persona,
                    [2; 32],
                    &seen,
                    &keys.seal_random(b"second edit").unwrap(),
                )
                .unwrap();
            let equivocation = origin
                .sign(
                    &persona,
                    [1; 32],
                    &seen,
                    &keys.seal_random(b"alternate first edit").unwrap(),
                )
                .unwrap();
            let recovering = DomainLog::new(mere, MemoryBackend::new());
            for deferred in [&left, &equivocation] {
                assert!(!recovering.accept(deferred, admits).await.unwrap());
            }
            recovering.accept(&first, admits).await.unwrap();
            recovering.recover(admits).await.unwrap();
            assert!(recovering.pending_operations().await.unwrap().is_empty());
            assert_eq!(recovering.operations().await.unwrap().len(), 2);
            let refused = recovering.refused_operations().await.unwrap();
            assert_eq!(refused.len(), 1);
            assert!(
                refused.contains_key(left.hash.as_bytes())
                    || refused.contains_key(equivocation.hash.as_bytes())
            );
            assert_ne!(left.header.verifying_key, right.header.verifying_key);
            assert!(!replica.accept(&left, admits).await.unwrap());
            assert_eq!(
                replica.pending_operations().await.unwrap()[0].hash,
                left.hash
            );
            let pending = causal_projection(&[entry(&left)]).unwrap();
            assert_eq!(pending.pending[0].missing, vec![*first.hash.as_bytes()]);
            for log in [&origin, &replica] {
                for op in [&first, &right, &left] {
                    log.accept(op, admits).await.unwrap();
                }
                let ops = log.operations().await.unwrap();
                let entries = ops.iter().map(entry).collect::<Vec<_>>();
                assert_eq!(observed_frontier(&entries).unwrap().len(), 2);
                assert!(causal_projection(&entries).unwrap().pending.is_empty());
                assert_eq!(keys.open(&envelope(&left).unwrap()).unwrap(), b"first edit");
            }
            assert!(other.accept(&left, admits).await.is_err());
            assert!(
                replica
                    .accept(&first, |_, _| Err("removed".into()))
                    .await
                    .is_err()
            );
        });
    }
}
