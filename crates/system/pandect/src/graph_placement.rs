// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Explicit input placement; a missing profile remains unqualified.

use mere::model::legacy::LegacyResourceOriginResolution;
use mere::session::SessionGraph;
use muniment::Seq;
use serde::{Deserialize, Serialize};

/// The writer's placement contract, independent of the claims currently held.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PlacementProfile {
    /// What a legacy-translated session stored: an old form, refused by name
    /// (long-runs D78).
    LegacySurfaceV1,
    RecordedStrataV1,
}

/// Materialize only the placement carried by the input boundary, over any
/// graph (engine split D257). Callers name the graph type: it is not
/// inferred from its snapshot.
pub fn materialize_snapshot_with<G: SessionGraph>(
    snapshot: &G::Snapshot,
    placement: Option<PlacementProfile>,
) -> Result<G, String> {
    match placement {
        Some(PlacementProfile::RecordedStrataV1) => G::from_snapshot(snapshot, true),
        None => G::from_snapshot(snapshot, false),
        Some(PlacementProfile::LegacySurfaceV1) => {
            Err("legacy graph placement requires qualified replay".into())
        },
    }
}

/// The retained baseline. `placement.json` still stores the two legacy
/// fields, empty, so they stay in the shape; a recorded placement that fills
/// them is refused.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionPlacement {
    pub baseline: PlacementProfile,
    /// `None` is the empty prefix, never the session's future journal.
    pub legacy_journal_until: Option<Seq>,
    #[serde(default)]
    pub origins: Vec<LegacyResourceOriginResolution>,
}

impl SessionPlacement {
    pub fn recorded() -> Self {
        Self {
            baseline: PlacementProfile::RecordedStrataV1,
            legacy_journal_until: None,
            origins: Vec::new(),
        }
    }

    pub(crate) fn cutoff(&self) -> Seq {
        self.legacy_journal_until.unwrap_or(Seq(0))
    }
}
