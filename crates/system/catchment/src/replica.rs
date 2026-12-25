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
    OperationProcessor, Reject, StoreTarget, WriterKey, author_head, observed_frontier,
    sign_elsewhere, stable_writer_subject, validate_causal_metadata,
};

#[path = "replica_early.rs"]
mod early;
#[path = "replica_signer.rs"]
mod signer;
pub use early::{Early, Refusal};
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
    /// The master's word for the signing key. Absent when a listed machine signed
    /// with its own key, as every new edit does.
    pub writer: Option<DerivedKeyAttestation>,
    /// The date a listed machine puts on its edit, for its permission's dates.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_ms: Option<u64>,
}

/// Whose key signed an edit, for the receiver to look up in what it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignedBy {
    /// A key this master vouched for inside the edit.
    Master([u8; 32]),
    /// A machine's own author key, and the device the edit says it came from. Only
    /// a device list can say whose key it is, and whether the two belong together.
    Machine {
        key: [u8; 32],
        device: [u8; 32],
        at_ms: Option<u64>,
    },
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

impl<F, E> OperationPolicy<DomainHeader> for Policy<F>
where
    F: Fn(SignedBy, &GroupCiphertext) -> Result<(), E> + Send + Sync,
    E: Into<Refusal>,
{
    type LogId = u64;
    fn admit(&self, op: &DomainOperation) -> Result<Admission<u64>, Reject> {
        let head = &op.header.extensions;
        if head.topic != self.topic {
            return Err(Reject::new("wrong-mere", "different domain log"));
        }
        validate_causal_metadata(op, &head.parents, CausalLimits::default())
            .map_err(|e| Reject::new("domain-causality", e.to_string()))?;
        let signer = *op.header.verifying_key.as_bytes();
        let signed_by = match &head.writer {
            None => SignedBy::Machine {
                key: signer,
                device: head.device,
                at_ms: head.at_ms,
            },
            Some(word) => {
                let salt = writer_salt(self.topic, head.device);
                stable_writer_subject(signer, Some(word), &salt)
                    .map(SignedBy::Master)
                    .map_err(|e| Reject::new(e.code(), e.to_string()))?
            },
        };
        let sealed = envelope(op).map_err(|e| Reject::new("domain-envelope", e))?;
        (self.admits)(signed_by, &sealed).map_err(|e| e.into().reject())?;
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
    early: Early,
}

impl<B: Backend + Clone + Send + Sync + 'static> DomainLog<B> {
    pub fn new(mere: MereId, backend: B) -> Self {
        Self {
            intake: Default::default(),
            topic: topic(mere),
            store: MunimentStore::new(backend),
            early: Early::default(),
        }
    }

    /// Whether the edit is in the log now. One that can't be judged yet, or that waits
    /// for its writer's last, is kept beside the log and answers no.
    pub async fn accept<E: Into<Refusal>>(
        &self,
        op: &DomainOperation,
        admits: impl Fn(SignedBy, &GroupCiphertext) -> Result<(), E> + Send + Sync,
    ) -> Result<bool, String> {
        let _guard = self.intake.lock().await;
        let processor = OperationProcessor::new(
            self.store.clone(),
            Policy {
                topic: self.topic,
                admits,
            },
        );
        let prefix = format!("mere.pending/v1/{}/", op.header.verifying_key);
        let slot = format!("{prefix}{:010}/{}", op.header.seq_num, op.hash);
        if let Err(error) = processor.preflight(op) {
            return match self.is_early(op, &error).await? {
                true => self.hold(op, slot).await.map(|()| false),
                false => Err(error.to_string()),
            };
        }
        if self.waits_for_predecessor(op).await? {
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
            .process_with_writes(op, &early::settled(op, slot))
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

    /// How many kept edits were taken or refused.
    async fn drain<F, E>(
        &self,
        processor: &OperationProcessor<B, DomainHeader, Policy<F>>,
        prefix: &str,
    ) -> Result<usize, String>
    where
        F: Fn(SignedBy, &GroupCiphertext) -> Result<(), E> + Send + Sync,
        E: Into<Refusal>,
    {
        let backend = self.store.backend();
        let mut moved = 0;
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
            let overdue = self.overdue(&stored).await?;
            if self.waits_for_predecessor(&stored).await? && !overdue {
                continue;
            }
            let settled = early::settled(&stored, slot);
            match processor.process_with_writes(&stored, &settled).await {
                Ok(_) => moved += 1,
                Err(stickleback::ProcessError::Store(error)) => return Err(error.to_string()),
                Err(stickleback::ProcessError::MissingPredecessor { .. }) if !overdue => {},
                Err(reason) if !overdue && self.is_early(&stored, &reason).await? => {},
                Err(reason) => {
                    let refused = WriteOp::Put {
                        key: format!("mere.refused/v1/{}", stored.hash),
                        value: reason.to_string().into_bytes(),
                    };
                    let writes: Vec<_> = settled.into_iter().chain([refused]).collect();
                    backend.apply(&writes).await.map_err(|e| e.to_string())?;
                    moved += 1;
                },
            }
        }
        Ok(moved)
    }

    /// Judges every kept edit again, and says how many were taken or refused. Call it
    /// when this machine has learnt of new documents, and now and then for its clock.
    pub async fn recover<E: Into<Refusal>>(
        &self,
        admits: impl Fn(SignedBy, &GroupCiphertext) -> Result<(), E> + Send + Sync,
    ) -> Result<usize, String> {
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

    /// Signs under the master's word, for a host with no listed key.
    pub fn sign(
        &self,
        identity: &dyn DomainSigner,
        device: [u8; 32],
        history: &[CausalEntry<u64>],
        sealed: &GroupCiphertext,
    ) -> Result<DomainOperation, String> {
        let salt = writer_salt(self.topic, device);
        let word = identity.attest(&salt)?;
        let public = *word.check(&salt).map_err(|e| e.to_string())?.derived();
        self.build(public, device, Some(word), history, sealed, |message| {
            identity.sign_message(&salt, message)
        })
    }

    /// Signs with a machine's own author key.
    pub fn sign_as_machine(
        &self,
        key: &dyn WriterKey,
        device: [u8; 32],
        history: &[CausalEntry<u64>],
        sealed: &GroupCiphertext,
    ) -> Result<DomainOperation, String> {
        self.build(key.public_key(), device, None, history, sealed, |message| {
            key.sign(message).map_err(|e| e.to_string())
        })
    }

    fn build(
        &self,
        public: [u8; 32],
        device: [u8; 32],
        writer: Option<DerivedKeyAttestation>,
        history: &[CausalEntry<u64>],
        sealed: &GroupCiphertext,
        sign: impl Fn(&[u8]) -> Result<[u8; 64], String>,
    ) -> Result<DomainOperation, String> {
        let (seq, back) = author_head(history, public, &LOG).map_err(|e| e.to_string())?;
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
            at_ms: writer.is_none().then(early::now_ms),
            writer,
        };
        let header = sign_elsewhere(builder, extensions, public, sign)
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
            let persona = InMemoryProvider::from_seed([7; 32]);
            let mut keys = DataKeyring::new();
            keys.rotate_random().unwrap();
            let admits = |root, _: &GroupCiphertext| {
                if root == SignedBy::Master(persona.master_public_key().to_bytes()) {
                    Ok(())
                } else {
                    Err("off roster".to_string())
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
                    .accept(&first, |_, _| Err("removed".to_string()))
                    .await
                    .is_err()
            );
        });
    }

    /// The header as edits already on disk were written.
    #[derive(Serialize)]
    struct OldHeader {
        topic: [u8; 32],
        device: [u8; 32],
        parents: Vec<[u8; 32]>,
        writer: DerivedKeyAttestation,
    }

    #[test]
    fn an_edit_written_before_machines_signed_still_reads_and_hashes_the_same() {
        let persona = InMemoryProvider::from_seed([7; 32]);
        let writer = persona.attest_derived_key(b"salt").unwrap();
        let (topic, device, parents) = ([1; 32], [2; 32], vec![[3; 32]]);
        let old = encode_cbor(&OldHeader {
            topic,
            device,
            parents: parents.clone(),
            writer: writer.clone(),
        })
        .unwrap();
        let read: DomainHeader = decode_cbor_strict(old.as_slice()).unwrap();
        assert_eq!(read.writer, Some(writer));
        assert_eq!(encode_cbor(&read).unwrap(), old);
    }

    #[test]
    fn a_machine_signs_an_edit_as_itself_and_only_its_own_name_reaches_the_receiver() {
        pollster::block_on(async {
            let log = DomainLog::new(MereId(uuid::Uuid::from_u128(11)), MemoryBackend::new());
            let machine = identity::Ed25519Keypair::from_seed([9; 32]);
            let name = machine.public_key().to_bytes();
            let mut keys = DataKeyring::new();
            keys.rotate_random().unwrap();
            let sealed = keys.seal_random(b"edit").unwrap();
            let listed = |by, _: &GroupCiphertext| match by {
                SignedBy::Machine {
                    key,
                    device,
                    at_ms: Some(_),
                } if (key, device) == (name, [1; 32]) => Ok(()),
                _ => Err("off".to_string()),
            };

            let edit = log
                .sign_as_machine(&machine, [1; 32], &[], &sealed)
                .unwrap();
            assert!(edit.header.extensions.writer.is_none());
            assert!(log.accept(&edit, listed).await.unwrap());

            let next = log
                .sign_as_machine(&machine, [1; 32], &[entry(&edit)], &sealed)
                .unwrap();
            let dropped = |_, _: &GroupCiphertext| Err("off the list".to_string());
            assert!(log.accept(&next, dropped).await.is_err());

            let elsewhere = log
                .sign_as_machine(&machine, [2; 32], &[], &sealed)
                .unwrap();
            assert!(log.accept(&elsewhere, listed).await.is_err());

            let stranger = identity::Ed25519Keypair::from_seed([10; 32]);
            let theirs = log
                .sign_as_machine(&stranger, [1; 32], &[], &sealed)
                .unwrap();
            assert!(log.accept(&theirs, listed).await.is_err());

            let persona = InMemoryProvider::from_seed([7; 32]);
            let vouched = log.sign(&persona, [2; 32], &[], &sealed).unwrap();
            let word = encode_cbor(&vouched.header.extensions.writer).unwrap();
            let sent = vouched.header.encode();
            let at = sent
                .windows(word.len())
                .position(|part| part == word)
                .unwrap();
            const NULL: &[u8] = &[0xf6];
            let stripped = [&sent[..at], NULL, &sent[at + word.len()..]].concat();
            assert!(Header::<DomainHeader>::decode(&sent).is_ok());
            let refused = Header::<DomainHeader>::decode(&stripped).unwrap_err();
            assert!(refused.to_string().contains("signature"), "{refused}");
        });
    }
}
