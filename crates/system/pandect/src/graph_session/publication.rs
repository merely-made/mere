use std::future::Future;
use std::pin::Pin;

use super::*;

#[cfg(not(target_arch = "wasm32"))]
pub struct SessionBackend<'a>(&'a (dyn Backend + Sync + 'a));
#[cfg(target_arch = "wasm32")]
pub struct SessionBackend<'a>(&'a (dyn Backend + 'a));

#[cfg(not(target_arch = "wasm32"))]
impl<'a> SessionBackend<'a> {
    pub(super) fn of<B: Backend + Sync>(backend: &'a B) -> Self {
        Self(backend)
    }
}

#[cfg(target_arch = "wasm32")]
impl<'a> SessionBackend<'a> {
    pub(super) fn of<B: Backend>(backend: &'a B) -> Self {
        Self(backend)
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Backend for SessionBackend<'_> {
    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.0.get(key).await
    }

    async fn put(&self, key: &str, bytes: &[u8]) -> Result<(), StoreError> {
        self.0.put(key, bytes).await
    }

    async fn delete(&self, key: &str) -> Result<(), StoreError> {
        self.0.delete(key).await
    }

    async fn list(&self, prefix: &str) -> Result<Vec<String>, StoreError> {
        self.0.list(prefix).await
    }

    async fn scan(&self, start: &str, end: &str) -> Result<Vec<String>, StoreError> {
        self.0.scan(start, end).await
    }

    async fn apply(&self, ops: &[WriteOp]) -> Result<(), StoreError> {
        self.0.apply(ops).await
    }

    async fn transact(&self, f: muniment::TransactFn) -> Result<(), StoreError> {
        self.0.transact(f).await
    }

    async fn get_many(&self, keys: &[String]) -> Result<Vec<Option<Vec<u8>>>, StoreError> {
        self.0.get_many(keys).await
    }

    async fn transact_reading(
        &self,
        reads: muniment::Reads,
        f: muniment::TransactFn,
    ) -> Result<(), StoreError> {
        self.0.transact_reading(reads, f).await
    }

    fn single_owner(&self) -> bool {
        self.0.single_owner()
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub type PublicationWrites =
    Box<dyn FnOnce(&dyn muniment::TransactionReader) -> Vec<WriteOp> + Send>;
#[cfg(target_arch = "wasm32")]
pub type PublicationWrites = Box<dyn FnOnce(&dyn muniment::TransactionReader) -> Vec<WriteOp>>;

#[cfg(not(target_arch = "wasm32"))]
pub type PublishedGeneration<'a> =
    Pin<Box<dyn Future<Output = Result<String, SessionError>> + Send + 'a>>;
#[cfg(target_arch = "wasm32")]
pub type PublishedGeneration<'a> = Pin<Box<dyn Future<Output = Result<String, SessionError>> + 'a>>;

pub struct Publication {
    pub generation: String,
    pub writes: PublicationWrites,
}

pub struct PublicationHook<G: SessionGraph> {
    pub check: fn(&G) -> Result<(), SessionError>,
    pub prepare: fn(&G, SessionBackend<'_>, Uuid) -> Result<Publication, SessionError>,
    pub revision: fn(&G, SessionBackend<'_>, Uuid) -> Result<String, SessionError>,
    pub published: for<'a> fn(SessionBackend<'a>, Uuid) -> PublishedGeneration<'a>,
}

impl<B: Backend, G: SessionGraph> GraphSession<B, G> {
    pub fn with_publication(mut self, hook: &'static PublicationHook<G>) -> Self {
        self.hooks.publication = Some(hook);
        self
    }

    fn publication_hook(&self) -> Result<&'static PublicationHook<G>, SessionError> {
        self.hooks.publication.ok_or_else(|| {
            SessionError::Validation("this session's graph has no publication hook".into())
        })
    }

    pub(crate) fn check_publishable(&self) -> Result<(), SessionError> {
        let hook = self.publication_hook()?;
        if self.placement.is_none() {
            return Err(SessionError::Validation(
                "addressable publication requires qualified recorded placement".into(),
            ));
        }
        (hook.check)(&self.graph)
    }
}

impl<B: LegacyTransactionBackend, G: SessionGraph> GraphSession<B, G> {
    pub(crate) fn prepare_publication(&self) -> Result<Publication, SessionError> {
        self.check_publishable()?;
        let hook = self.publication_hook()?;
        (hook.prepare)(
            &self.graph,
            SessionBackend::of(self.slots.backend()),
            *self.manifest.root_graph_id.as_uuid(),
        )
    }

    pub(crate) fn publication_revision(&self) -> Result<String, SessionError> {
        let hook = self.publication_hook()?;
        (hook.revision)(
            &self.graph,
            SessionBackend::of(self.slots.backend()),
            *self.manifest.root_graph_id.as_uuid(),
        )
    }

    pub(crate) async fn published_generation(&self) -> Result<String, SessionError> {
        let hook = self.publication_hook()?;
        (hook.published)(
            SessionBackend::of(self.slots.backend()),
            *self.manifest.root_graph_id.as_uuid(),
        )
        .await
    }
}
