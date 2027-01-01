//! The catalog distinguishes a person's chosen home from a physical domain
//! store. The original persona/domain IDs, paths and grants remain in use.
use super::{ReservoirIndex, ReservoirStore, valid_application};
use crate::{
    DomainId, MERE_RECORD_SCHEMA, MereId, MereRecord, RESERVOIR_INDEX_SLOT, ReservoirError,
};
use identity::PersonaId;
use muniment::Backend;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

pub(super) mod policy;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct HomeId(pub Uuid);

impl HomeId {
    pub fn personal(persona: PersonaId) -> Self {
        Self(Uuid::new_v5(persona.as_uuid(), b"reservoir/personal/v1"))
    }

    pub fn partition(self, persona: PersonaId, domain: &DomainId) -> MereId {
        let previous = MereId::derive(persona, domain);
        if self == Self::personal(persona) {
            previous
        } else {
            MereId(Uuid::new_v5(&self.0, previous.as_uuid().as_bytes()))
        }
    }
}

impl MereRecord {
    /// Only the default domain uses the legacy route. A named store can
    /// never alias a domain, because a DomainId cannot contain a slash.
    pub fn route_key(&self) -> String {
        if self.id == MereId::derive(self.persona, &self.domain) {
            self.domain.to_string()
        } else {
            format!("{}/{}", self.domain, self.id)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Replication {
    Local,
    Personal,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct HomeAccess {
    /// None is the admitted first-party default. Some(empty) is owner-only.
    pub named: Option<BTreeSet<String>>,
    pub denied: BTreeSet<String>,
}

impl HomeAccess {
    pub fn allows(&self, app: &str) -> bool {
        valid_application(app)
            && !self.denied.contains(app)
            && self.named.as_ref().is_none_or(|names| names.contains(app))
    }

    fn valid(&self) -> bool {
        self.named
            .iter()
            .flatten()
            .chain(&self.denied)
            .all(|app| valid_application(app))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Home {
    pub id: HomeId,
    pub name: String,
    pub replication: Replication,
    pub access: HomeAccess,
    #[serde(default, skip_serializing_if = "policy::Policy::empty")]
    policy: policy::Policy,
}

impl Home {
    fn personal(persona: PersonaId) -> Self {
        Self {
            id: HomeId::personal(persona),
            name: "Personal".into(),
            replication: Replication::Personal,
            access: HomeAccess::default(),
            policy: policy::Policy::default(),
        }
    }
    fn verify(&self) -> Result<(), ReservoirError> {
        self.policy.verify(&self.access)?;
        if self.id.0.is_nil()
            || self.name.trim() != self.name
            || self.name.is_empty()
            || self.name.len() > 256
            || self.name.chars().any(char::is_control)
            || !self.access.valid()
        {
            return Err(bad("invalid home name, identity or app policy"));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Additional {
    pub home: Home,
    pub records: BTreeMap<DomainId, MereRecord>,
}

fn bad(message: &str) -> ReservoirError {
    ReservoirError::Corrupt(message.to_string())
}

impl<A> ReservoirIndex<A> {
    pub(super) fn verify_homes(&self) -> Result<(), ReservoirError> {
        self.personal_policy.verify(&self.personal_access)?;
        if !self.personal_access.valid() {
            return Err(bad("invalid personal home policy"));
        }
        for (&id, extra) in &self.additional {
            extra.home.verify()?;
            if id != extra.home.id || id.0.get_version_num() != 4 {
                return Err(bad("invalid additional home identity"));
            }
            for (domain, record) in &extra.records {
                if record.schema != MERE_RECORD_SCHEMA
                    || &record.domain != domain
                    || record.persona != self.persona
                    || record.id != id.partition(self.persona, domain)
                {
                    return Err(bad("domain partition belongs to another home"));
                }
            }
        }
        Ok(())
    }
    pub(super) fn records(&self) -> impl Iterator<Item = &MereRecord> {
        self.meres
            .values()
            .chain(self.additional.values().flat_map(|a| a.records.values()))
    }
}

impl<B: Backend, A: Clone + Serialize + DeserializeOwned> ReservoirStore<B, A> {
    pub fn default_home(&self) -> HomeId {
        HomeId::personal(self.persona())
    }
    pub fn homes(&self) -> impl Iterator<Item = Home> + '_ {
        let mut home = Home::personal(self.persona());
        home.access = self.index.personal_access.clone();
        home.policy = self.index.personal_policy.clone();
        std::iter::once(home.normalized()).chain(
            self.index
                .additional
                .values()
                .map(|a| a.home.clone().normalized()),
        )
    }
    pub fn home(&self, id: HomeId) -> Option<Home> {
        if id == self.default_home() {
            self.homes().next()
        } else {
            self.index
                .additional
                .get(&id)
                .map(|a| a.home.clone().normalized())
        }
    }
    pub fn records_in(&self, id: HomeId) -> Option<&BTreeMap<DomainId, MereRecord>> {
        if id == self.default_home() {
            Some(&self.index.meres)
        } else {
            self.index.additional.get(&id).map(|a| &a.records)
        }
    }
    pub fn all_records(&self) -> impl Iterator<Item = &MereRecord> {
        self.index.records()
    }
    pub fn home_of(&self, id: MereId) -> Option<HomeId> {
        if self.meres().any(|r| r.id == id) {
            return Some(self.default_home());
        }
        self.index
            .additional
            .iter()
            .find_map(|(&home, a)| a.records.values().any(|r| r.id == id).then_some(home))
    }
    pub fn allows_record(&self, id: MereId, app: &str) -> bool {
        self.home_of(id)
            .and_then(|h| self.home(h))
            .is_some_and(|h| h.access.allows(app))
            && !self.application_access(id, app).is_some_and(|a| a.denied)
    }

    async fn publish(&mut self, candidate: ReservoirIndex<A>) -> Result<(), ReservoirError> {
        super::verify_index(&candidate, self.persona())?;
        self.slots.save(RESERVOIR_INDEX_SLOT, &candidate).await?;
        self.index = candidate;
        Ok(())
    }

    /// # Errors
    /// Refuse invalid names, policies or a failed durable write.
    pub async fn create_home(
        &mut self,
        name: String,
        access: HomeAccess,
    ) -> Result<Home, ReservoirError> {
        let home = Home {
            id: HomeId(Uuid::new_v4()),
            name,
            replication: Replication::Local,
            access,
            policy: Default::default(),
        }
        .normalized();
        self.insert_home(home.clone()).await?;
        Ok(home)
    }

    async fn insert_home(&mut self, home: Home) -> Result<(), ReservoirError> {
        if self.home(home.id).is_some() {
            return Err(bad("home already exists"));
        }
        let mut index = self.index.clone();
        index.additional.insert(
            home.id,
            Additional {
                home,
                records: BTreeMap::new(),
            },
        );
        self.publish(index).await
    }

    /// For a verified, admitted personal replica. Never change an existing
    /// policy or equate two homes by their names.
    /// # Errors
    /// Refuse a different persona, a local-only home or a conflicting policy.
    pub async fn accept_replica(
        &mut self,
        persona: PersonaId,
        home: Home,
    ) -> Result<(), ReservoirError> {
        if persona != self.persona() || home.replication != Replication::Personal {
            return Err(bad("replica is outside this personal mesh"));
        }
        if let Some(known) = self.home(home.id) {
            return if known == home {
                Ok(())
            } else {
                Err(bad("reconcile the home policy before linking"))
            };
        }
        self.insert_home(home).await
    }

    /// # Errors
    /// Refuse an unknown home or a stale owner preview.
    pub async fn configure_home(
        &mut self,
        expected: &Home,
        access: HomeAccess,
        replication: Replication,
    ) -> Result<(), ReservoirError> {
        if self.home(expected.id).as_ref() != Some(expected) {
            return Err(bad("home changed since review"));
        }
        if expected.id == self.default_home() && replication != expected.replication {
            return Err(bad("personal replication follows the persona"));
        }
        let mut home = expected.clone();
        if home.access != access || home.conflicted() {
            home.policy.choose(&access);
            home.access = access;
        }
        home.replication = replication;
        self.save_home(home).await
    }

    async fn save_home(&mut self, home: Home) -> Result<(), ReservoirError> {
        let mut index = self.index.clone();
        if home.id == self.default_home() {
            index.personal_access = home.access;
            index.personal_policy = home.policy;
        } else {
            let key = home.id;
            index
                .additional
                .get_mut(&key)
                .ok_or_else(|| bad("unknown home"))?
                .home = home;
        }
        self.publish(index).await
    }

    /// # Errors
    /// Refuse unknown homes, changed vault bindings and failed writes.
    pub async fn ensure_in(
        &mut self,
        home: HomeId,
        domain: DomainId,
        created_at_ms: u64,
        vault: Option<Uuid>,
    ) -> Result<(MereRecord, bool), ReservoirError> {
        if home == self.default_home() {
            return self.ensure_with_vault(domain, created_at_ms, vault).await;
        }
        let records = self.records_in(home).ok_or_else(|| bad("unknown home"))?;
        if let Some(existing) = records.get(&domain) {
            if vault.is_some() && vault != existing.vault {
                return Err(ReservoirError::VaultMismatch(domain));
            }
            return Ok((existing.clone(), false));
        }
        let record = MereRecord {
            schema: MERE_RECORD_SCHEMA.into(),
            id: home.partition(self.persona(), &domain),
            persona: self.persona(),
            domain: domain.clone(),
            created_at_ms,
            vault,
        };
        let mut index = self.index.clone();
        index
            .additional
            .get_mut(&home)
            .ok_or_else(|| bad("unknown home"))?
            .records
            .insert(domain, record.clone());
        self.publish(index).await?;
        Ok((record, true))
    }

    /// # Errors
    /// Load one owner's versioned link log; never address an unknown home.
    pub async fn load_links<T: DeserializeOwned>(
        &self,
        home: HomeId,
    ) -> Result<Option<T>, ReservoirError> {
        if self.home(home).is_none() {
            return Err(bad("unknown home"));
        }
        Ok(self
            .slots
            .load(&format!("reservoir/links/v1/{}", home.0))
            .await?)
    }

    /// # Errors
    /// The resident serializes this write independently of domain history.
    pub async fn save_links<T: Serialize>(
        &mut self,
        home: HomeId,
        links: &T,
    ) -> Result<(), ReservoirError> {
        if self.home(home).is_none() {
            return Err(bad("unknown home"));
        }
        self.slots
            .save(&format!("reservoir/links/v1/{}", home.0), links)
            .await?;
        Ok(())
    }
}
