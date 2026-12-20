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

pub const PERSONAL_GRAPH_LABEL_PREFIX: &str = "graph-";

const DEVICE_LABEL_CONTEXT: &str = "mere.personal-graph.device-label.v1";

pub const MAX_PRESENTED_TEXT_BYTES: usize = 256 * 1024;

pub(super) type Openings = BTreeMap<[u8; 32], Result<[u8; 32], Reject>>;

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
