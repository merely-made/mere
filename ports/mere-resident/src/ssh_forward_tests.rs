// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! SSH by key on one machine (device pairing plan D3): three residents, an
//! echo server standing in for sshd. A paired device reaches it, through the
//! door's channel route as `djinn-ssh` does; an unpaired one is refused by
//! the target; unpairing closes an open forward and refuses the next dial.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use graphshell::personal_sync::{SyncRoster, SyncSelection};
use personae::IdentityProvider;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use transport::{Alpn, PeerID, Transport};

use crate::settings::{OwnerSettings, SyncSettings};
use crate::ssh_forward::{SSH_FORWARD_ALPN, SshForward};
use crate::sync::personal_sync_host::{PersonalSyncHost, PersonalSyncHostConfig};

const GRAPH: [u8; 32] = [0x5d; 32];
const PATIENCE: Duration = Duration::from_secs(20);

struct Device {
    _dir: tempfile::TempDir,
    host: Arc<PersonalSyncHost>,
    settings: PathBuf,
    ssh: Arc<SshForward>,
}

async fn device(seed: u8, tickets: Vec<String>) -> Device {
    let dir = tempfile::tempdir().unwrap();
    let identity = personae::InMemoryProvider::from_seed([seed; 32]);
    let host = Arc::new(
        PersonalSyncHost::open(
            &identity,
            PersonalSyncHostConfig {
                graph: GRAPH,
                store_path: dir.path().join("personal.redb"),
                roster: SyncRoster::new([identity.master_public_key().to_bytes()]),
                selection: SyncSelection::default(),
                peer_tickets: tickets,
                peer_hints: Vec::new(),
                paired_nodes: Vec::new(),
                relay_urls: Vec::new(),
            },
        )
        .await
        .unwrap(),
    );
    let settings = dir.path().join("settings.json");
    write_paired(&settings, &[]);
    let ssh = SshForward::new(Arc::clone(&host), settings.clone());
    Device {
        _dir: dir,
        host,
        settings,
        ssh,
    }
}

fn write_paired(path: &Path, nodes: &[[u8; 32]]) {
    let mut sync = SyncSettings {
        graph: "ssh-forward-test".into(),
        ..SyncSettings::default()
    };
    for node in nodes {
        sync.pair(*node, None, "device", 1);
    }
    OwnerSettings {
        sync: Some(sync),
        ..OwnerSettings::default()
    }
    .save(path)
    .unwrap();
}

/// What a pairing pass hands the forward: the paired list as it reads now.
fn pairing_pass(device: &Device) {
    let paired = OwnerSettings::load(&device.settings)
        .unwrap()
        .sync
        .unwrap()
        .paired_node_keys()
        .unwrap();
    device
        .ssh
        .retain(&paired.into_iter().collect::<BTreeSet<_>>());
}

/// sshd's stand-in: echoes whatever arrives.
async fn echo_server() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap().to_string();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            tokio::spawn(async move {
                let (mut read, mut write) = socket.split();
                let _ = tokio::io::copy(&mut read, &mut write).await;
            });
        }
    });
    address
}

async fn echoes<S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin>(
    stream: &mut S,
    bytes: &[u8],
) -> bool {
    if stream.write_all(bytes).await.is_err() {
        return false;
    }
    let mut got = vec![0u8; bytes.len()];
    matches!(
        tokio::time::timeout(PATIENCE, stream.read_exact(&mut got)).await,
        Ok(Ok(_))
    ) && got == bytes
}

