// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Writing an operation through the replica's writer handle, and a listed
//! writer's presentation of its documents (persona document D73, D75).

use identity::AttestationKeys;
use muniment::Backend;
use p2panda_core::{Operation, VerifyingKey};

use super::listed::presented;
use super::{
    PERSONAL_GRAPH_LOG, PersonalEncryption, PersonalGraphError, PersonalGraphEvent,
    PersonalGraphExt, PersonalGraphRecord, PersonalGraphReplica, author_head, causal_entries,
    causal_projection, from_operation, load_records, observed_frontier, to_operation,
};

impl<B: Backend + Clone + Send + Sync + 'static> PersonalGraphReplica<B> {
    /// Present this writer's two signed documents, unless its newest
    /// presentation here already carries exactly these texts. The operation
    /// written, or `None` when nothing changed.
    ///
    /// # Errors
    ///
    /// As [`PersonalGraphReplica::author`]; a refused presentation is
    /// [`PersonalGraphError::Process`] with the admission's code.
    pub async fn present(
        &mut self,
        persona_document: impl Into<String>,
        device_document: impl Into<String>,
    ) -> Result<Option<Operation<PersonalGraphExt>>, PersonalGraphError> {
        let persona_document = persona_document.into();
        let device_document = device_document.into();
        let newest = self.newest_presentation().await?;
        if newest.as_ref() == Some(&(persona_document.clone(), device_document.clone())) {
            return Ok(None);
        }
        let event = PersonalGraphEvent::PresentDevice {
            persona_document,
            device_document,
        };
        super::validate_event(&event).map_err(|error| PersonalGraphError::Excluded(error.to_string()))?;
        self.write(vec![event]).await.map(Some)
    }

    /// Whether this writer's log has opened here.
    pub(super) async fn has_presented(&self) -> Result<bool, PersonalGraphError> {
        let entries = self
            .store
            .get_log_entries(&self.author_key()?, &PERSONAL_GRAPH_LOG, None, Some(0))
            .await?;
        Ok(entries.is_some())
    }

    async fn newest_presentation(&self) -> Result<Option<(String, String)>, PersonalGraphError> {
        let entries = self
            .store
            .get_log_entries(&self.author_key()?, &PERSONAL_GRAPH_LOG, None, None)
            .await?
            .unwrap_or_default();
        let mut newest = None;
        for (operation, _) in entries {
            if operation.header.extensions.encryption != PersonalEncryption::Plaintext {
                continue;
            }
            let Ok(record) = from_operation(&operation, None) else {
                continue;
            };
            if let Some((persona, device)) = presented(&record) {
                newest = Some((persona.to_owned(), device.to_owned()));
            }
        }
        Ok(newest)
    }

    fn author_key(&self) -> Result<VerifyingKey, PersonalGraphError> {
        VerifyingKey::from_bytes(&self.writer.public_key())
            .map_err(|_| PersonalGraphError::Signing(stickleback::SigningRefusal::InvalidWriter))
    }

    /// Write `events` as this replica's next operation and accept it. A
    /// signer that refuses leaves nothing written.
    pub(super) async fn write(
        &mut self,
        events: Vec<PersonalGraphEvent>,
    ) -> Result<Operation<PersonalGraphExt>, PersonalGraphError> {
        let (records, _) = load_records(&self.store, self.graph, self.keyring.as_ref()).await?;
        let entries = causal_entries(&records);
        let causal = causal_projection(&entries)?;
        if !causal.pending.is_empty() {
            return Err(PersonalGraphError::PendingHistory(causal.pending.len()));
        }
        let parents = observed_frontier(&entries)?;
        let subject = if let Some(persona) = self.writer.persona() {
            persona
        } else if let Some(attestation) = self.writer_attestation.as_ref() {
            attestation
                .master_public_key()
                .map(|key| key.to_bytes())
                .map_err(|_| PersonalGraphError::WriterNotAdmitted)?
        } else {
            self.writer.public_key()
        };
        if !self.roster.admits(&subject) {
            return Err(PersonalGraphError::WriterNotAdmitted);
        }
        let (seq_num, backlink) =
            author_head(&entries, self.writer.public_key(), &PERSONAL_GRAPH_LOG)?;
        let operation = to_operation(
            &self.writer,
            self.graph,
            &PersonalGraphRecord {
                events,
                parents,
                writer_attestation: self.writer_attestation.clone(),
            },
            seq_num,
            backlink,
            self.keyring.as_deref(),
        )?;
        self.accept(&operation).await?;
        Ok(operation)
    }
}
