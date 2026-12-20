use super::*;
#[cfg(feature = "rule-replay")]
#[path = "graph_session/rule_replay.rs"]
mod rule_replay;
use mere::dataset::IndexedDataset;
use mere::formats::canon::{SortedNQuadsError, sorted_nquads};
use mere::projection::RdfSource;
use std::sync::OnceLock;

pub const RESOURCE_DIGEST_ALGORITHM: &str = "mere-resource-sorted-nquads-blake3";
pub const RESOURCE_DIGEST_VERSION: u32 = 1;
const RESOURCE_DIGEST_DOMAIN: &str = "mere resource digest v1";

pub(super) struct Pinned<G> {
    graph: G,
    dataset: OnceLock<IndexedDataset>,
    resource_digest: OnceLock<Result<ResourceDigest, SortedNQuadsError>>,
    #[cfg(test)]
    resource_digests_computed: std::sync::atomic::AtomicUsize,
}

impl<G> Pinned<G> {
    fn new(graph: G) -> Self {
        Self {
            graph,
            dataset: OnceLock::new(),
            resource_digest: OnceLock::new(),
            #[cfg(test)]
            resource_digests_computed: Default::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceDigest {
    pub algorithm: &'static str,
    pub version: u32,
    pub digest: String,
}

fn resource_quads<G: RdfSource>(graph: &G) -> impl Iterator<Item = oxrdf::Quad> + '_ {
    let resources = graph.resource_graph();
    resources
        .held_quads()
        .chain(resources.withdrawn_reifier_quads())
}

fn digest_nquads(domain: &str, nquads: &str) -> String {
    let mut hasher = blake3::Hasher::new_derive_key(domain);
    hasher.update(nquads.as_bytes());
    hasher.finalize().to_hex().to_string()
}

fn resource_digest_of<G: RdfSource>(graph: &G) -> Result<ResourceDigest, SortedNQuadsError> {
    let nquads = sorted_nquads(resource_quads(graph))?;
    Ok(ResourceDigest {
        algorithm: RESOURCE_DIGEST_ALGORITHM,
        version: RESOURCE_DIGEST_VERSION,
        digest: digest_nquads(RESOURCE_DIGEST_DOMAIN, &nquads),
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphRevision {
    pub session: SessionId,
    pub cursor: Seq,
    pub digest: String,
}

pub struct PinnedView<G: SessionGraph> {
    session: SessionId,
    cursor: Seq,
    digest: String,
    pinned: Arc<Pinned<G>>,
}

impl<G: SessionGraph> PinnedView<G> {
    pub fn session(&self) -> SessionId {
        self.session
    }

    pub fn cursor(&self) -> Seq {
        self.cursor
    }

    pub fn digest(&self) -> &str {
        &self.digest
    }

    pub fn revision_identity(&self) -> GraphRevision {
        GraphRevision {
            session: self.session,
            cursor: self.cursor,
            digest: self.digest.clone(),
        }
    }

    pub fn graph(&self) -> &G {
        &self.pinned.graph
    }

    pub fn dataset(&self) -> &IndexedDataset {
        self.pinned
            .dataset
            .get_or_init(|| IndexedDataset::for_graph_at(&self.pinned.graph, self.cursor))
    }

    pub fn resource_digest(&self) -> Result<&ResourceDigest, SortedNQuadsError> {
        self.pinned
            .resource_digest
            .get_or_init(|| {
                #[cfg(test)]
                self.pinned
                    .resource_digests_computed
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                resource_digest_of(&self.pinned.graph)
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    #[cfg(test)]
    pub(super) fn downgrade(&self) -> std::sync::Weak<Pinned<G>> {
        Arc::downgrade(&self.pinned)
    }

    #[cfg(test)]
    pub(super) fn is_indexed(&self) -> bool {
        self.pinned.dataset.get().is_some()
    }

    #[cfg(test)]
    pub(super) fn resource_digests_computed(&self) -> usize {
        self.pinned
            .resource_digests_computed
            .load(std::sync::atomic::Ordering::Relaxed)
    }
}

impl<G: SessionGraph> std::fmt::Debug for PinnedView<G> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PinnedView")
            .field("session", &self.session.as_uuid())
            .field("cursor", &self.cursor.0)
            .field("digest", &self.digest)
            .field("rows", &self.pinned.dataset.get().map(IndexedDataset::len))
            .field("resource_digest", &self.pinned.resource_digest.get())
            .finish()
    }
}

impl<B: Backend, G: SessionGraph> GraphSession<B, G> {
    pub fn live_revision(&self) -> Result<GraphRevision, SessionError> {
        self.revision_at(self.journal.live_cursor())
    }

    pub fn pin(&self, cursor: Seq) -> Result<PinnedView<G>, SessionError> {
        let revision = self.revision_at(cursor)?;
        let graph = self
            .graph_at(cursor)
            .ok_or_else(|| SessionError::CursorOutOfRange {
                cursor,
                live: self.journal.live_cursor(),
            })?;
        Ok(PinnedView {
            session: revision.session,
            cursor: revision.cursor,
            digest: revision.digest,
            pinned: Arc::new(Pinned::new(graph)),
        })
    }

    fn revision_at(&self, cursor: Seq) -> Result<GraphRevision, SessionError> {
        let out_of_range = || SessionError::CursorOutOfRange {
            cursor,
            live: self.journal.live_cursor(),
        };
        if cursor > self.journal.live_cursor() {
            return Err(out_of_range());
        }
        let digest =
            journal_digest(&self.digests, &self.journal, cursor)?.ok_or_else(out_of_range)?;
        Ok(GraphRevision {
            session: self.id(),
            cursor,
            digest,
        })
    }
}

#[cfg(test)]
#[path = "graph_session_pin_tests.rs"]
mod tests;
