// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Device pairing plan D3 through the door: what `djinn-ssh` does, end to
//! end on one machine. The dialling resident serves the channel route as
//! djinn does, granted through the same function; the helper's label opens
//! it and reaches the paired device's sshd stand-in. Other labels are
//! refused before a session opens, and an unpaired node is refused by name.

use std::sync::Arc;
use std::time::Duration;

use castellan::authority::PersonaeHost;
use castellan::custody::{IdentityVault, InMemoryStorage, Profile};
use djinn::door::app_admission::{AllowedAppRoutes, AppId, AppRouteGrants, AppRouteId};
use djinn::door::app_client::{AppClientError, AppConnection};
use djinn::door::route::ResidentEndpointRoute;
use dramatis::view::VaultProtectionView;
use graphshell::personal_sync::{SyncRoster, SyncSelection};
use graphshell_host::endpoint_catalog::ResidentEndpointCatalog;
use mere_resident::door::app_broker::{AppEndpointCatalog, serve_app_broker};
use mere_resident::settings::{OwnerSettings, SyncSettings, hex32};
use mere_resident::ssh_forward::{self, SSH_FORWARD_APP, SSH_FORWARD_ROUTE, SshForward, SshOpenV1};
use mere_resident::sync::personal_sync_host::{PersonalSyncHost, PersonalSyncHostConfig};
use personae::{Ed25519Keypair, IdentityProvider, ProfileId};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use uuid::Uuid;

fn endpoint_name() -> String {
    #[cfg(windows)]
    return format!(r"\\.\pipe\djinn-ssh-by-key-receipt-{}", Uuid::new_v4());
    #[cfg(not(windows))]
    return std::env::temp_dir()
        .join(format!("djinn-ssh-by-key-receipt-{}.sock", Uuid::new_v4()))
        .display()
        .to_string();
}

fn resident_host() -> Arc<PersonaeHost<InMemoryStorage>> {
    let profile = Profile::new(
        ProfileId("default".into()),
        "Default",
        Ed25519Keypair::from_seed([0x4e; 32]),
    );
    Arc::new(PersonaeHost::new(
        IdentityVault::with_profile(InMemoryStorage::new(), profile),
        None,
        VaultProtectionView::Ephemeral,
    ))
}

