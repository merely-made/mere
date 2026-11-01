// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Where is each paired device now? Reads the running resident's paired-device
//! directory through the owner-only application door and prints it.
//!
//! `--ssh-config` prints instead one `<label>-key` Host block per device for
//! SSH by key (device pairing plan D3, decisions D7 and D8): its
//! `ProxyCommand` runs `djinn-ssh` with the device's node id, and its
//! `HostKeyAlias` is the one `ssh -G <label>` already resolves, so the
//! existing `known_hosts` entry still answers and no prompt appears.

use mere_resident::resident_devices::{
    AddrKindV1, DEVICE_DIRECTORY_APP, DEVICE_DIRECTORY_ROUTE, DeviceDirectoryV1, PairedDeviceV1,
    not_connected_path_active, read_directory,
};
use djinn::door::app_admission::{AppId, AppRouteId};
use graphshell_endpoint::door::projection::AppBrokerClient;

const USAGE: &str = "usage: djinn-devices [--json | --ssh-config]";

#[tokio::main(flavor = "multi_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut json = false;
    let mut ssh_config = false;
    for argument in std::env::args().skip(1) {
        match argument.as_str() {
            "--json" => json = true,
            "--ssh-config" => ssh_config = true,
            _ => return Err(USAGE.into()),
        }
    }
    if json && ssh_config {
        return Err(USAGE.into());
    }
    let mut client = AppBrokerClient::open_route(
        AppId::new(DEVICE_DIRECTORY_APP),
        AppRouteId::new(DEVICE_DIRECTORY_ROUTE)?,
    )
    .await?;
    let directory = read_directory(&mut client).await?;
    client.close().await?;
    if ssh_config {
        let helper = std::env::current_exe()?
            .with_file_name(format!("djinn-ssh{}", std::env::consts::EXE_SUFFIX));
        print!(
            "{}",
            render_ssh_config(&directory, &helper.to_string_lossy(), resolved_host_key_alias)
        );
    } else if json {
        println!("{}", serde_json::to_string_pretty(&directory)?);
    } else {
        print!("{}", render(&directory));
    }
    Ok(())
}

fn render(directory: &DeviceDirectoryV1) -> String {
    let mut out = format!("this device  {}\n", directory.local_node);
    if directory.devices.is_empty() {
        out.push_str("no paired devices\n");
    }
    for device in &directory.devices {
        out.push('\n');
        out.push_str(&render_device(device));
    }
    out
}

fn kind(kind: AddrKindV1) -> &'static str {
    match kind {
        AddrKindV1::Direct => "direct",
        AddrKindV1::Relay => "relay",
        AddrKindV1::Other => "other",
    }
}

fn render_device(device: &PairedDeviceV1) -> String {
    let label = if device.label.is_empty() {
        "(no label)"
    } else {
        &device.label
    };
    let marked_active = device.path.iter().any(|addr| addr.active);
    let state = match (device.connected, device.reachable) {
        (true, _) => "connected",
        (false, _) if marked_active => not_connected_path_active(device),
        (false, true) => "not connected (an address is known)",
        (false, false) => "not connected (no address known)",
    };
    let path: Vec<String> = device
        .path
        .iter()
        .map(|addr| {
            let active = if addr.active { " (active)" } else { "" };
            format!("{} {}{active}", kind(addr.kind), addr.addr)
        })
        .collect();
    let hint = match &device.hint {
        None => "none saved".to_string(),
        Some(hint) => match &hint.unreadable {
            Some(reason) => format!("unreadable: {reason}"),
            None => hint
                .addrs
                .iter()
                .map(|addr| format!("{} {}", kind(addr.kind), addr.addr))
                .collect::<Vec<_>>()
                .join(", "),
        },
    };
    format!(
        "{label}  {}\n  root     {}\n  pairing  {} (added {} ms)\n  now      {state}\n  path     {}\n  hint     {hint}\n",
        device.node_id,
        device.root.as_deref().unwrap_or("none (receive-only)"),
        device.pairing_id.as_deref().unwrap_or("none"),
        device.added_ms,
        if path.is_empty() {
            "none".to_string()
        } else {
            path.join(", ")
        },
    )
}

