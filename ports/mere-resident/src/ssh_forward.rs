// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! SSH by key (pairing plan D3): `ssh <device>-key` runs `djinn-ssh`, which
//! asks this resident over the door's channel route to dial the device's
//! personal-graph node id on its own ALPN; the device's resident admits
//! paired devices only and forwards to its local `sshd`.
//!
//! Admission reads the paired list when each connection arrives (decision
//! D4); every pairing pass closes forwards to devices no longer paired, in
//! either direction (D5). Serving is off unless the owner turns it on (D6).
//! sshd's own host-key and user checks are untouched: this moves bytes.

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use djinn::door::app_admission::AppId;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncWrite};
use transport::{Alpn, PeerID, Transport};

use crate::door::channel_routes::{ChannelProvider, OpenFuture, OpenedChannel};
use crate::settings::{self as owner_settings, OwnerSettings};
use crate::sync::personal_sync_host::PersonalSyncHost;

/// The ALPN a resident serves its SSH forward on.
pub const SSH_FORWARD_ALPN: &str = "mere/ssh-forward/v1";
/// The door's channel route `djinn-ssh` opens.
pub const SSH_FORWARD_ROUTE: &str = "ssh-forward-v1";
/// The label `djinn-ssh` connects as. A label, not a credential: the door's
/// owner-only endpoint is the boundary.
pub const SSH_FORWARD_APP: &str = "djinn-ssh";
/// Where the forward goes when the owner names no target.
pub const DEFAULT_SSH_TARGET: &str = "127.0.0.1:22";

/// Forwards waiting for their first stream, beyond which new ones are refused.
const PENDING: usize = 16;
const FIRST_STREAM: Duration = Duration::from_secs(10);

/// What `djinn-ssh` asks for: the device, by personal-graph node id (D8).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SshOpenV1 {
    pub node: String,
}

/// Open forwards by device, so a pairing pass can close those it unpaired.
/// Dropping a forward's sender ends it.
#[derive(Default)]
struct OpenForwards {
    next: u64,
    by_node: HashMap<[u8; 32], HashMap<u64, tokio::sync::oneshot::Sender<()>>>,
}

/// This resident's SSH forward: the dialling half always, the serving half
/// when the owner set `ssh_forward`.
pub struct SshForward {
    host: Arc<PersonalSyncHost>,
    settings_file: PathBuf,
    open: Arc<Mutex<OpenForwards>>,
}

impl SshForward {
    pub fn new(host: Arc<PersonalSyncHost>, settings_file: PathBuf) -> Arc<Self> {
        Arc::new(Self {
            host,
            settings_file,
            open: Arc::default(),
        })
    }

    /// Serve the ALPN, forwarding each admitted connection to `target`.
    pub async fn serve(self: &Arc<Self>, target: String) -> Result<(), String> {
        let alpn = Alpn::new(SSH_FORWARD_ALPN);
        self.host
            .stage_transport()
            .register_bounded_alpn(alpn.clone(), PENDING, FIRST_STREAM)
            .await
            .map_err(|error| error.to_string())?;
        tracing::info!(%target, "serving SSH by key to paired devices");
        let forward = Arc::clone(self);
        armillary::tasks::spawn_tracked(async move {
            while let Ok((accepted, _)) = forward
                .host
                .stage_transport()
                .accept_observed(alpn.clone())
                .await
            {
                let peer = match accepted.peer {
                    Some(peer) if accepted.is_transport_authenticated() => peer.to_bytes(),
                    _ => continue,
                };
                if !forward.paired(&peer) {
                    tracing::warn!(
                        node = %owner_settings::hex32(&peer),
                        "refused SSH from an unpaired device"
                    );
                    continue;
                }
                let target = target.clone();
                let revoked = forward.watch(peer);
                armillary::tasks::spawn_tracked(async move {
                    let mut stream = accepted.stream;
                    match tokio::net::TcpStream::connect(&target).await {
                        Ok(mut sshd) => carry(&mut stream, &mut sshd, revoked).await,
                        Err(error) => tracing::warn!(%error, %target, "SSH forward target refused"),
                    }
                });
            }
        });
        Ok(())
    }

