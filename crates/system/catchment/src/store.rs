use std::collections::BTreeMap;

use identity::PersonaId;
use muniment::{Backend, JsonSlots};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::catalog::{
    DomainId, MERE_RECORD_SCHEMA, MereId, MereRecord, RESERVOIR_INDEX_SCHEMA, RESERVOIR_INDEX_SLOT,
    ReservoirError,
};

pub mod homes;
use homes::{Additional, HomeAccess, HomeId};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ReservoirIndex<A> {
    pub(crate) schema: String,
    pub(crate) persona: PersonaId,
    pub(crate) meres: BTreeMap<DomainId, MereRecord>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    additional: BTreeMap<HomeId, Additional>,
    #[serde(default, skip_serializing_if = "default_access")]
    personal_access: HomeAccess,
    #[serde(default, skip_serializing_if = "homes::policy::Policy::empty")]
    personal_policy: homes::policy::Policy,
    #[serde(default = "BTreeMap::new", skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) access: BTreeMap<MereId, BTreeMap<String, MereApplicationAccess<A>>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MereApplicationAccess<A> {
    pub denied: bool,
    pub ambient: bool,
    pub recorded_at_ms: u64,
    pub author: A,
}

fn default_access(value: &HomeAccess) -> bool {
    value == &HomeAccess::default()
}

pub struct ReservoirStore<B, A> {
    slots: JsonSlots<B>,
    index: ReservoirIndex<A>,
}

impl<B: Backend, A: Clone + Serialize + DeserializeOwned> ReservoirStore<B, A> {
    pub async fn open(backend: B, persona: PersonaId) -> Result<Self, ReservoirError> {
        let slots = JsonSlots::new(backend);
        let index = match slots
            .load::<ReservoirIndex<A>>(RESERVOIR_INDEX_SLOT)
            .await?
        {
            None => ReservoirIndex {
                schema: RESERVOIR_INDEX_SCHEMA.to_string(),
                persona,
                meres: BTreeMap::new(),
                additional: BTreeMap::new(),
                personal_access: HomeAccess::default(),
                personal_policy: Default::default(),
                access: BTreeMap::new(),
            },
            Some(index) => {
                verify_index(&index, persona)?;
                index
            },
        };
        Ok(Self { slots, index })
    }

    pub fn persona(&self) -> PersonaId {
        self.index.persona
    }

    pub fn meres(&self) -> impl Iterator<Item = &MereRecord> {
        self.index.meres.values()
    }

    pub fn get(&self, domain: &DomainId) -> Option<&MereRecord> {
        self.index.meres.get(domain)
    }

    pub fn get_by_id(&self, id: MereId) -> Option<&MereRecord> {
        self.index.records().find(|record| record.id == id)
    }

    pub fn access(&self) -> impl Iterator<Item = (MereId, &str, &MereApplicationAccess<A>)> {
        self.index.access.iter().flat_map(|(mere, apps)| {
            apps.iter()
                .map(move |(app, access)| (*mere, app.as_str(), access))
        })
    }

    pub fn application_access(&self, mere: MereId, app: &str) -> Option<&MereApplicationAccess<A>> {
        self.index.access.get(&mere)?.get(app)
    }

    pub async fn set_application_access(
        &mut self,
        mere: MereId,
        app: String,
        access: MereApplicationAccess<A>,
    ) -> Result<(), ReservoirError> {
        if self.get_by_id(mere).is_none() || !valid_application(&app) {
            return Err(ReservoirError::Corrupt(
                "access decision names an unknown mere or invalid application".into(),
            ));
        }
        let mut candidate = self.index.clone();
        candidate
            .access
            .entry(mere)
            .or_default()
            .insert(app, access);
        self.slots.save(RESERVOIR_INDEX_SLOT, &candidate).await?;
        self.index = candidate;
        Ok(())
    }

    pub async fn ensure(
        &mut self,
        domain: DomainId,
        created_at_ms: u64,
    ) -> Result<(MereRecord, bool), ReservoirError> {
        self.ensure_with_vault(domain, created_at_ms, None).await
    }

    pub async fn ensure_with_vault(
        &mut self,
        domain: DomainId,
        created_at_ms: u64,
        vault: Option<uuid::Uuid>,
    ) -> Result<(MereRecord, bool), ReservoirError> {
        if let Some(existing) = self.index.meres.get(&domain) {
            if vault.is_some() && vault != existing.vault {
                return Err(ReservoirError::VaultMismatch(domain));
            }
            return Ok((existing.clone(), false));
        }
        let record = MereRecord {
            schema: MERE_RECORD_SCHEMA.to_string(),
            id: MereId::derive(self.index.persona, &domain),
            persona: self.index.persona,
            domain: domain.clone(),
            created_at_ms,
            vault,
        };
        self.index.meres.insert(domain.clone(), record.clone());
        if let Err(error) = self.slots.save(RESERVOIR_INDEX_SLOT, &self.index).await {
            self.index.meres.remove(&domain);
            return Err(error.into());
        }
        Ok((record, true))
    }
}

fn verify_index<A>(index: &ReservoirIndex<A>, persona: PersonaId) -> Result<(), ReservoirError> {
    if index.schema != RESERVOIR_INDEX_SCHEMA {
        return Err(ReservoirError::Corrupt(format!(
            "unknown schema {:?}",
            index.schema
        )));
    }
    if index.persona != persona {
        return Err(ReservoirError::PersonaMismatch {
            expected: persona,
            found: index.persona,
        });
    }
    for (domain, record) in &index.meres {
        if record.schema != MERE_RECORD_SCHEMA
            || &record.domain != domain
            || record.persona != persona
            || record.id != MereId::derive(persona, domain)
        {
            return Err(ReservoirError::Corrupt(format!(
                "the record for domain {domain} does not match its identity"
            )));
        }
    }
    index.verify_homes()?;
    for (mere, apps) in &index.access {
        if !index.records().any(|record| record.id == *mere)
            || apps.keys().any(|app| !valid_application(app))
        {
            return Err(ReservoirError::Corrupt(
                "access decisions name an unknown mere or invalid application".into(),
            ));
        }
    }
    Ok(())
}

fn valid_application(app: &str) -> bool {
    !app.is_empty()
        && app.len() <= 256
        && app == app.trim()
        && app == app.to_ascii_lowercase()
        && !app.chars().any(char::is_control)
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
