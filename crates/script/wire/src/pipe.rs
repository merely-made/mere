// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! [`crate::stream`] frames over two OS pipes.

use std::io::{self, PipeReader, PipeWriter};

use crate::stream;

/// The consumer's end.
pub type Client = stream::Client<PipeReader, PipeWriter>;
/// The provider's end.
pub type Server = stream::Server<PipeReader, PipeWriter>;

/// A connected pair; neither side reads a frame longer than `max` bytes.
pub fn pair(max: usize) -> io::Result<(Client, Server)> {
    let (server_rx, client_tx) = io::pipe()?;
    let (client_rx, server_tx) = io::pipe()?;
    Ok((
        Client::new(client_rx, client_tx, max),
        Server::new(server_rx, server_tx, max),
    ))
}
