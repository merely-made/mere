// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Listed writers at admission (`dramatis/design_docs/2026-12-04_persona_document_plan.md`,
//! D53, D72, D73, D75).
//!
//! A listed writer's operations name its persona's master key and carry no
//! attestation. Its log opens with a presentation of its two signed
//! documents, in the clear, which is judged alone: the documents verify, the
//! device document lists the author under this graph's label, and the
//! roster admits the persona. Every later operation by that author stands on
//! its opening.

use std::collections::BTreeMap;

use muniment::Backend;
use p2panda_core::Operation;
use stickleback::{
    ListedWriter, MunimentStore, PresentationFault, ProcessError, Reject, WriterUnlisted, presents,
};

use super::{
    PERSONAL_GRAPH_LOG, PersonalEncryption, PersonalGraphEvent, PersonalGraphExt,
    PersonalGraphRecord, StoredRecord, SyncRoster, from_operation,
};

/// The start of every personal graph's device label, for the grant (D72).
pub const PERSONAL_GRAPH_LABEL_PREFIX: &str = "graph-";

const DEVICE_LABEL_CONTEXT: &str = "mere.personal-graph.device-label.v1";

/// The most bytes either presented text may carry.
///
/// A device document lists two keys per personal graph the device writes
/// (D72), each some 400 bytes with its relationship entry, beside its other
/// labels. 256 KiB holds about 300 graphs, and the two texts together stay
/// within half of the 1 MiB payload limit.
pub const MAX_PRESENTED_TEXT_BYTES: usize = 256 * 1024;

/// Opening verdicts by author: the master each author's opening stands for.
pub(super) type Openings = BTreeMap<[u8; 32], Result<[u8; 32], Reject>>;

/// The device label a personal graph's author and carrier key sit under:
/// `graph-` and the hex of a hash of the graph id (D72).
pub fn personal_graph_device_label(graph: [u8; 32]) -> String {
    let hash = blake3::derive_key(DEVICE_LABEL_CONTEXT, &graph);
    format!("{PERSONAL_GRAPH_LABEL_PREFIX}{}", hex::encode(hash))
}

pub(super) fn validate_presentation(
    persona_document: &str,
    device_document: &str,
) -> Result<(), Reject> {
    let longest = persona_document.len().max(device_document.len());
    if longest > MAX_PRESENTED_TEXT_BYTES {
        return Err(Reject::new(
            "presented-document-too-large",
            format!("a presented document is {longest} bytes; at most {MAX_PRESENTED_TEXT_BYTES}"),
        ));
    }
    Ok(())
}

/// The two texts of a record that is one presentation and nothing else.
pub(super) fn presented(record: &PersonalGraphRecord) -> Option<(&str, &str)> {
    match record.events.as_slice() {
        [
            PersonalGraphEvent::PresentDevice {
                persona_document,
                device_document,
            },
        ] => Some((persona_document, device_document)),
        _ => None,
    }
}

fn fault(fault: PresentationFault) -> Reject {
    Reject::new(fault.code(), fault.to_string())
}

fn unopened() -> Reject {
    Reject::new(
        "log-opens-without-presentation",
        "a log whose operations name a persona opens with a presentation of its documents",
    )
}

fn sealed_presentation() -> Reject {
    Reject::new(
        "sealed-presentation",
        "a presentation travels in the clear; a device with no key reads it",
    )
}

fn admitted(roster: &SyncRoster, master: [u8; 32]) -> Result<[u8; 32], Reject> {
    if roster.admits(&master) {
        return Ok(master);
    }
    Err(Reject::new(
        "personal-graph-writer-not-admitted",
        "stable writer subject is outside this graph roster",
    ))
}

/// A presentation judged alone: the documents verify, are the persona the
/// header names, list the operation's author, under this graph's label.
pub(super) fn check_presentation(
    graph: [u8; 32],
    operation: &Operation<PersonalGraphExt>,
    persona_document: &str,
    device_document: &str,
) -> Result<ListedWriter, Reject> {
    let author = *operation.header.verifying_key.as_bytes();
    let named = operation.header.extensions.persona;
    let listed = presents(author, named, persona_document, device_document).map_err(fault)?;
    if listed.label != personal_graph_device_label(graph) {
        return Err(Reject::new(
            "device-label-not-this-graph",
            "the device document lists the author under another label than this graph's",
        ));
    }
    Ok(listed)
}

