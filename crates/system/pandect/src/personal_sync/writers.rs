// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! A personal graph's writers, folded from its own log (persona document
//! D73): every presentation stored, checked again on the way in, fed to one
//! directory. Persona documents go in before device documents, each in text
//! order, so the order operations arrived in does not matter.

use std::collections::{BTreeMap, BTreeSet};

use insigne::document::Role;
use insigne::document::directory::{Directory, Listed};
use muniment::Backend;
use p2panda_core::{Operation, Topic, VerifyingKey};
use p2panda_store::topics::TopicStore;
use stickleback::MunimentStore;

use super::listed::{check_presentation, personal_graph_device_label, presented};
use super::{
    PersonalEncryption, PersonalGraphError, PersonalGraphExt, PersonalGraphRecord, from_operation,
};

/// Who writes a personal graph by its presented documents.
#[derive(Clone, Debug, Default)]
pub struct GraphWriters {
    label: String,
    documents: Directory,
    /// Author → every master its presentations stood for.
    named: BTreeMap<[u8; 32], BTreeSet<[u8; 32]>>,
    persona_texts: BTreeSet<String>,
    device_texts: BTreeSet<String>,
}

impl GraphWriters {
    /// Fold the presentations among `operations`; anything else, and any
    /// presentation that does not check, is passed over.
    pub(super) fn from_presentations<'a>(
        graph: [u8; 32],
        operations: impl IntoIterator<Item = (&'a Operation<PersonalGraphExt>, &'a PersonalGraphRecord)>,
    ) -> Self {
        let mut writers = Self {
            label: personal_graph_device_label(graph),
            ..Self::default()
        };
        for (operation, record) in operations {
            let Some((persona, device)) = presented(record) else {
                continue;
            };
            let Ok(listed) = check_presentation(graph, operation, persona, device) else {
                continue;
            };
            let author = *operation.header.verifying_key.as_bytes();
            writers.named.entry(author).or_default().insert(listed.master);
            writers.persona_texts.insert(persona.to_owned());
            writers.device_texts.insert(device.to_owned());
        }
        for text in &writers.persona_texts {
            let _ = writers.documents.take_persona(text);
        }
        for text in &writers.device_texts {
            let _ = writers.documents.take_device(text);
        }
        writers
    }

    /// The persona master key behind `author`, while its documents list it.
    pub fn master_of(&self, author: &[u8; 32]) -> Option<[u8; 32]> {
        self.listed(author).map(|listed| *listed.master())
    }

    /// Whether the held documents list `author` now.
    pub fn is_listed(&self, author: &[u8; 32]) -> bool {
        self.listed(author).is_some()
    }

    /// The carrier key under the same label as `author`, in the device
    /// document that lists it.
    pub fn carrier_of(&self, author: &[u8; 32]) -> Option<[u8; 32]> {
        self.listed(author)?.key(Role::Carrier).copied()
    }

    /// The author under the same label as `carrier`, when that label is
    /// this graph's. A carrier two places list answers nobody (D46).
    pub fn author_of_carrier(&self, carrier: &[u8; 32]) -> Option<[u8; 32]> {
        let listed = self.documents.carrier(carrier).ok()?;
        if listed.label() != self.label {
            return None;
        }
        let author = *listed.key(Role::Author)?;
        (self.carrier_of(&author) == Some(*carrier)).then_some(author)
    }

    /// The verified documents.
    pub fn documents(&self) -> &Directory {
        &self.documents
    }

    /// Every persona document presented that checked, in text order.
    pub fn persona_texts(&self) -> impl Iterator<Item = &str> + '_ {
        self.persona_texts.iter().map(String::as_str)
    }

    /// Every device document presented that checked, in text order.
    pub fn device_texts(&self) -> impl Iterator<Item = &str> + '_ {
        self.device_texts.iter().map(String::as_str)
    }

    /// The one place the persona `author` presented for lists it, under
    /// this graph's label. An author that presented for two personas
    /// resolves to none.
    fn listed(&self, author: &[u8; 32]) -> Option<Listed<'_>> {
        let mut named = self.named.get(author)?.iter();
        let master = named.next()?;
        if named.next().is_some() {
            return None;
        }
        let persona = insigne::persona_uuid(master);
        let listed = self.documents.author_of(&persona, author).ok()?;
        (listed.label() == self.label).then_some(listed)
    }
}

/// A graph's writers, read without a key: only the plaintext presentations.
///
/// # Errors
///
/// [`PersonalGraphError::Store`] when the store cannot be read.
pub async fn graph_writers<B: Backend + Clone + Send + Sync + 'static>(
    store: &MunimentStore<B, PersonalGraphExt>,
    graph: [u8; 32],
) -> Result<GraphWriters, PersonalGraphError> {
    let by_author: BTreeMap<VerifyingKey, Vec<u64>> =
        TopicStore::<Topic, VerifyingKey, u64>::resolve(store, &Topic::from(graph)).await?;
    let mut presentations = Vec::new();
    for (author, mut logs) in by_author {
        logs.sort_unstable();
        logs.dedup();
        for log_id in logs {
            let entries = store
                .get_log_entries(&author, &log_id, None, None)
                .await?
                .unwrap_or_default();
            for (operation, _) in entries {
                if operation.header.extensions.encryption != PersonalEncryption::Plaintext {
                    continue;
                }
                let Ok(record) = from_operation(&operation, None) else {
                    continue;
                };
                if presented(&record).is_some() {
                    presentations.push((operation, record));
                }
            }
        }
    }
    let operations = presentations.iter().map(|(operation, record)| (operation, record));
    Ok(GraphWriters::from_presentations(graph, operations))
}
