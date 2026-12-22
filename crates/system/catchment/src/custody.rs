#[cfg(target_arch = "wasm32")]
use std::marker::Sized as BackendBound;
#[cfg(not(target_arch = "wasm32"))]
use std::marker::Sync as BackendBound;
use std::sync::Arc;

use async_trait::async_trait;
use muniment::{Backend, Reads, StoreError, TransactFn, WriteOp};

pub trait StoreCustody: Send + Sync {
    fn writable(&self) -> Result<(), String>;
}

#[derive(Clone)]
pub struct Custodied<B> {
    backend: B,
    custody: Arc<dyn StoreCustody>,
}

impl<B> Custodied<B> {
    pub fn new(backend: B, custody: Arc<dyn StoreCustody>) -> Self {
        Self { backend, custody }
    }

    pub(crate) fn check_access(&self) -> Result<(), String> {
        self.custody.writable()
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
impl<B: Backend + BackendBound> Backend for Custodied<B> {
    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.check_access().map_err(StoreError::Backend)?;
        self.backend.get(key).await
    }

    async fn put(&self, key: &str, bytes: &[u8]) -> Result<(), StoreError> {
        self.check_access().map_err(StoreError::Backend)?;
        self.backend.put(key, bytes).await
    }

    async fn delete(&self, key: &str) -> Result<(), StoreError> {
        self.check_access().map_err(StoreError::Backend)?;
        self.backend.delete(key).await
    }

    async fn list(&self, prefix: &str) -> Result<Vec<String>, StoreError> {
        self.check_access().map_err(StoreError::Backend)?;
        self.backend.list(prefix).await
    }

    async fn scan(&self, start: &str, end: &str) -> Result<Vec<String>, StoreError> {
        self.check_access().map_err(StoreError::Backend)?;
        self.backend.scan(start, end).await
    }

    async fn apply(&self, ops: &[WriteOp]) -> Result<(), StoreError> {
        self.check_access().map_err(StoreError::Backend)?;
        self.backend.apply(ops).await
    }

    async fn transact(&self, f: TransactFn) -> Result<(), StoreError> {
        self.check_access().map_err(StoreError::Backend)?;
        self.backend.transact(f).await
    }

    async fn get_many(&self, keys: &[String]) -> Result<Vec<Option<Vec<u8>>>, StoreError> {
        self.check_access().map_err(StoreError::Backend)?;
        self.backend.get_many(keys).await
    }

    async fn transact_reading(&self, reads: Reads, f: TransactFn) -> Result<(), StoreError> {
        self.check_access().map_err(StoreError::Backend)?;
        self.backend.transact_reading(reads, f).await
    }

    fn single_owner(&self) -> bool {
        self.backend.single_owner()
    }
}