/// One Host block per paired device. `host_key_alias` names the alias an
/// existing ssh configuration resolves for a label, if any.
fn render_ssh_config(
    directory: &DeviceDirectoryV1,
    helper: &str,
    host_key_alias: impl Fn(&str) -> Option<String>,
) -> String {
    let helper = if helper.contains(' ') {
        format!("\"{helper}\"")
    } else {
        helper.to_string()
    };
    let mut out = String::new();
    for device in &directory.devices {
        let name = alias_name(device);
        let alias = host_key_alias(&name).unwrap_or_else(|| name.clone());
        out.push_str(&format!(
            "Host {name}-key\n    ProxyCommand {helper} {}\n    HostKeyAlias {alias}\n\n",
            device.node_id
        ));
    }
    out
}

/// A device's label as an ssh host name: lower case, runs of anything else
/// than letters, digits, `.` and `-` made one `-`. A device with no label is
/// named by its node id's first eight characters.
fn alias_name(device: &PairedDeviceV1) -> String {
    let mut name = String::new();
    for c in device.label.trim().chars() {
        if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
            name.push(c.to_ascii_lowercase());
        } else if !name.ends_with('-') {
            name.push('-');
        }
    }
    let name = name.trim_matches('-').to_string();
    if name.is_empty() {
        format!("device-{}", &device.node_id[..8.min(device.node_id.len())])
    } else {
        name
    }
}

/// The `HostKeyAlias` ssh resolves for `host` now, or its `HostName` when no
/// alias is set: the name its `known_hosts` entry is under. `None` when ssh
/// is not installed or `host` is not configured.
fn resolved_host_key_alias(host: &str) -> Option<String> {
    let output = std::process::Command::new("ssh").args(["-G", host]).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let value = |key: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(key)?.strip_prefix(' ').map(str::to_string))
    };
    let alias = value("hostkeyalias").or_else(|| value("hostname"))?;
    // An unconfigured host resolves to itself, which names no existing entry.
    (alias != host).then_some(alias)
}

#[cfg(test)]
mod tests {
    use mere_resident::resident_devices::PathAddrV1;

    use super::*;

    /// Not connected while iroh still lists a path: on the overlay gossip
    /// dropped the device, off it no connection is open (ruling 50).
    #[test]
    fn a_dropped_device_with_an_active_path_names_which_rule_dropped_it() {
        let mut device = PairedDeviceV1 {
            node_id: "ab".repeat(32),
            label: "thinkpad".into(),
            root: None,
            pairing_id: None,
            added_ms: 1,
            connected: false,
            on_overlay: true,
            reachable: true,
            path: vec![PathAddrV1 {
                kind: AddrKindV1::Direct,
                addr: "192.168.1.32:51234".into(),
                active: true,
            }],
            hint: None,
        };
        let on = render_device(&device);
        assert!(
            on.contains(
                "\n  now      not connected (no gossip neighbour; a path is still active)\n"
            ),
            "{on}"
        );
        device.on_overlay = false;
        let off = render_device(&device);
        assert!(
            off.contains(
                "\n  now      not connected (no open connection; a path is still active)\n"
            ),
            "{off}"
        );
    }

    #[test]
    fn ssh_config_names_each_device_by_node_id_and_keeps_its_host_key_alias() {
        let device = |label: &str, node: char| PairedDeviceV1 {
            node_id: node.to_string().repeat(64),
            label: label.into(),
            root: None,
            pairing_id: None,
            added_ms: 1,
            connected: false,
            on_overlay: false,
            reachable: false,
            path: Vec::new(),
            hint: None,
        };
        let directory = DeviceDirectoryV1 {
            version: 1,
            local_node: "0".repeat(64),
            devices: vec![device("T-PC", 'a'), device("my laptop", 'b'), device("", 'c')],
        };
        let config = render_ssh_config(&directory, "C:/Program Files/djinn-ssh.exe", |host| {
            (host == "t-pc").then(|| "thinkpad-l14-f.local".to_string())
        });
        assert_eq!(
            config,
            format!(
                "Host t-pc-key\n    ProxyCommand \"C:/Program Files/djinn-ssh.exe\" {}\n    HostKeyAlias thinkpad-l14-f.local\n\n\
                 Host my-laptop-key\n    ProxyCommand \"C:/Program Files/djinn-ssh.exe\" {}\n    HostKeyAlias my-laptop\n\n\
                 Host device-cccccccc-key\n    ProxyCommand \"C:/Program Files/djinn-ssh.exe\" {}\n    HostKeyAlias device-cccccccc\n\n",
                "a".repeat(64),
                "b".repeat(64),
                "c".repeat(64),
            )
        );
    }
}
