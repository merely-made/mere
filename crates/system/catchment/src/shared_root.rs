// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! The family-shared root: one identity for every Merely application.
//!
//! A persona is the point of sharing. Knot, Graphshell, Turnstone, Woodshed and
//! the rest are separate products, but they are the same person's, and a
//! document sealed on one should open on another. That only works if they agree
//! on where the wallet and the personas live, which they did not: each app
//! passed its own private data root, so `ensure_local_device_identity` minted a
//! different device identity per app and personas lived under whichever product
//! happened to create them.
//!
//! So the split is: **personas and the identity wallet are family-shared, and
//! everything else stays app-private.** An app keeps its own root for sessions,
//! graphs, and settings, and asks [`shared_root`] for identity.

use std::path::{Path, PathBuf};

use sporran::PERSONAS_DIR;
use sporran::wallet_store::IDENTITY_DIR;

/// The environment override, for scenario runs and for pointing a test at a
/// scratch profile rather than the real one.
pub const SHARED_ROOT_ENV: &str = "MERE_ROOT";

/// The directory family-shared state lives in, under the platform data dir.
const SHARED_DIR: &str = "mere";

/// Where personas and the identity wallet live for every application on this
/// machine.
///
/// `MERE_ROOT` wins when set. Otherwise the platform data directory plus
/// `mere`, and the current directory if the platform exposes no data dir, which
/// matches the posture the apps already take: a machine without one still runs,
/// it just keeps its state somewhere less tidy.
pub fn shared_root() -> PathBuf {
    if let Some(root) = std::env::var_os(SHARED_ROOT_ENV) {
        return PathBuf::from(root);
    }
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(SHARED_DIR)
}

/// Whether `root` already holds family identity state.
pub fn has_identity(root: &Path) -> bool {
    root.join(IDENTITY_DIR).is_dir() || root.join(PERSONAS_DIR).is_dir()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_override_wins_so_a_scenario_can_use_a_scratch_profile() {
        // Set and read in one test rather than asserting the default, because
        // the default depends on the platform's data dir.
        let scratch = tempfile::tempdir().unwrap();
        unsafe { std::env::set_var(SHARED_ROOT_ENV, scratch.path()) };
        assert_eq!(shared_root(), scratch.path());
        unsafe { std::env::remove_var(SHARED_ROOT_ENV) };
    }
}
