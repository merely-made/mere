// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Addressable checkpoints share the recorded session's writer authority.
use super::*;
use crate::addressable_graph::{AddressableGraphStore, ResidencyRoots, ResidentGraph};
impl<B: Backend + Clone> GraphSession<B> {
    /// The addressable store of this session's root graph, for a host that
    /// stages its own settings writes beside the policy.
    pub fn resident_store(&self) -> AddressableGraphStore<B> {
        AddressableGraphStore::new(
            self.slots.backend().clone(),
            *self.manifest.root_graph_id.as_uuid(),
        )
    }

    /// The addressable publication of this session's graph, prepared without
    /// storage. The same qualification and completeness rules as
    /// [`publish_resident_checkpoint`](Self::publish_resident_checkpoint).
    pub(crate) fn prepare_resident_publication(
        &self,
    ) -> Result<crate::addressable_graph::PreparedGraphPublication, SessionError> {
        if self.placement.is_none() {
            return Err(SessionError::Validation(
                "addressable publication requires qualified recorded placement".into(),
            ));
        }
        AddressableGraphStore::new(
            self.slots.backend().clone(),
            *self.manifest.root_graph_id.as_uuid(),
        )
        .prepare_recorded_graph(&self.graph)
        .map_err(SessionError::Store)
    }
    /// DROPPABLE prototype (engine split D167 assessment): the refusals a
    /// publication preflight needs, placement and a residency limit, without
    /// preparing the publication. `publish_phases::set_preflight_prepares`
    /// restores the full prepare for A/B.
    pub(crate) fn check_resident_publishable(&self) -> Result<(), SessionError> {
        if crate::addressable_graph::publish_phases::preflight_prepares() {
            return self.prepare_resident_publication().map(|_| ());
        }
        if self.placement.is_none() {
            return Err(SessionError::Validation(
                "addressable publication requires qualified recorded placement".into(),
            ));
        }
        if self
            .graph
            .known_coverage()
            .limits
            .iter()
            .any(|l| l.layer == kernel::graph::CoverageLayer::Residency)
        {
            return Err(SessionError::Store(muniment::StoreError::Codec(
                "cannot publish a residency-limited view as complete truth".into(),
            )));
        }
        Ok(())
    }
    pub async fn publish_resident_checkpoint(&mut self) -> Result<String, SessionError> {
        if self.placement.is_none() {
            return Err(SessionError::Validation(
                "addressable publication requires qualified recorded placement".into(),
            ));
        }
        // Refuse before checkpointing too: a limited view cannot become the
        // authority for an existing session's baseline or journal.
        if self
            .graph
            .known_coverage()
            .limits
            .iter()
            .any(|l| l.layer == kernel::graph::CoverageLayer::Residency)
        {
            return Err(SessionError::Validation(
                "cannot checkpoint a residency-limited graph".into(),
            ));
        }
        self.checkpoint().await?;
        AddressableGraphStore::new(
            self.slots.backend().clone(),
            *self.manifest.root_graph_id.as_uuid(),
        )
        .write_recorded_graph(&self.graph)
        .await
        .map_err(SessionError::Store)
    }
}
impl<B: Backend + Clone> MereSessions<B> {
    pub async fn open_resident_graph(
        &self,
        id: SessionId,
        roots: ResidencyRoots,
    ) -> Result<ResidentGraph<B>, SessionError> {
        let slots = self.slots();
        let manifest: GraphSessionManifest = read(&slots, &Keys::new(id).at(MANIFEST))
            .await?
            .ok_or(SessionError::Missing(id))?;
        if manifest.session_id != id {
            return Err(SessionError::Corrupt(
                "resident session manifest identity mismatch".into(),
            ));
        }
        AddressableGraphStore::new(self.backend.clone(), *manifest.root_graph_id.as_uuid())
            .open(roots)
            .await
            .map_err(SessionError::Store)
    }
}
