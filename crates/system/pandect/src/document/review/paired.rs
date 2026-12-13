// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Private resident review protocol. A review is never a document member.
use super::signed::{Actor, Audience, SignedApplication, SignedDecision};
use super::{
    Applied, BTreeMap, BTreeSet, Decision, Hash, Outcome, Part, Proposal, Review, Source, err,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const ROUTE: &str = "mere/document-checkpoints/review";
pub const SESSION: &str = "mere.document-review/v1";
pub const COMMAND: &str = "mere.document-review.command/v1";
pub const LIST_SCHEMA: &str = "mere.document-review.list/v1";
pub const WIRE_LIMIT: usize = 768 * 1024;

/// Full proposed draft and owned facets. The disk baseline and local path
/// remain the sole property of the original document owner.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DraftEdit {
    pub owner: Actor,
    pub source: Source,
    /// Absent means leave owned facets as they are. An explicit empty map
    /// asks to remove them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facets: Option<BTreeMap<String, Part>>,
}

/// One revocable origin-owner grant to propose a change to a particular
/// working revision. The published id is not bearer authority: the owner
/// matches every field and the petitioner's proof against its private grant.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GrantOffer {
    pub id: Uuid,
    pub audience: [u8; 32],
    pub owner: Actor,
    pub petitioner: [u8; 32],
    pub document: Uuid,
    pub revision: String,
}

impl GrantOffer {
    pub fn petition(
        &self,
        identity: &dyn identity::IdentityProvider,
        device: [u8; 32],
        source: Source,
        facets: Option<BTreeMap<String, Part>>,
    ) -> Result<Proposal, String> {
        if identity.master_public_key().to_bytes() != self.petitioner {
            return Err("the proposal grant belongs to another petitioner".into());
        }
        Proposal {
            id: Uuid::new_v4(),
            document: self.document,
            revision: self.revision.clone(),
            change: DraftEdit {
                owner: self.owner,
                source,
                facets,
            }
            .encode()?,
            petitioner: hex::encode(self.petitioner),
            proof: Vec::new(),
            grant: self.id.to_string(),
        }
        .sign(identity, Audience(self.audience), device)
    }
}

impl DraftEdit {
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.source.validate()?;
        pack(&(SESSION, self))
    }
}

impl Proposal {
    pub fn draft_edit(&self) -> Result<DraftEdit, String> {
        let (schema, edit): (String, DraftEdit) = unpack(&self.change)?;
        if schema != SESSION || edit.owner.device == [0; 32] {
            return Err("not a scoped draft edit".into());
        }
        edit.source.validate()?;
        Ok(edit)
    }
}

/// Local door calls. The resident observes its own paired author and never
/// accepts a caller-supplied approver or actor for a decision or receipt.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub enum Command {
    Hold(Box<Proposal>),
    Decide {
        proposal: Hash,
        heads: BTreeSet<String>,
        accept: bool,
    },
    Acknowledge(Applied),
}

/// Signed records live in an encrypted causal log separate from the document.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub enum Record {
    Hold(Box<Proposal>),
    Decide(SignedDecision),
    Applied(SignedApplication),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Listing {
    pub audience: [u8; 32],
    pub local: Actor,
    pub reviews: Vec<Review>,
}

#[derive(Clone, Default)]
pub struct Ledger(BTreeMap<String, Review>);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Fold {
    Applied,
    MissingParent,
}

impl Ledger {
    pub fn get(&self, digest: Hash) -> Option<&Review> {
        self.0.get(&digest.to_string())
    }

    pub fn listing(&self, audience: Audience, local: Actor) -> Listing {
        Listing {
            audience: audience.0,
            local,
            reviews: self.0.values().cloned().collect(),
        }
    }

    /// Called only for records from the private paired lane. A listed author
    /// proof identifies the actual signing device, and membership in this
    /// persona is a separate restriction from any graph or Moot membership.
    pub fn record(
        &mut self,
        audience: Audience,
        persona: [u8; 32],
        record: &Record,
        listed: impl Fn(Actor) -> bool,
    ) -> Result<Fold, String> {
        let personal_author = |actor: Actor| actor.principal == persona && listed(actor);
        match record {
            Record::Hold(proposal) => {
                let edit = proposal.draft_edit()?;
                if edit.owner.principal != persona {
                    return Err("the proposal belongs to another personal queue".into());
                }
                proposal.authenticate(audience)?;
                let review = Review::hold((**proposal).clone(), |_| true)?;
                self.0
                    .entry(proposal.digest()?.to_string())
                    .or_insert(review);
            },
            Record::Decide(signed) => {
                signed.authenticate(audience, personal_author)?;
                let decision = signed.decision();
                let Some(review) = self.0.get_mut(&decision.proposal.to_string()) else {
                    return Ok(Fold::MissingParent);
                };
                if decision
                    .parents
                    .iter()
                    .any(|parent| !review.decisions().any(|(id, _)| id == parent))
                {
                    return Ok(Fold::MissingParent);
                }
                review.record(decision.clone(), |_| true)?;
            },
            Record::Applied(signed) => {
                let owner = signed.authenticate(audience, personal_author)?;
                let applied = signed.receipt();
                let Some(review) = self.0.get_mut(&applied.proposal.to_string()) else {
                    return Ok(Fold::MissingParent);
                };
                if review.proposal().draft_edit()?.owner != owner {
                    return Err("only the owning device can acknowledge an edit".into());
                }
                if !review.decisions().any(|(id, _)| id == applied.decision) {
                    return Ok(Fold::MissingParent);
                }
                review.observe(applied.clone(), |_| true)?;
            },
        }
        Ok(Fold::Applied)
    }
}

