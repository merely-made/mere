// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Frames over any byte stream (D22): OS pipes, a child's stdin and stdout.
//!
//! The consumer opens with [`PREAMBLE`] and the provider echoes it, so a
//! peer speaking something else (an older JSON-lines endpoint, say) fails
//! at the first exchange with a plain error instead of a misread frame. The
//! preamble ends in a newline so a line-reading peer answers rather than
//! waits. Each frame is then a little-endian `u32` length and its bytes.

use std::io::{self, Read, Write};

use crate::{Serve, Transport, bad};

/// The greeting both ends exchange before the first frame.
pub const PREAMBLE: &[u8] = b"script-wire/1\n";

/// The consumer's end.
pub struct Client<R, W> {
    rx: R,
    tx: W,
    max: usize,
    greeted: bool,
}

/// The provider's end.
pub struct Server<R, W> {
    rx: R,
    tx: W,
    max: usize,
}

impl<R: Read, W: Write> Client<R, W> {
    /// Reads replies from `rx` and writes requests to `tx`; no reply longer
    /// than `max` bytes is read.
    pub fn new(rx: R, tx: W, max: usize) -> Self {
        Self {
            rx,
            tx,
            max,
            greeted: false,
        }
    }
}

impl<R: Read, W: Write> Server<R, W> {
    /// Reads requests from `rx` and writes replies to `tx`; no request
    /// longer than `max` bytes is read.
    pub fn new(rx: R, tx: W, max: usize) -> Self {
        Self { rx, tx, max }
    }
}

fn hung_up() -> io::Error {
    io::Error::new(io::ErrorKind::BrokenPipe, "provider hung up")
}

fn write_frame(w: &mut impl Write, frame: &[u8]) -> io::Result<()> {
    let len = u32::try_from(frame.len()).map_err(|_| bad("frame over 4 GiB".into()))?;
    w.write_all(&len.to_le_bytes())?;
    w.write_all(frame)?;
    w.flush()
}

/// `None` at a clean end of stream.
fn read_frame(r: &mut impl Read, max: usize) -> io::Result<Option<Vec<u8>>> {
    let mut len = [0; 4];
    match r.read_exact(&mut len) {
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        other => other?,
    }
    let len = u32::from_le_bytes(len) as usize;
    if len > max {
        return Err(bad(format!("frame of {len} bytes, over {max}")));
    }
    let mut frame = vec![0; len];
    r.read_exact(&mut frame)?;
    Ok(Some(frame))
}

/// Read the peer's preamble. `None` if the stream ended before any byte.
fn read_preamble(r: &mut impl Read) -> io::Result<Option<()>> {
    let mut got = vec![0; PREAMBLE.len()];
    let mut filled = 0;
    while filled < got.len() {
        match r.read(&mut got[filled..])? {
            0 if filled == 0 => return Ok(None),
            0 => break,
            n => filled += n,
        }
    }
    if got[..filled] != *PREAMBLE {
        return Err(bad(format!(
            "the peer does not speak {}: it began {:?}",
            String::from_utf8_lossy(&PREAMBLE[..PREAMBLE.len() - 1]),
            String::from_utf8_lossy(&got[..filled])
        )));
    }
    Ok(Some(()))
}

impl<R: Read, W: Write> Transport for Client<R, W> {
    fn call(&mut self, frame: Vec<u8>) -> io::Result<Vec<u8>> {
        if !self.greeted {
            self.tx.write_all(PREAMBLE)?;
        }
        write_frame(&mut self.tx, &frame)?;
        if !self.greeted {
            read_preamble(&mut self.rx)?.ok_or_else(hung_up)?;
            self.greeted = true;
        }
        read_frame(&mut self.rx, self.max)?.ok_or_else(hung_up)
    }
}

impl<R: Read, W: Write> Serve for Server<R, W> {
    fn serve(mut self, mut reply: impl FnMut(&[u8]) -> io::Result<Vec<u8>>) -> io::Result<()> {
        if read_preamble(&mut self.rx)?.is_none() {
            return Ok(());
        }
        self.tx.write_all(PREAMBLE)?;
        self.tx.flush()?;
        while let Some(frame) = read_frame(&mut self.rx, self.max)? {
            write_frame(&mut self.tx, &reply(&frame)?)?;
        }
        Ok(())
    }
}
