//! Edits that can't be judged yet: their writer's documents haven't arrived, or this
//! machine's clock is behind. They wait beside the log, where nothing reads them, and
//! are judged again when this machine knows more (machine joining D16).

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use muniment::{Backend, WriteOp};
use p2panda_core::cbor::encode_cbor;
use stickleback::{ProcessError, Reject};

use super::{DomainLog, DomainOperation, LOG};

const HELD: &str = "mere.early/v1/";
const UNLISTED: &str = "domain-unlisted";
const LATER: &str = "domain-later";

/// Why an edit is not taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// No list held here names the writer.
    Unlisted(String),
    /// The writer is listed, and its permission isn't here, or not in force by this
    /// machine's clock.
    Later(String),
    Never(String),
}

impl Refusal {
    pub(super) fn reject(self) -> Reject {
        match self {
            Self::Unlisted(why) => Reject::new(UNLISTED, why),
            Self::Later(why) => Reject::new(LATER, why),
            Self::Never(why) => Reject::new("domain-admission", why),
        }
    }
}

impl From<String> for Refusal {
    fn from(why: String) -> Self {
        Self::Never(why)
    }
}

/// How long edits that can't be judged yet are kept, and how many at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Early {
    pub keep: Duration,
    pub most: usize,
    pub most_bytes: u64,
}

impl Default for Early {
    fn default() -> Self {
        Self {
            keep: Duration::from_secs(30 * 24 * 60 * 60),
            most: 1_024,
            most_bytes: 64 * 1024 * 1024,
        }
    }
}

pub(super) fn now_ms() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| {
        u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
    })
}

fn held_key(op: &DomainOperation) -> String {
    format!("{HELD}{}", op.hash)
}

/// What to clear once an edit is judged for good.
pub(super) fn settled(op: &DomainOperation, slot: String) -> [WriteOp; 2] {
    [
        WriteOp::Delete { key: slot },
        WriteOp::Delete { key: held_key(op) },
    ]
}

impl<B: Backend + Clone + Send + Sync + 'static> DomainLog<B> {
    pub fn with_early(mut self, early: Early) -> Self {
        self.early = early;
        self
    }

    /// A writer whose edits are already here was listed once. If no list names it now,
    /// it was removed, and waiting would change nothing.
    pub(super) async fn is_early(
        &self,
        op: &DomainOperation,
        error: &ProcessError,
    ) -> Result<bool, String> {
        let ProcessError::Rejected(reject) = error else {
            return Ok(false);
        };
        Ok(match reject.code {
            LATER => true,
            UNLISTED => self
                .store
                .get_latest_entry(&op.header.verifying_key, &LOG)
                .await
                .map_err(|e| e.to_string())?
                .is_none(),
            _ => false,
        })
    }

    pub(super) async fn hold(&self, op: &DomainOperation, slot: String) -> Result<(), String> {
        let backend = self.store.backend();
        let key = held_key(op);
        if self.held(&key).await?.is_some() {
            return Ok(());
        }
        let record =
            encode_cbor(&stickleback::operation_record(op, true)).map_err(|e| e.to_string())?;
        let size = record.len() as u64;
        let (mut count, mut bytes) = (1, size);
        for other in backend.list(HELD).await.map_err(|e| e.to_string())? {
            count += 1;
            bytes += self.held(&other).await?.map_or(0, |(_, size)| size);
        }
        if count > self.early.most || bytes > self.early.most_bytes {
            return Err("too many edits here are waiting for their writers' documents".into());
        }
        let since = encode_cbor(&(now_ms(), size)).map_err(|e| e.to_string())?;
        backend
            .apply(&[
                WriteOp::Put {
                    key: slot,
                    value: record,
                },
                WriteOp::Put { key, value: since },
            ])
            .await
            .map_err(|e| e.to_string())
    }

    /// When a held edit arrived, and its size.
    async fn held(&self, key: &str) -> Result<Option<(u64, u64)>, String> {
        let found = self.store.backend().get(key).await;
        found
            .map_err(|e| e.to_string())?
            .map(|bytes| p2panda_core::cbor::decode_cbor(bytes.as_slice()))
            .transpose()
            .map_err(|e| e.to_string())
    }

    pub(super) async fn overdue(&self, op: &DomainOperation) -> Result<bool, String> {
        let held = self.held(&held_key(op)).await?;
        let keep = u64::try_from(self.early.keep.as_millis()).unwrap_or(u64::MAX);
        Ok(held.is_some_and(|(since, _)| now_ms().saturating_sub(since) >= keep))
    }
}

#[cfg(test)]
#[path = "replica_early_tests.rs"]
mod tests;
