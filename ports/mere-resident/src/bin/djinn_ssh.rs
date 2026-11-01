// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! SSH by key's `ProxyCommand` (device pairing plan D3): `djinn-ssh <node id>`
//! asks the running resident, over the door's channel route, to dial that
//! paired device, and carries ssh's standard input and output across it.
//! `djinn-devices --ssh-config` prints the Host blocks that call it.

use djinn::door::app_admission::{AppId, AppRouteId};
use djinn::door::app_client::AppConnection;
use mere_resident::ssh_forward::{SSH_FORWARD_APP, SSH_FORWARD_ROUTE, SshOpenV1};
use tokio::io::AsyncWriteExt;

const USAGE: &str = "usage: djinn-ssh <64-hex node id>";

#[tokio::main(flavor = "multi_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let (Some(node), None) = (args.next(), args.next()) else {
        return Err(USAGE.into());
    };
    mere_resident::settings::parse_hex32(&node)?;
    let stream = AppConnection::open_route(
        AppId::new(SSH_FORWARD_APP),
        AppRouteId::new(SSH_FORWARD_ROUTE)?,
    )
    .await?
    .open_channel(SshOpenV1 { node })
    .await?;
    let (mut from_device, mut to_device) = tokio::io::split(stream);
    let down = async {
        let mut stdout = tokio::io::stdout();
        tokio::io::copy(&mut from_device, &mut stdout).await?;
        stdout.flush().await
    };
    let up = async {
        tokio::io::copy(&mut tokio::io::stdin(), &mut to_device).await?;
        to_device.shutdown().await
    };
    tokio::pin!(down);
    // The device closing ends the session; ssh closing its side waits for
    // the device to finish.
    tokio::select! {
        result = &mut down => result?,
        result = up => {
            result?;
            down.await?;
        },
    }
    Ok(())
}
