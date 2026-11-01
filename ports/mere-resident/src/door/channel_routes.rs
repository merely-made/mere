// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Channel routes this resident serves through Djinn's door
//! (`djinn::door::channel`): after one opening call, the session carries a
//! provider's raw bytes with the resident in the middle, so revoking closes
//! it (capability door N1's proxied channel; pairing plan decision D11).

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, RwLock};

use djinn::door::app_admission::AppId;
use tokio::io::{AsyncRead, AsyncWrite};

/// A provider's side of an opened channel.
pub trait ChannelIo: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> ChannelIo for T {}

/// The provider's stream, and what ends it from the provider's side.
pub struct OpenedChannel {
    pub stream: Box<dyn ChannelIo>,
    pub revoked: Pin<Box<dyn Future<Output = ()> + Send>>,
}

pub type OpenFuture<'a> = Pin<Box<dyn Future<Output = Result<OpenedChannel, String>> + Send + 'a>>;

/// Answers a channel route's opening call, in the route's own JSON.
pub trait ChannelProvider: Send + Sync {
    fn open<'a>(&'a self, app: &'a AppId, call: serde_json::Value) -> OpenFuture<'a>;
}

/// Channel routes by route id.
#[derive(Default)]
pub struct ChannelRoutes {
    routes: RwLock<HashMap<String, Arc<dyn ChannelProvider>>>,
}

impl ChannelRoutes {
    pub fn serve(&self, route: &str, provider: Arc<dyn ChannelProvider>) {
        self.routes
            .write()
            .unwrap()
            .insert(route.to_string(), provider);
    }

    pub fn get(&self, route: &str) -> Option<Arc<dyn ChannelProvider>> {
        self.routes.read().unwrap().get(route).cloned()
    }
}