/// Reads to the end: true when the stream closed or failed without echoing.
async fn closed<S: tokio::io::AsyncRead + Unpin>(stream: &mut S) -> bool {
    let mut buffer = [0u8; 64];
    loop {
        match tokio::time::timeout(PATIENCE, stream.read(&mut buffer)).await {
            Ok(Ok(0)) | Ok(Err(_)) => return true,
            Ok(Ok(_)) => return false,
            Err(_) => return false,
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_paired_device_reaches_sshd_and_an_unpaired_one_is_refused() {
    let target = device(0x11, Vec::new()).await;
    let ticket = target.host.ticket().await.unwrap();
    let paired = device(0x22, vec![ticket.clone()]).await;
    let stranger = device(0x33, vec![ticket]).await;
    let (b, a, c) = (
        target.host.node_id(),
        paired.host.node_id(),
        stranger.host.node_id(),
    );
    write_paired(&target.settings, &[a]);
    write_paired(&paired.settings, &[b]);
    write_paired(&stranger.settings, &[b]);
    target.ssh.serve(echo_server().await).await.unwrap();

    // The positive control: the paired device's bytes reach sshd and back.
    let (mut stream, _revoked) = paired.ssh.dial(b).await.unwrap();
    assert!(echoes(&mut stream, b"SSH-2.0-paired\r\n").await);
    assert_eq!(target.ssh.open_to(&a), 1);

    // The stranger holds the target's address and dials the same ALPN; the
    // target finds it unpaired and closes.
    let (mut refused, _revoked) = stranger.ssh.dial(b).await.unwrap();
    let _ = refused.write_all(b"SSH-2.0-stranger\r\n").await;
    assert!(
        closed(&mut refused).await,
        "an unpaired device must be refused"
    );
    assert_eq!(target.ssh.open_to(&c), 0);

    // A device not paired here is never dialled.
    assert!(target.ssh.dial(c).await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn unpairing_closes_the_open_forward_and_refuses_the_next() {
    let target = device(0x44, Vec::new()).await;
    let paired = device(0x55, vec![target.host.ticket().await.unwrap()]).await;
    let (b, a) = (target.host.node_id(), paired.host.node_id());
    write_paired(&target.settings, &[a]);
    write_paired(&paired.settings, &[b]);
    target.ssh.serve(echo_server().await).await.unwrap();

    let (mut open, _revoked) = paired.ssh.dial(b).await.unwrap();
    assert!(echoes(&mut open, b"before").await);

    // The target's owner unpairs the device; the next pass closes its forward.
    write_paired(&target.settings, &[]);
    pairing_pass(&target);
    assert!(closed(&mut open).await, "the open forward must close");
    assert_eq!(target.ssh.open_to(&a), 0);

    // And the next dial is refused at the target.
    let (mut next, _revoked) = paired.ssh.dial(b).await.unwrap();
    let _ = next.write_all(b"after").await;
    assert!(closed(&mut next).await, "the next dial must be refused");
}

#[tokio::test(flavor = "multi_thread")]
async fn unpairing_on_the_dialling_side_ends_its_session_too() {
    let target = device(0x66, Vec::new()).await;
    let paired = device(0x77, vec![target.host.ticket().await.unwrap()]).await;
    let (b, a) = (target.host.node_id(), paired.host.node_id());
    write_paired(&target.settings, &[a]);
    write_paired(&paired.settings, &[b]);
    target.ssh.serve(echo_server().await).await.unwrap();

    let (mut remote, revoked) = paired.ssh.dial(b).await.unwrap();
    let (mut local, mut far) = tokio::io::duplex(1024);
    let carrying = tokio::spawn(async move {
        crate::ssh_forward::carry(&mut far, &mut remote, revoked).await;
    });
    assert!(echoes(&mut local, b"through").await);
    assert_eq!(paired.ssh.open_to(&b), 1);

    write_paired(&paired.settings, &[]);
    pairing_pass(&paired);
    tokio::time::timeout(PATIENCE, carrying)
        .await
        .expect("the session ends within one pass")
        .unwrap();
    assert!(closed(&mut local).await);
    assert_eq!(paired.ssh.open_to(&b), 0);
}

/// The target refuses at the transport too: a connection on another ALPN
/// from the paired device is not the forward.
#[tokio::test(flavor = "multi_thread")]
async fn the_forward_is_its_own_alpn_and_off_unless_served() {
    let target = device(0x88, Vec::new()).await;
    let paired = device(0x99, vec![target.host.ticket().await.unwrap()]).await;
    let (b, a) = (target.host.node_id(), paired.host.node_id());
    write_paired(&target.settings, &[a]);
    write_paired(&paired.settings, &[b]);
    // Not served (D6): the dial cannot open the ALPN.
    let dialled = tokio::time::timeout(
        PATIENCE,
        paired
            .host
            .stage_transport()
            .connect(PeerID::from_bytes(&b).unwrap(), Alpn::new(SSH_FORWARD_ALPN)),
    )
    .await
    .expect("the dial settles");
    match dialled {
        Err(_) => {},
        Ok(mut stream) => {
            let _ = stream.write_all(b"x").await;
            assert!(
                closed(&mut stream).await,
                "an unserved forward must not answer"
            );
        },
    }
}