async fn host(dir: &std::path::Path, seed: u8, tickets: Vec<String>) -> Arc<PersonalSyncHost> {
    let identity = personae::InMemoryProvider::from_seed([seed; 32]);
    Arc::new(
        PersonalSyncHost::open(
            &identity,
            PersonalSyncHostConfig {
                graph: [0x3d; 32],
                store_path: dir.join(format!("personal-{seed}.redb")),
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
    )
}

fn settings_pairing(path: &std::path::Path, node: [u8; 32]) {
    let mut sync = SyncSettings {
        graph: "ssh-by-key".into(),
        ..SyncSettings::default()
    };
    sync.pair(node, None, "device", 1);
    OwnerSettings {
        sync: Some(sync),
        ..OwnerSettings::default()
    }
    .save(path)
    .unwrap();
}

async fn open(
    endpoint: &str,
    app: &str,
    node: [u8; 32],
) -> Result<Box<dyn djinn::door::local_endpoint::LocalStream>, AppClientError> {
    AppConnection::open_route_at(
        endpoint,
        AppId::new(app),
        AppRouteId::new(SSH_FORWARD_ROUTE).unwrap(),
    )
    .await?
    .open_channel(SshOpenV1 { node: hex32(&node) })
    .await
}

/// Two paired residents on this machine: the target forwarding to `sshd`,
/// the dialler serving its door's channel route. Returns the door endpoint
/// and the target's node id.
struct Composed {
    _dir: tempfile::TempDir,
    _hosts: (Arc<PersonalSyncHost>, Arc<PersonalSyncHost>),
    endpoint: String,
    target: [u8; 32],
}

async fn compose(sshd: String) -> Composed {
    let dir = tempfile::tempdir().unwrap();
    let target = host(dir.path(), 0x61, Vec::new()).await;
    let dialler = host(dir.path(), 0x62, vec![target.ticket().await.unwrap()]).await;
    let (target_settings, dialler_settings) =
        (dir.path().join("t.json"), dir.path().join("d.json"));
    settings_pairing(&target_settings, dialler.node_id());
    settings_pairing(&dialler_settings, target.node_id());
    SshForward::new(Arc::clone(&target), target_settings)
        .serve(sshd)
        .await
        .unwrap();

    // The dialling resident's door, composed as djinn composes it.
    let catalog = AppEndpointCatalog::new(ResidentEndpointCatalog::new());
    let grants = AppRouteGrants::new(AllowedAppRoutes::new([(
        AppId::new("turnstone"),
        ResidentEndpointRoute::new("identity", Duration::from_millis(50)).unwrap(),
    )]));
    catalog.serve_channel(
        SSH_FORWARD_ROUTE,
        SshForward::new(Arc::clone(&dialler), dialler_settings),
    );
    ssh_forward::grant(&grants);
    let endpoint = endpoint_name();
    {
        let (endpoint, grants, catalog) = (endpoint.clone(), grants.clone(), catalog.clone());
        tokio::spawn(async move {
            let _ = serve_app_broker(
                &endpoint,
                Arc::new(mere_resident::keeper::Keeper::new(resident_host())),
                grants,
                60_000,
                None,
                catalog,
            )
            .await;
        });
    }
    Composed {
        target: target.node_id(),
        _dir: dir,
        _hosts: (target, dialler),
        endpoint,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn djinn_ssh_reaches_a_paired_devices_sshd_through_the_door() {
    let sshd = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let sshd_address = sshd.local_addr().unwrap().to_string();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = sshd.accept().await {
            tokio::spawn(async move {
                let (mut read, mut write) = socket.split();
                let _ = tokio::io::copy(&mut read, &mut write).await;
            });
        }
    });
    let Composed {
        endpoint, target, ..
    } = &compose(sshd_address).await;
    let (endpoint, target) = (endpoint.as_str(), *target);

    // The positive control: the helper's label reaches the paired device.
    let mut stream = None;
    for _ in 0..100 {
        match open(endpoint, SSH_FORWARD_APP, target).await {
            Ok(opened) => {
                stream = Some(opened);
                break;
            },
            Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
        }
    }
    let mut stream = stream.expect("djinn-ssh's label opens the channel");
    stream.write_all(b"SSH-2.0-OpenSSH_9.9\r\n").await.unwrap();
    let mut echoed = [0u8; 21];
    tokio::time::timeout(Duration::from_secs(20), stream.read_exact(&mut echoed))
        .await
        .expect("sshd answers through the forward")
        .unwrap();
    assert_eq!(&echoed, b"SSH-2.0-OpenSSH_9.9\r\n");

    // Another first-party label is refused the route before any session.
    assert!(matches!(
        open(endpoint, "turnstone", target).await,
        Err(AppClientError::Closed)
    ));
    // A node this resident has not paired is refused by name.
    let refused = open(endpoint, SSH_FORWARD_APP, [0x7a; 32]).await;
    assert!(
        matches!(&refused, Err(AppClientError::Refused(reason)) if reason.contains("not a paired device")),
        "got {:?}",
        refused.map(|_| "a channel")
    );
}

/// The receipt against this machine's own sshd (pairing plan D3, the Windows
/// laptop as target): real ssh through `djinn-ssh` and the forward, with an
/// empty config and a throwaway known_hosts. With sshd's true host key
/// pinned, ssh reaches user authentication with no prompt (the positive
/// control); with a forged key it stops at host-key verification.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs sshd on 127.0.0.1:22 and OpenSSH's ssh, ssh-keyscan and ssh-keygen"]
async fn real_ssh_through_the_forward_checks_the_host_key() {
    let composed = compose("127.0.0.1:22".into()).await;
    let scratch = tempfile::tempdir().unwrap();
    let path = |name: &str| {
        scratch
            .path()
            .join(name)
            .display()
            .to_string()
            .replace('\\', "/")
    };
    let scan = std::process::Command::new("ssh-keyscan")
        .args(["-t", "ed25519", "127.0.0.1"])
        .output()
        .unwrap();
    let key_of = |line: &str| {
        line.split_whitespace()
            .skip(1)
            .take(2)
            .collect::<Vec<_>>()
            .join(" ")
    };
    let true_key = key_of(
        String::from_utf8_lossy(&scan.stdout)
            .lines()
            .find(|line| !line.starts_with('#'))
            .expect("sshd offers an ed25519 host key"),
    );
    let made = std::process::Command::new("ssh-keygen")
        .args(["-q", "-t", "ed25519", "-N", "", "-f", &path("forged")])
        .status()
        .unwrap();
    assert!(made.success());
    let forged_key = format!("x {}", std::fs::read_to_string(path("forged.pub")).unwrap());
    let forged_key = key_of(&forged_key);
    assert_ne!(true_key, forged_key);
    std::fs::write(path("config"), "").unwrap();
    std::fs::write(path("global_known_hosts"), "").unwrap();
    let helper = env!("CARGO_BIN_EXE_djinn-ssh").replace('\\', "/");
    let target = mere_resident::settings::hex32(&composed.target);

    let endpoint = composed.endpoint.clone();
    let ssh = |pinned: String| {
        std::fs::write(path("known_hosts"), format!("d3-receipt {pinned}\n")).unwrap();
        let mut command = std::process::Command::new("ssh");
        command
            .args(["-F", &path("config")])
            .args(["-o", "BatchMode=yes", "-o", "StrictHostKeyChecking=yes"])
            .args(["-o", &format!("UserKnownHostsFile={}", path("known_hosts"))])
            .args([
                "-o",
                &format!("GlobalKnownHostsFile={}", path("global_known_hosts")),
            ])
            .args(["-o", "HostKeyAlias=d3-receipt", "-o", "IdentityAgent=none"])
            .args([
                "-o",
                "IdentitiesOnly=yes",
                "-o",
                "PasswordAuthentication=no",
            ])
            .args(["-o", "KbdInteractiveAuthentication=no"])
            .args(["-o", &format!("ProxyCommand={helper} {target}")])
            .args(["d3-receipt@d3-receipt", "exit"])
            .env("GRAPHSHELL_APP_ENDPOINT", &endpoint);
        // Blocking, off the runtime that serves the door it dials through.
        tokio::task::spawn_blocking(move || command.output())
    };

    let pinned = ssh(true_key).await.unwrap().unwrap();
    let pinned = String::from_utf8_lossy(&pinned.stderr).to_string();
    assert!(
        pinned.contains("Permission denied") && !pinned.contains("verification failed"),
        "with the true key ssh must reach user authentication: {pinned}"
    );
    let forged = ssh(forged_key).await.unwrap().unwrap();
    let forged = String::from_utf8_lossy(&forged.stderr).to_string();
    assert!(
        forged.contains("Host key verification failed") && !forged.contains("Permission denied"),
        "a forged key must stop ssh before authentication: {forged}"
    );
    println!("pinned: {pinned}\nforged: {forged}");
}
