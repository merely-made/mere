// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Restoration goes through the same owner as a direct edit. Relationship
//! differences are read-only input for a separate authorized reconciliation.
use super::*;
use crate::graph_session::PinnedView;
use mere::{
    checkpoint::{Scope, Selection},
    session::SessionGraph,
};
use oxrdf::Quad;
use std::collections::HashSet;

pub fn pinned_context<G: SessionGraph>(
    pin: &PinnedView<G>,
    selection: &Selection,
    mut scope: Scope,
    allow: impl Fn(&Quad) -> bool,
) -> Result<Context, String> {
    scope.revision = format!("{}/{}/{}", pin.session().0, pin.cursor().0, pin.digest());
    selection.capture(pin.dataset(), scope, allow)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Guard {
    pub from: ManifestId,
    pub binding: Binding,
    pub source: Hash,
    pub baseline: Option<Hash>,
    pub owned: Hash,
    pub disk: Option<Hash>,
    pub graph: String,
    pub context: Hash,
}

fn base(c: &Capture) -> Result<Option<Hash>, String> {
    match &c.baseline {
        Baseline::SameAsWorking => c.working.digest().map(Some),
        Baseline::Distinct(source) => source.digest().map(Some),
        Baseline::NeverSaved => Ok(None),
    }
}

impl Guard {
    fn observe(from: ManifestId, c: &Capture, disk: Option<Hash>) -> Result<Self, String> {
        c.validate()?;
        Ok(Self {
            from,
            binding: c.binding.clone(),
            source: c.working.digest()?,
            baseline: base(c)?,
            owned: Hash::of(
                &eidetic::pack::to_canonical(&(&c.owned_facets, &c.assets)).map_err(err)?,
            ),
            disk,
            graph: c.context.scope().revision.clone(),
            context: Hash::of(&c.context.encode()?),
        })
    }
    /// Called after acquiring the owner's write guard, before replacing
    /// either source or facets. An absent file is not a read error.
    pub fn recheck(&self, current: &Capture, disk: Option<Hash>) -> Result<(), String> {
        if *self != Self::observe(self.from, current, disk)? {
            return Err("live document changed after restore review".into());
        }
        Ok(())
    }
}

pub struct Comparison {
    pub expected: Guard,
    pub historical_only: Vec<Quad>,
    pub live_only: Vec<Quad>,
    pub source_changed: bool,
    pub baseline_changed: bool,
    pub assets_changed: bool,
    pub facets_changed: bool,
}

pub struct Restore<'a> {
    pub from: ManifestId,
    pub expected: &'a Guard,
    pub source: &'a Source,
    pub assets: &'a BTreeMap<String, Part>,
    pub owned_facets: &'a BTreeMap<String, Part>,
}

/// Recheck authorization, the entire guard and facet ownership in the owner
/// transaction. Retain a recoverable intent if crossing a filesystem boundary.
pub trait RestoreGate {
    fn commit(&mut self, change: Restore<'_>) -> Result<Hash, String>;
}

pub struct Historical {
    root: ManifestId,
    capture: Capture,
}
impl Historical {
    pub(super) fn verified(root: ManifestId, capture: Capture) -> Self {
        Self { root, capture }
    }
    pub fn capture(&self) -> &Capture {
        &self.capture
    }
    pub fn root(&self) -> ManifestId {
        self.root
    }
    pub fn compare(&self, live: &Capture, disk: Option<Hash>) -> Result<Comparison, String> {
        let old = &self.capture;
        let expected = Guard::observe(self.root, live, disk)?;
        if old.binding.document != live.binding.document
            || old.binding.domain != live.binding.domain
        {
            return Err("different document".into());
        }
        let current: HashSet<_> = live.context.quads().iter().collect();
        let historical: HashSet<_> = old.context.quads().iter().collect();
        Ok(Comparison {
            baseline_changed: base(old)? != expected.baseline,
            assets_changed: old.assets != live.assets,
            expected,
            historical_only: old
                .context
                .quads()
                .iter()
                .filter(|q| !current.contains(q))
                .cloned()
                .collect(),
            live_only: live
                .context
                .quads()
                .iter()
                .filter(|q| !historical.contains(q))
                .cloned()
                .collect(),
            source_changed: old.working != live.working,
            facets_changed: old.owned_facets != live.owned_facets,
        })
    }
    pub fn restore(&self, guard: &Guard, gate: &mut impl RestoreGate) -> Result<Hash, String> {
        if guard.from != self.root
            || self.capture.binding.document != guard.binding.document
            || self.capture.binding.domain != guard.binding.domain
        {
            return Err("restore target changed".into());
        }
        gate.commit(Restore {
            from: self.root,
            expected: guard,
            source: &self.capture.working,
            assets: &self.capture.assets,
            owned_facets: &self.capture.owned_facets,
        })
    }
}