/// The master an author's opening operation stands for.
pub(super) fn opening_master(
    graph: [u8; 32],
    roster: &SyncRoster,
    opening: &Operation<PersonalGraphExt>,
) -> Result<[u8; 32], Reject> {
    if opening.header.extensions.persona.is_none() || opening.header.seq_num != 0 {
        return Err(unopened());
    }
    let record = from_operation(opening, None).map_err(|_| unopened())?;
    let (persona_document, device_document) = presented(&record).ok_or_else(unopened)?;
    let listed = check_presentation(graph, opening, persona_document, device_document)?;
    admitted(roster, listed.master)
}

/// The opening verdicts of every persona-naming log among `records`.
pub(super) fn openings(graph: [u8; 32], roster: &SyncRoster, records: &[StoredRecord]) -> Openings {
    records
        .iter()
        .map(|stored| &stored.operation)
        .filter(|operation| operation.header.seq_num == 0)
        .filter(|operation| operation.header.extensions.persona.is_some())
        .map(|operation| {
            let author = *operation.header.verifying_key.as_bytes();
            (author, opening_master(graph, roster, operation))
        })
        .collect()
}

/// The opening verdict for `operation`'s author, read from the store: one
/// read of the author's sequence 0, and only for a later operation that
/// names a persona.
pub(super) async fn opening_of<B: Backend + Clone + Send + Sync + 'static>(
    store: &MunimentStore<B, PersonalGraphExt>,
    graph: [u8; 32],
    roster: &SyncRoster,
    operation: &Operation<PersonalGraphExt>,
) -> Result<Openings, ProcessError> {
    let mut openings = Openings::new();
    if operation.header.extensions.persona.is_none() || operation.header.seq_num == 0 {
        return Ok(openings);
    }
    let author = &operation.header.verifying_key;
    let entries = store
        .get_log_entries(author, &PERSONAL_GRAPH_LOG, None, Some(0))
        .await?;
    if let Some((opening, _)) = entries.into_iter().flatten().next() {
        let verdict = opening_master(graph, roster, &opening);
        openings.insert(*author.as_bytes(), verdict);
    }
    Ok(openings)
}

/// What the header says about a persona-naming operation: its subject when
/// it stands on its author's opening; `None` when it names no persona, or
/// opens its log and is judged with its record.
pub(super) fn listed_subject(
    openings: &Openings,
    operation: &Operation<PersonalGraphExt>,
) -> Result<Option<[u8; 32]>, Reject> {
    let extensions = &operation.header.extensions;
    let Some(persona) = extensions.persona else {
        return Ok(None);
    };
    if extensions.writer_attestation.is_some() {
        return Err(Reject::new(
            "persona-and-attestation",
            "an operation names its persona or carries an attestation, not both",
        ));
    }
    if operation.header.seq_num == 0 {
        if extensions.encryption != PersonalEncryption::Plaintext {
            return Err(sealed_presentation());
        }
        return Ok(None);
    }
    let author = operation.header.verifying_key.as_bytes();
    match openings.get(author) {
        None => Err(Reject::new(
            WriterUnlisted::NotYet.code(),
            "this author's opening presentation is not held here",
        )),
        Some(Err(refused)) => Err(refused.clone()),
        Some(Ok(master)) if *master != persona => Err(fault(PresentationFault::OtherPersona)),
        Some(Ok(master)) => Ok(Some(*master)),
    }
}

/// What the record adds (a sealed one is refused before this): a
/// presentation stands alone and is judged alone; a persona-naming log opens with one. The master for a
/// presentation, `None` for anything else.
pub(super) fn check_record(
    graph: [u8; 32],
    roster: &SyncRoster,
    operation: &Operation<PersonalGraphExt>,
    record: &PersonalGraphRecord,
) -> Result<Option<[u8; 32]>, Reject> {
    let presenting = record
        .events
        .iter()
        .any(|event| matches!(event, PersonalGraphEvent::PresentDevice { .. }));
    if !presenting {
        let opens = operation.header.seq_num == 0;
        if opens && operation.header.extensions.persona.is_some() {
            return Err(unopened());
        }
        return Ok(None);
    }
    let Some((persona_document, device_document)) = presented(record) else {
        return Err(Reject::new(
            "presentation-not-alone",
            "a presentation is the only event in its operation",
        ));
    };
    let listed = check_presentation(graph, operation, persona_document, device_document)?;
    admitted(roster, listed.master).map(Some)
}
