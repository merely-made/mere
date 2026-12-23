use std::pin::pin;
use std::task::{Context, Poll, Waker};

use super::*;

const STEP_BYTES: usize = 64 << 10;

pub(super) const JOURNAL_DIGEST_VERSION: u8 = 2;

#[derive(Serialize, Deserialize)]
pub(super) struct Checkpoint {
    pub(super) cursor: Seq,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) journal_digest: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) journal_digest_version: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) contents_digest: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) core_pack: Option<String>,
}

pub(super) fn at_once<T>(work: impl Future<Output = T>) -> T {
    match pin!(work).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(done) => done,
        Poll::Pending => unreachable!("work without rests never waits"),
    }
}

pub(super) fn journal_digest<G: SessionGraph>(
    digests: &Mutex<DigestChain>,
    journal: &SessionJournal<G>,
    cursor: Seq,
) -> Result<Option<String>, SessionError> {
    let mut chain = digests.lock().unwrap_or_else(PoisonError::into_inner);
    chain.catch_up(journal.log())?;
    Ok(chain.at(cursor.index()).map(|digest| digest.to_hex()))
}

pub(super) fn names_journal<G: SessionGraph>(
    checkpoint: &Checkpoint,
    digests: &Mutex<DigestChain>,
    journal: &SessionJournal<G>,
) -> Result<bool, SessionError> {
    let Some(stored) = &checkpoint.journal_digest else {
        return Ok(false);
    };
    let digest = match checkpoint.journal_digest_version {
        None => journal
            .log()
            .prefix_digest(checkpoint.cursor.index())?
            .map(|digest| digest.to_hex()),
        Some(JOURNAL_DIGEST_VERSION) => journal_digest(digests, journal, checkpoint.cursor)?,
        Some(_) => None,
    };
    Ok(digest.as_ref() == Some(stored))
}

pub(super) fn contents_digest(graph: &[u8], facets: &[u8]) -> String {
    at_once(contents_digest_in_steps(graph, facets, &async || {}))
}

async fn contents_digest_in_steps(
    graph: &[u8],
    facets: &[u8],
    rest: &impl AsyncFn(),
) -> String {
    let mut hasher = blake3::Hasher::new();
    for bytes in [graph, facets] {
        hasher.update(&(bytes.len() as u64).to_le_bytes());
        for step in bytes.chunks(STEP_BYTES) {
            hasher.update(step);
            rest().await;
        }
    }
    hasher.finalize().to_hex().to_string()
}

fn json_into<T: Serialize>(bytes: &mut Vec<u8>, value: &T) -> Result<(), SessionError> {
    Ok(serde_json::to_writer(bytes, value).map_err(|error| StoreError::Codec(error.to_string()))?)
}

async fn facets_json(
    facets: &NodeFacetStore,
    rest: &impl AsyncFn(),
) -> Result<Vec<u8>, SessionError> {
    let mut bytes = br#"{"nodes":{"#.to_vec();
    let mut rested = 0;
    for (at, (node, held)) in facets.iter().enumerate() {
        if at > 0 {
            bytes.push(b',');
        }
        json_into(&mut bytes, node)?;
        bytes.push(b':');
        json_into(&mut bytes, held)?;
        if bytes.len() - rested >= STEP_BYTES {
            rested = bytes.len();
            rest().await;
        }
    }
    bytes.extend_from_slice(b"}}");
    Ok(bytes)
}

pub(super) async fn checkpoint_ops<G: SessionGraph>(
    keys: &Keys,
    graph: &G,
    digests: &Mutex<DigestChain>,
    journal: &SessionJournal<G>,
    cursor: Seq,
    rest: &impl AsyncFn(),
) -> Result<Vec<WriteOp>, SessionError> {
    let journal_digest = journal_digest(digests, journal, cursor)?;
    rest().await;
    let graph_bytes = graph.snapshot_json(rest).await.map_err(StoreError::Codec)?;
    let facets_bytes = facets_json(graph.facets(), rest).await?;
    let contents = contents_digest_in_steps(&graph_bytes, &facets_bytes, rest).await;
    let record = Checkpoint {
        cursor,
        journal_digest,
        journal_digest_version: Some(JOURNAL_DIGEST_VERSION),
        contents_digest: Some(contents),
        core_pack: Some(mere::profile::core::digest().to_owned()),
    };
    Ok(vec![
        WriteOp::Put {
            key: keys.at(GRAPH),
            value: graph_bytes,
        },
        WriteOp::Put {
            key: keys.at(NODE_FACETS_FILE),
            value: facets_bytes,
        },
        pretty(keys.at(CHECKPOINT), &record)?,
    ])
}

pub(super) async fn stored_contents_match<B: Backend>(
    slots: &JsonSlots<B>,
    keys: &Keys,
    checkpoint: &Checkpoint,
) -> Result<bool, SessionError> {
    let Some(expected) = &checkpoint.contents_digest else {
        return Ok(false);
    };
    let Some(graph) = slots.backend().get(&keys.at(GRAPH)).await? else {
        return Ok(false);
    };
    let facets = slots
        .backend()
        .get(&keys.at(NODE_FACETS_FILE))
        .await?
        .unwrap_or_default();
    Ok(contents_digest(&graph, &facets) == *expected)
}

impl<B: LegacyTransactionBackend, G: SessionGraph> GraphSession<B, G> {
    pub async fn checkpoint_ahead(&mut self, rest: impl AsyncFn()) -> Result<bool, SessionError> {
        let cursor = self.saved;
        let behind = cursor.0.saturating_sub(self.checkpointed.0);
        if behind * 2 < self.checkpoint_interval
            || self.has_unstored()
            || self.ensure_writable().is_err()
        {
            return Ok(false);
        }
        let ops = checkpoint_ops(
            &self.keys,
            &self.graph,
            &self.digests,
            &self.journal,
            cursor,
            &rest,
        )
        .await?;
        let pending = Pending {
            ops,
            journal: self.saved,
            changes: self.changes_saved,
            checkpoint: None,
            updated_at: None,
            views: Vec::new(),
            pending_links: None,
            merge_marks: 0,
        };
        self.commit(pending, CommitExtra::default()).await?;
        self.checkpointed = cursor;
        self.checkpoint_v1 = false;
        self.hold_replay_point(cursor, &rest).await;
        Ok(true)
    }
}

#[cfg(test)]
#[path = "graph_session_checkpoint_steps_tests.rs"]
mod steps_tests;
