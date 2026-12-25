use std::cell::RefCell;
use std::sync::{Arc, Mutex};

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use muniment::Backend;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use async_trait::async_trait;
use eidetic::{Hash, PayloadSealer, SealedBlobRef};
use muniment::{StoreError, TransactFn, TransactionReader, WriteOp};

const CHUNKED_FORMAT: &str = "mere.custody-chunks/v1";
const PART_BYTES: usize = 256 * 1024;
const OLD_FRAME_TAG: &[u8] = b"\0mere.part.1";
const FRAME_TAG: &[u8] = b"\0mere.part.2";

const SEALED_FORMAT: &str = "pandect-retained-value-v1";
const COMPACT: &[u8] = b"\0mere.sealed/2\n";

pub type SharedSealer = Arc<dyn PayloadSealer + Send + Sync>;

/// A sealed value is `COMPACT` and then its parts in postcard. Values sealed
/// before that are JSON (`Stored`), with each byte written as a number, and are
/// still read.
#[derive(Serialize, Deserialize)]
pub struct Part {
    pub hash: Hash,
    pub seal: SealedBlobRef,
    pub ciphertext: Vec<u8>,
}

/// The parts of a value as it is stored, still sealed.
pub fn parts(bytes: &[u8]) -> Result<Vec<Part>, StoreError> {
    let sealed = bytes.strip_prefix(COMPACT);
    let read = sealed.and_then(|parts| postcard::take_from_bytes(parts).ok());
    match read {
        Some((parts, [])) => Ok(parts),
        _ => Err(refusal("value is not sealed")),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    format: String,
    hash: Hash,
    seal: SealedBlobRef,
    ciphertext: Vec<u8>,
}

#[derive(Deserialize)]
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Inner {
    key: String,
    salt: [u8; 16],
    bytes: Vec<u8>,
}

fn refusal(message: &str) -> StoreError {
    StoreError::Backend(message.to_owned())
}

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

/// Whether a key names one line of a `.jsonl` file (see muniment's
/// `DirectoryBackend`), whose value has to be a line of JSON.
fn is_line(key: &str) -> bool {
    key.rsplit_once('/')
        .is_some_and(|(log, _)| log.ends_with(".jsonl"))
}

impl StoreCodec {
    fn seal(&self, key: &str, bytes: &[u8]) -> Result<Vec<u8>, StoreError> {
        let sealed = self.seal_value(key, bytes)?;
        Ok(match is_line(key) {
            true => format!("\"{}\"", BASE64.encode(sealed)).into_bytes(),
            false => sealed,
        })
    }

    fn unseal(&self, key: &str, bytes: &[u8]) -> Result<Vec<u8>, StoreError> {
        let line = bytes.strip_prefix(b"\"").filter(|_| is_line(key));
        match line.and_then(|line| line.strip_suffix(b"\"")) {
            Some(line) => {
                let sealed = BASE64.decode(line);
                self.unseal_value(key, &sealed.map_err(|_| refusal("value is not sealed"))?)
            },
            None => self.unseal_value(key, bytes),
        }
    }

    fn seal_value(&self, key: &str, bytes: &[u8]) -> Result<Vec<u8>, StoreError> {
        match &self.vault {
            None => self.persona.seal(key, bytes),
            Some((id, vault)) => {
                let bound = format!("\0mere.domain-vault/v1/{id}/{key}");
                self.persona.seal(&bound, &vault.seal(&bound, bytes)?)
            },
        }
    }

    fn unseal_value(&self, key: &str, bytes: &[u8]) -> Result<Vec<u8>, StoreError> {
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

    pub fn with_chunking(mut self) -> Self {
        self.codec.persona.chunk_large_values = true;
        self
    }
}

impl ValueCodec {
    pub fn chunked(sealer: SharedSealer) -> Self {
        Self {
            sealer,
            chunk_large_values: true,
        }
    }

    fn seal_part(&self, cleartext: &[u8]) -> Result<Part, StoreError> {
        let hash = Hash::of(cleartext);
        let (ciphertext, seal) = self
            .sealer
            .seal(&hash, cleartext)
            .map_err(|error| refusal(&format!("seal value: {error}")))?;
        Ok(Part {
            hash,
            seal,
            ciphertext,
        })
    }

    pub fn seal(&self, key: &str, bytes: &[u8]) -> Result<Vec<u8>, StoreError> {
        let salt = *Uuid::new_v4().as_bytes();
        let cleartext = postcard::to_allocvec(&(key, salt, bytes))
            .map_err(|_| refusal("encode sealed value"))?;
        let most = match self.chunk_large_values {
            true => PART_BYTES,
            false => cleartext.len(),
        };
        let record = Uuid::new_v4();
        let chunks = cleartext.chunks(most);
        let count = (chunks.len() as u64).to_be_bytes();
        let parts = chunks.zip(0_u64..).map(|(bytes, at)| {
            let at = at.to_be_bytes();
            self.seal_part(&[FRAME_TAG, record.as_bytes(), &at, &count, bytes].concat())
        });
        let parts: Vec<Part> = parts.collect::<Result<_, _>>()?;
        postcard::to_extend(&parts, COMPACT.to_vec()).map_err(|_| refusal("encode sealed parts"))
    }

    fn unseal_part(&self, part: Part) -> Result<Vec<u8>, StoreError> {
        let cleartext = self
            .sealer
            .unseal(&part.hash, &part.seal, &part.ciphertext)
            .map_err(|error| refusal(&format!("unseal value: {error}")))?;
        if Hash::of(&cleartext) != part.hash {
            return Err(refusal("sealed value content hash mismatch"));
        }
        Ok(cleartext)
    }

    pub fn unseal(&self, key: &str, bytes: &[u8]) -> Result<Vec<u8>, StoreError> {
        if !bytes.starts_with(COMPACT) {
            return self.unseal_old(key, bytes);
        }
        let parts = parts(bytes)?;
        let most = match parts.len() {
            1 => usize::MAX,
            _ => PART_BYTES,
        };
        let cleartext = self.join(parts, FRAME_TAG, most)?;
        let ((held, _, value), rest): ((String, [u8; 16], Vec<u8>), _) =
            postcard::take_from_bytes(&cleartext).map_err(|_| refusal("decode sealed value"))?;
        if held != key || !rest.is_empty() {
            return Err(refusal("sealed value key mismatch"));
        }
        Ok(value)
    }

    fn unseal_old(&self, key: &str, bytes: &[u8]) -> Result<Vec<u8>, StoreError> {
        let part = |envelope: Envelope| match envelope.format.as_str() {
            SEALED_FORMAT => Ok(Part {
                hash: envelope.hash,
                seal: envelope.seal,
                ciphertext: envelope.ciphertext,
            }),
            _ => Err(refusal("unsupported sealed value format")),
        };
        let stored: Stored =
            serde_json::from_slice(bytes).map_err(|_| refusal("value is not sealed"))?;
        let cleartext = match stored {
            Stored::Single(envelope) => self.unseal_part(part(envelope)?)?,
            Stored::Chunked(chunks) => {
                if chunks.format != CHUNKED_FORMAT || chunks.parts.len() < 2 {
                    return Err(refusal("invalid sealed chunks"));
                }
                let parts = chunks.parts.into_iter().map(part);
                self.join(parts.collect::<Result<_, _>>()?, OLD_FRAME_TAG, PART_BYTES)?
            },
        };
        let inner: Inner =
            serde_json::from_slice(&cleartext).map_err(|_| refusal("decode sealed value"))?;
        if inner.key != key {
            return Err(refusal("sealed value key mismatch"));
        }
        Ok(inner.bytes)
    }

    fn join(&self, parts: Vec<Part>, tag: &[u8], most: usize) -> Result<Vec<u8>, StoreError> {
        let count = parts.len();
        let mut record = None;
        let mut clear = Vec::new();
        for (i, part) in parts.into_iter().enumerate() {
            let frame = self.unseal_part(part)?;
            let (header, payload) = frame
                .strip_prefix(tag)
                .and_then(|frame| frame.split_at_checked(32))
                .ok_or_else(|| refusal("invalid sealed chunk frame"))?;
            let id = Uuid::from_slice(&header[..16]).map_err(|_| refusal("invalid chunk id"))?;
            if *record.get_or_insert(id) != id
                || header[16..24] != (i as u64).to_be_bytes()
                || header[24..32] != (count as u64).to_be_bytes()
                || payload.is_empty()
                || payload.len() > most
                || (i + 1 < count && payload.len() != most)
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
