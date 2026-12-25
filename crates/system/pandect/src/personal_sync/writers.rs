use std::collections::{BTreeMap, BTreeSet};

use insigne::document::Role;
use insigne::document::directory::{Directory, Listed};
use muniment::Backend;
use p2panda_core::{Operation, Topic, VerifyingKey};
use p2panda_store::topics::TopicStore;
use stickleback::MunimentStore;

use super::listed::{check_presentation, personal_graph_device_label, presented};
use super::permits::{GraphPermits, given};
use super::{
    PersonalEncryption, PersonalGraphError, PersonalGraphExt, PersonalGraphRecord, from_operation,
};

#[derive(Clone, Debug, Default)]
pub struct GraphWriters {
    label: String,
    documents: Directory,
    named: BTreeMap<[u8; 32], BTreeSet<[u8; 32]>>,
    persona_texts: BTreeSet<String>,
    device_texts: BTreeSet<String>,
    permits: GraphPermits,
}

impl GraphWriters {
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

    pub fn master_of(&self, author: &[u8; 32]) -> Option<[u8; 32]> {
        self.listed(author).map(|listed| *listed.master())
    }

    pub fn is_listed(&self, author: &[u8; 32]) -> bool {
        self.listed(author).is_some()
    }

    pub fn carrier_of(&self, author: &[u8; 32]) -> Option<[u8; 32]> {
        self.listed(author)?.key(Role::Carrier).copied()
    }

    /// The listed machines of one persona, by the keys they write with.
    pub fn authors_of<'a>(&'a self, master: &'a [u8; 32]) -> impl Iterator<Item = [u8; 32]> + 'a {
        let authors = self.named.keys().copied();
        authors.filter(move |author| self.master_of(author) == Some(*master))
    }

    pub fn author_of_carrier(&self, carrier: &[u8; 32]) -> Option<[u8; 32]> {
        let listed = self.documents.carrier(carrier).ok()?;
        if listed.label() != self.label {
            return None;
        }
        let author = *listed.key(Role::Author)?;
        (self.carrier_of(&author) == Some(*carrier)).then_some(author)
    }

    pub fn permits(&self) -> &GraphPermits {
        &self.permits
    }

    pub fn documents(&self) -> &Directory {
        &self.documents
    }

    pub fn persona_texts(&self) -> impl Iterator<Item = &str> + '_ {
        self.persona_texts.iter().map(String::as_str)
    }

    pub fn device_texts(&self) -> impl Iterator<Item = &str> + '_ {
        self.device_texts.iter().map(String::as_str)
    }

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

pub async fn graph_writers<B: Backend + Clone + Send + Sync + 'static>(
    store: &MunimentStore<B, PersonalGraphExt>,
    graph: [u8; 32],
) -> Result<GraphWriters, PersonalGraphError> {
    let by_author: BTreeMap<VerifyingKey, Vec<u64>> =
        TopicStore::<Topic, VerifyingKey, u64>::resolve(store, &Topic::from(graph)).await?;
    let (mut presentations, mut permits) = (Vec::new(), BTreeSet::new());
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
                permits.extend(given(&record).map(<[u8]>::to_vec));
                if presented(&record).is_some() {
                    presentations.push((operation, record));
                }
            }
        }
    }
    let operations = presentations.iter().map(|(operation, record)| (operation, record));
    let mut writers = GraphWriters::from_presentations(graph, operations);
    writers.permits = GraphPermits::read(permits);
    Ok(writers)
}
