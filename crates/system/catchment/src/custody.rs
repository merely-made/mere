// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Live custody checks on a backend handle, including metadata reads and deletes.

// Native backend futures are Send. Browser stores may own thread-local JS handles.
#[cfg(target_arch = "wasm32")]
use std::marker::Sized as BackendBound;
#[cfg(not(target_arch = "wasm32"))]
use std::marker::Sync as BackendBound;
use std::sync::Arc;

use async_trait::async_trait;
use muniment::{Backend, StoreError, TransactFn, WriteOp};

/// Whether custody currently allows access to the store.
pub trait StoreCustody: Send + Sync {
    /// Return the reason to display when custody is locked or unavailable.
    fn writable(&self) -> Result<(), String>;
}

/// Consult live custody at the start of each operation. Clones share the gate.
/// Compose this over a sealed backend when the values must be encrypted at rest.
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

    fn single_owner(&self) -> bool {
        self.backend.single_owner()
    }
}