    /// Dial `node`'s forward. The stream comes with what ends it: `node`
    /// being unpaired here. Only paired devices are dialled, so this device's
    /// node id goes to no one else.
    pub async fn dial(
        &self,
        node: [u8; 32],
    ) -> Result<(transport::P2pandaStream, Revoked), String> {
        if !self.paired(&node) {
            return Err(format!(
                "{} is not a paired device",
                owner_settings::hex32(&node)
            ));
        }
        let peer = PeerID::from_bytes(&node).map_err(|error| error.to_string())?;
        let stream = self
            .host
            .stage_transport()
            .connect(peer, Alpn::new(SSH_FORWARD_ALPN))
            .await
            .map_err(|error| error.to_string())?;
        Ok((stream, self.watch(node)))
    }

    /// Close every forward to a device not in `paired` (D5).
    pub fn retain(&self, paired: &BTreeSet<[u8; 32]>) {
        let mut open = self.open.lock().unwrap();
        open.by_node.retain(|node, forwards| {
            if paired.contains(node) {
                return true;
            }
            tracing::info!(
                node = %owner_settings::hex32(node),
                closed = forwards.len(),
                "closed SSH forwards to an unpaired device"
            );
            false
        });
    }

    /// Open forwards to `node`, for tests and status.
    pub fn open_to(&self, node: &[u8; 32]) -> usize {
        self.open
            .lock()
            .unwrap()
            .by_node
            .get(node)
            .map_or(0, HashMap::len)
    }

    /// The paired list as the settings file says now (D4). An unreadable
    /// file admits no one.
    fn paired(&self, node: &[u8; 32]) -> bool {
        let Ok(OwnerSettings {
            sync: Some(sync), ..
        }) = OwnerSettings::load(&self.settings_file)
        else {
            return false;
        };
        sync.paired_node_keys()
            .is_ok_and(|paired| paired.contains(node))
    }

    fn watch(&self, node: [u8; 32]) -> Revoked {
        let mut open = self.open.lock().unwrap();
        let id = open.next;
        open.next += 1;
        let (cut, revoked) = tokio::sync::oneshot::channel();
        open.by_node.entry(node).or_default().insert(id, cut);
        Revoked {
            revoked,
            registry: Arc::clone(&self.open),
            node,
            id,
        }
    }
}

/// Resolves when the forward's device is unpaired; dropping it forgets the
/// forward.
pub struct Revoked {
    revoked: tokio::sync::oneshot::Receiver<()>,
    registry: Arc<Mutex<OpenForwards>>,
    node: [u8; 32],
    id: u64,
}

impl std::future::Future for Revoked {
    type Output = ();
    fn poll(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<()> {
        std::pin::Pin::new(&mut self.revoked).poll(cx).map(|_| ())
    }
}

impl Drop for Revoked {
    fn drop(&mut self) {
        let mut open = self.registry.lock().unwrap();
        if let Some(forwards) = open.by_node.get_mut(&self.node) {
            forwards.remove(&self.id);
            if forwards.is_empty() {
                open.by_node.remove(&self.node);
            }
        }
    }
}

/// Carry bytes both ways until either side closes or the device is unpaired.
pub async fn carry<A, B>(a: &mut A, b: &mut B, revoked: Revoked)
where
    A: AsyncRead + AsyncWrite + Unpin,
    B: AsyncRead + AsyncWrite + Unpin,
{
    tokio::select! {
        result = tokio::io::copy_bidirectional(a, b) => {
            if let Err(error) = result {
                tracing::debug!(%error, "SSH forward ended");
            }
        },
        () = revoked => tracing::info!("SSH forward closed: its device was unpaired"),
    }
}

/// The door's channel route: `djinn-ssh` names a device, this resident
/// dials it.
impl ChannelProvider for SshForward {
    fn open<'a>(&'a self, _app: &'a AppId, call: serde_json::Value) -> OpenFuture<'a> {
        Box::pin(async move {
            let open: SshOpenV1 =
                serde_json::from_value(call).map_err(|error| error.to_string())?;
            let node =
                owner_settings::parse_hex32(&open.node).map_err(|error| error.to_string())?;
            let (stream, revoked) = self.dial(node).await?;
            Ok(OpenedChannel {
                stream: Box::new(stream),
                revoked: Box::pin(revoked),
            })
        })
    }
}

/// Grant the channel route to `djinn-ssh` alone.
pub fn grant(grants: &djinn::door::app_admission::AppRouteGrants) {
    grants.grant(
        AppId::new(SSH_FORWARD_APP),
        djinn::door::route::ResidentEndpointRoute::new(
            SSH_FORWARD_ROUTE,
            Duration::from_millis(50),
        )
        .expect("valid channel route"),
    );
}