/// Only the owner's accepted head can authorize a fresh application. A
/// receipt may still be reported against a historical accepting decision.
pub fn selected_decision(review: &Review, owner: Actor) -> Result<(&str, &Decision), String> {
    if review.proposal().draft_edit()?.owner != owner {
        return Err("the owning device must apply this draft".into());
    }
    if review.outcome() != Outcome::Accepted {
        return Err("the proposed draft is not resolved to acceptance".into());
    }
    let head = review
        .heads()
        .pop_first()
        .ok_or("accepted decision missing")?;
    review
        .decisions()
        .find(|(id, _)| *id == head)
        .ok_or_else(|| "accepted decision missing".into())
}

pub fn pack<T: Serialize>(value: &T) -> Result<Vec<u8>, String> {
    let bytes = eidetic::pack::to_canonical(value).map_err(err)?;
    if bytes.len() > WIRE_LIMIT {
        return Err("document review exceeds its wire limit".into());
    }
    Ok(bytes)
}

pub fn unpack<T: serde::de::DeserializeOwned + Serialize>(bytes: &[u8]) -> Result<T, String> {
    if bytes.len() > WIRE_LIMIT {
        return Err("document review exceeds its wire limit".into());
    }
    eidetic::pack::from_canonical(bytes).map_err(err)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::profile::schema;
    use identity::{Ed25519Keypair, IdentityProvider, InMemoryProvider};
    use uuid::Uuid;

    #[test]
    fn other_devices_decide_but_cannot_acknowledge_an_owner_edit() {
        let room = Audience([1; 32]);
        let persona = [2; 32];
        let proposer = InMemoryProvider::from_seed([3; 32]);
        let key = Ed25519Keypair::from_seed([4; 32]);
        let paired_key = Ed25519Keypair::from_seed([5; 32]);
        let owner = Actor {
            principal: persona,
            device: [6; 32],
            signing_key: key.public_key().to_bytes(),
        };
        let peer = Actor {
            principal: persona,
            device: [7; 32],
            signing_key: paired_key.public_key().to_bytes(),
        };
        let edit = DraftEdit {
            owner,
            source: Source::single(schema("text/markdown"), b"new draft".to_vec()),
            facets: None,
        };
        let proposal = Proposal {
            id: Uuid::new_v4(),
            document: Uuid::new_v4(),
            revision: "draft/1".into(),
            petitioner: hex::encode(proposer.master_public_key().to_bytes()),
            change: edit.encode().unwrap(),
            proof: Vec::new(),
            grant: "grant".into(),
        }
        .sign(&proposer, room, [8; 32])
        .unwrap();
        let digest = proposal.digest().unwrap();
        let listed = |actor| [owner, peer].contains(&actor);
        let mut ledger = Ledger::default();
        let signed = |receipt: Applied, actor: Actor, key: &Ed25519Keypair| {
            Record::Applied(
                SignedApplication::sign(receipt, actor, room, |bytes| {
                    Ok(key.sign(bytes).to_bytes())
                })
                .unwrap(),
            )
        };
        let empty = Review::hold(proposal.clone(), |p| p.authenticate(room).is_ok()).unwrap();
        let vote = Record::Decide(
            SignedDecision::sign(empty.plan_decision(true).unwrap(), peer, room, |bytes| {
                Ok(paired_key.sign(bytes).to_bytes())
            })
            .unwrap(),
        );
        assert_eq!(
            ledger.record(room, persona, &vote, listed).unwrap(),
            Fold::MissingParent
        );
        assert!(
            ledger
                .record(
                    room,
                    [9; 32],
                    &Record::Hold(Box::new(proposal.clone())),
                    listed
                )
                .is_err()
        );
        ledger
            .record(room, persona, &Record::Hold(Box::new(proposal)), listed)
            .unwrap();
        ledger.record(room, persona, &vote, listed).unwrap();
        let held = ledger.get(digest).unwrap();
        assert_eq!(held.outcome(), Outcome::Accepted);
        assert!(selected_decision(held, peer).is_err());
        let (decision, _) = selected_decision(held, owner).unwrap();
        let receipt = Applied {
            proposal: digest,
            decision: decision.to_owned(),
            operation: Hash::of(b"apply once"),
        };
        assert!(
            ledger
                .record(
                    room,
                    persona,
                    &signed(receipt.clone(), peer, &paired_key),
                    listed
                )
                .is_err()
        );
        let record = signed(receipt.clone(), owner, &key);
        ledger.record(room, persona, &record, listed).unwrap();
        ledger.record(room, persona, &record, listed).unwrap();
        assert_eq!(
            ledger.get(digest).unwrap().receipts().collect::<Vec<_>>(),
            [&receipt]
        );
    }
}
