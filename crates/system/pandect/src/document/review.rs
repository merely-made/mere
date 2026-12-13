// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Personal review is upstream of the mutation gate. These records never
//! enter a document member. Replicate via the personal journal, authenticating
//! the enclosing operations before feeding them to the fold.
use super::*;
use std::collections::BTreeSet;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Proposal {
    pub id: Uuid,
    pub document: Uuid,
    pub revision: String,
    pub change: Vec<u8>,
    pub petitioner: String,
    pub proof: Vec<u8>,
    pub grant: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Decision {
    pub proposal: Hash,
    pub approver: String,
    pub signer: String,
    pub accept: bool,
    pub parents: BTreeSet<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Applied {
    pub proposal: Hash,
    pub decision: String,
    pub operation: Hash,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Review {
    proposal: Proposal,
    decisions: BTreeMap<String, Decision>,
    receipts: BTreeMap<String, Applied>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    Pending,
    Accepted,
    Refused,
    Conflict,
}

impl Proposal {
    pub fn digest(&self) -> Result<Hash, String> {
        Ok(Hash::of(
            &eidetic::pack::to_canonical(&("mere.review/v1", self)).map_err(err)?,
        ))
    }
}

impl Review {
    pub fn hold(
        proposal: Proposal,
        authenticate: impl FnOnce(&Proposal) -> bool,
    ) -> Result<Self, String> {
        if proposal.proof.is_empty()
            || proposal.change.is_empty()
            || proposal.revision.is_empty()
            || proposal.petitioner.is_empty()
            || proposal.grant.is_empty()
            || !authenticate(&proposal)
        {
            return Err("unverified proposal".into());
        }
        Ok(Self {
            proposal,
            decisions: BTreeMap::new(),
            receipts: BTreeMap::new(),
        })
    }
    pub fn proposal(&self) -> &Proposal {
        &self.proposal
    }
    pub fn receipts(&self) -> impl Iterator<Item = &Applied> {
        self.receipts.values()
    }
    pub fn heads(&self) -> BTreeSet<String> {
        let mut heads: BTreeSet<_> = self.decisions.keys().cloned().collect();
        for parent in self.decisions.values().flat_map(|d| d.parents.iter()) {
            heads.remove(parent);
        }
        heads
    }
    pub fn outcome(&self) -> Outcome {
        let mut result = Outcome::Pending;
        for head in self.heads() {
            let vote = if self.decisions[&head].accept {
                Outcome::Accepted
            } else {
                Outcome::Refused
            };
            if result != Outcome::Pending && result != vote {
                return Outcome::Conflict;
            }
            result = vote;
        }
        result
    }
    /// Parents must already be admitted. Replay in causal order, not wall time.
    pub fn record(
        &mut self,
        d: Decision,
        verify: impl FnOnce(&Decision) -> bool,
    ) -> Result<String, String> {
        if d.approver.is_empty()
            || d.signer.is_empty()
            || d.proposal != self.proposal.digest()?
            || d.parents.iter().any(|p| !self.decisions.contains_key(p))
            || !verify(&d)
        {
            return Err("unverified, mismatched or causally incomplete review decision".into());
        }
        let key = Hash::of(&eidetic::pack::to_canonical(&("mere.decision/v1", &d)).map_err(err)?)
            .to_hex();
        self.decisions.insert(key.clone(), d);
        Ok(key)
    }
    pub fn observe(
        &mut self,
        a: Applied,
        verify: impl FnOnce(&Applied) -> bool,
    ) -> Result<(), String> {
        if a.proposal != self.proposal.digest()?
            || !self.decisions.get(&a.decision).is_some_and(|d| d.accept)
            || !verify(&a)
            || self.receipts.values().any(|r| r.operation != a.operation)
        {
            return Err("conflicting or unauthenticated receipt".into());
        }
        self.receipts.insert(a.decision.clone(), a);
        Ok(())
    }
    /// The owner gate rechecks the grant, proposer proof and expected revision
    /// atomically with committing, deduplicating by proposal digest even across
    /// a lost acknowledgement. An existing applied receipt survives reconciliation.
    pub fn admit(&mut self, gate: &mut impl MutationGate) -> Result<Hash, String> {
        if self.outcome() != Outcome::Accepted {
            return Err("review is not resolved to acceptance".into());
        }
        if let Some(a) = self.receipts.values().next() {
            return Ok(a.operation);
        }
        let decision = self.heads().pop_first().ok_or("missing decision")?;
        let proposal = self.proposal.digest()?;
        let operation = gate.commit_once(proposal, &self.proposal, &self.decisions[&decision])?;
        self.observe(
            Applied {
                proposal,
                decision,
                operation,
            },
            |_| true,
        )?;
        Ok(operation)
    }
}

pub trait MutationGate {
    fn commit_once(
        &mut self,
        key: Hash,
        proposal: &Proposal,
        decision: &Decision,
    ) -> Result<Hash, String>;
}

/// Merge authenticated personal journal disclosures, preserving the original
/// decisions as parents even when the heads agree. This fold must run after
/// personal-custody envelope authentication, before gate submission.
impl Review {
    pub fn merge(
        &mut self,
        remote: &Self,
        verify_decision: impl Fn(&Decision) -> bool,
        verify_application: impl Fn(&Applied) -> bool,
    ) -> Result<(), String> {
        if remote.proposal != self.proposal {
            return Err("conflicting proposal".into());
        }
        let mut merged = self.clone();
        let mut waiting = remote.decisions.clone();
        while !waiting.is_empty() {
            let ready: Vec<_> = waiting
                .iter()
                .filter(|(_, d)| d.parents.iter().all(|p| merged.decisions.contains_key(p)))
                .map(|(id, _)| id.clone())
                .collect();
            if ready.is_empty() {
                return Err("incomplete or cyclic decision history".into());
            }
            for id in ready {
                let d = waiting.remove(&id).ok_or("missing decision")?;
                if merged.record(d, &verify_decision)? != id {
                    return Err("changed decision identity".into());
                }
            }
        }
        for (id, receipt) in &remote.receipts {
            if id != &receipt.decision {
                return Err("invalid receipt key".into());
            }
            merged.observe(receipt.clone(), &verify_application)?;
        }
        *self = merged;
        Ok(())
    }
}

/// Only the personal replica carries this queue. A recipient verifies the
/// original proposer, signer, decisions and receipts, not the sender's fold.
pub struct PersonalQueue<'a> {
    pub store: &'a dyn eidetic::Store,
    pub sealer: catchment::SharedSealer,
    pub persona: [u8; 32],
}
impl PersonalQueue<'_> {
    fn prefix(&self) -> String {
        format!("review/v1/{}/", Hash::of(&self.persona).to_hex())
    }
    fn key(&self, id: Uuid) -> String {
        format!("{}{id}", self.prefix())
    }
    pub async fn list(&self) -> Result<Vec<Uuid>, String> {
        let prefix = self.prefix();
        self.store
            .list(&prefix)
            .await
            .map_err(err)?
            .iter()
            .map(|k| {
                k.strip_prefix(&prefix)
                    .ok_or("invalid proposal key")?
                    .parse()
                    .map_err(err)
            })
            .collect()
    }
    pub async fn load(&self, id: Uuid) -> Result<Option<Review>, String> {
        let k = self.key(id);
        let Some(sealed) = self.store.get(&k).await.map_err(err)? else {
            return Ok(None);
        };
        let body = catchment::sealed::ValueCodec::chunked(self.sealer.clone())
            .unseal(&k, &sealed)
            .map_err(err)?;
        let record: Review = eidetic::pack::from_canonical(&body).map_err(err)?;
        if record.proposal.id != id {
            return Err("mismatched proposal".into());
        }
        Ok(Some(record))
    }
    /// Under the single personal writer. Does not submit a proposal to the
    /// mutation gate. A failed verification leaves the existing queue intact.
    pub async fn receive(
        &mut self,
        record: &Review,
        verify_proof: impl FnOnce(&Proposal) -> bool,
        verify_decision: impl Fn(&Decision) -> bool,
        verify_application: impl Fn(&Applied) -> bool,
    ) -> Result<Review, String> {
        let id = record.proposal.id;
        let new = Review::hold(record.proposal.clone(), verify_proof)?;
        let mut current = self.load(id).await?.unwrap_or(new);
        current.merge(record, verify_decision, verify_application)?;
        let k = self.key(id);
        let body = eidetic::pack::to_canonical(&current).map_err(err)?;
        let sealed = catchment::sealed::ValueCodec::chunked(self.sealer.clone())
            .seal(&k, &body)
            .map_err(err)?;
        self.store.put(&k, &sealed).await.map_err(err)?;
        Ok(current)
    }
}
