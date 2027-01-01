//! An observed-remove multi-value register. Only an explicit owner
//! decision supersedes observed choices. Merely receiving two choices
//! keeps both; an old snapshot cannot resurrect a retired grant.
use super::*;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::store) struct Policy {
    choices: BTreeMap<Uuid, HomeAccess>,
    retired: BTreeSet<Uuid>,
}

impl Policy {
    pub(in crate::store) fn empty(&self) -> bool {
        self.choices.is_empty() && self.retired.is_empty()
    }

    fn effective(&self) -> HomeAccess {
        let mut policy = HomeAccess::default();
        for access in self.choices.values() {
            policy.denied.extend(access.denied.iter().cloned());
            if let Some(allowed) = &access.named {
                match &mut policy.named {
                    None => policy.named = Some(allowed.clone()),
                    Some(current) => current.retain(|app| allowed.contains(app)),
                }
            }
        }
        policy
    }

    pub(super) fn verify(&self, access: &HomeAccess) -> Result<(), ReservoirError> {
        if self.empty() {
            return Ok(());
        }
        if self.choices.is_empty()
            || self.retired.iter().any(Uuid::is_nil)
            || self
                .choices
                .iter()
                .any(|(id, p)| id.is_nil() || self.retired.contains(id) || !p.valid())
            || &self.effective() != access
        {
            return Err(bad("invalid home access decisions"));
        }
        Ok(())
    }

    pub(super) fn choose(&mut self, access: &HomeAccess) {
        self.retired
            .extend(std::mem::take(&mut self.choices).into_keys());
        self.choices.insert(Uuid::new_v4(), access.clone());
    }

    fn merge(&mut self, other: &Self) -> Result<(), ReservoirError> {
        self.retired.extend(&other.retired);
        for (id, access) in &other.choices {
            if let Some(previous) = self.choices.insert(*id, access.clone())
                && previous != *access
            {
                return Err(bad("conflicting home decision identity"));
            }
        }
        self.choices.retain(|id, _| !self.retired.contains(id));
        if self.choices.is_empty() && !self.retired.is_empty() {
            return Err(bad("cyclic home decisions"));
        }
        Ok(())
    }
}

impl Home {
    /// Before access had revisions, an explicit restriction was still
    /// authoritative. Give the same prior setting the same identity.
    pub(super) fn normalized(mut self) -> Self {
        if self.policy.empty() && self.access != HomeAccess::default() {
            let value = serde_json::to_vec(&self.access).expect("serializable app names");
            self.policy
                .choices
                .insert(Uuid::new_v5(&self.id.0, &value), self.access.clone());
        }
        self
    }

    pub fn conflicted(&self) -> bool {
        self.policy.choices.values().any(|a| a != &self.access)
    }

    pub fn access_choices(&self) -> impl Iterator<Item = &HomeAccess> {
        self.policy.choices.values()
    }
}

impl<B: Backend, A: Clone + Serialize + DeserializeOwned> ReservoirStore<B, A> {
    /// Import only from the authenticated personal mesh. Concurrent settings
    /// combine restrictively; a received snapshot never resolves the conflict.
    ///
    /// # Errors
    /// Reject another persona, an unreplicated home, inconsistent history
    /// or a failed durable write.
    pub async fn merge_replica(
        &mut self,
        persona: PersonaId,
        home: Home,
    ) -> Result<bool, ReservoirError> {
        home.verify()?;
        if persona != self.persona() || home.replication != Replication::Personal {
            return Err(bad("replica is outside this personal mesh"));
        }
        let incoming = home.normalized();
        let Some(mut local) = self.home(incoming.id) else {
            self.accept_replica(persona, incoming).await?;
            return Ok(true);
        };
        if local.name != incoming.name || local.replication != Replication::Personal {
            return Err(bad("different or local-only Mere"));
        }
        let original = local.clone();
        local.policy.merge(&incoming.policy)?;
        local.access = local.policy.effective();
        if local == original {
            return Ok(false);
        }
        self.save_home(local).await?;
        Ok(true)
    }
}
