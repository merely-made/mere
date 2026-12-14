// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::document::review::{MutationGate, Outcome, Review};
use eidetic::Hash;
use identity::{Ed25519Keypair, InMemoryProvider};
use uuid::Uuid;

const QUEUE: Audience = Audience([1; 32]);
const OTHER_QUEUE: Audience = Audience([2; 32]);

fn proposal(signer: &InMemoryProvider) -> Proposal {
    Proposal {
        id: Uuid::new_v4(),
        document: Uuid::new_v4(),
        revision: "source/2".into(),
        change: b"replace the highlighted words".to_vec(),
        petitioner: hex::encode(signer.master_public_key().to_bytes()),
        proof: Vec::new(),
        grant: "the annotated passage".into(),
    }
}

#[test]
fn petitioner_signature_covers_the_request_and_audience() {
    let proposer = InMemoryProvider::from_seed([3; 32]);
    let reviewer = InMemoryProvider::from_seed([4; 32]);
    let unsigned = proposal(&proposer);
    assert!(unsigned.clone().sign(&reviewer, QUEUE, [8; 32]).is_err());
    let signed = unsigned.sign(&proposer, QUEUE, [7; 32]).unwrap();
    assert_eq!(
        signed.authenticate(QUEUE).unwrap().principal,
        proposer.master_public_key().to_bytes()
    );
    assert!(signed.authenticate(OTHER_QUEUE).is_err());
    assert!(signed.clone().sign(&proposer, QUEUE, [7; 32]).is_err());
    for change in [
        Proposal {
            revision: "source/3".into(),
            ..signed.clone()
        },
        Proposal {
            id: Uuid::new_v4(),
            ..signed.clone()
        },
        Proposal {
            document: Uuid::new_v4(),
            ..signed.clone()
        },
        Proposal {
            change: b"change a different passage".to_vec(),
            ..signed.clone()
        },
        Proposal {
            grant: "another grant".into(),
            ..signed.clone()
        },
        Proposal {
            petitioner: hex::encode(reviewer.master_public_key().to_bytes()),
            ..signed.clone()
        },
    ] {
        assert!(change.authenticate(QUEUE).is_err());
    }
    let mut extra = signed;
    extra.proof.push(0);
    assert!(extra.authenticate(QUEUE).is_err());
}

#[test]
fn signed_conflict_requires_reconciliation_and_preserves_a_committed_receipt() {
    let proposer = InMemoryProvider::from_seed([3; 32]);
    let owner = InMemoryProvider::from_seed([4; 32]);
    let signed = proposal(&proposer).sign(&proposer, QUEUE, [7; 32]).unwrap();
    let empty = Review::hold(signed, |p| p.authenticate(QUEUE).is_ok()).unwrap();
    let principal = owner.master_public_key().to_bytes();
    let left_key = Ed25519Keypair::from_seed([8; 32]);
    let right_key = Ed25519Keypair::from_seed([9; 32]);
    let left_device = Actor {
        principal,
        device: [8; 32],
        signing_key: left_key.public_key().to_bytes(),
    };
    let right_device = Actor {
        principal,
        device: [9; 32],
        signing_key: right_key.public_key().to_bytes(),
    };
    let sign_left = |bytes: &[u8]| Ok(left_key.sign(bytes).to_bytes());
    let sign_right = |bytes: &[u8]| Ok(right_key.sign(bytes).to_bytes());
    let admitted = |actor| [left_device, right_device].contains(&actor);
    let accept = SignedDecision::sign(
        empty.plan_decision(true).unwrap(),
        left_device,
        QUEUE,
        sign_left,
    )
    .unwrap();
    let vote = |draft| SignedDecision::sign(draft, right_device, QUEUE, sign_right).unwrap();
    let refuse = vote(empty.plan_decision(false).unwrap());
    let mut forged = accept.clone();
    forged.decision.accept = false;
    assert!(forged.authenticate(QUEUE, admitted).is_err());
    assert!(accept.authenticate(OTHER_QUEUE, admitted).is_err());
    // Even the same principal's other device cannot name this device and
    // sign in its own custody to impersonate it.
    let borrowed = Actor {
        signing_key: right_device.signing_key,
        ..left_device
    };
    let forged = SignedDecision::sign(
        empty.plan_decision(true).unwrap(),
        borrowed,
        QUEUE,
        sign_right,
    )
    .unwrap();
    assert!(forged.authenticate(QUEUE, admitted).is_err());
    let add = |review: &mut Review, signed: &SignedDecision| {
        let actor = signed.authenticate(QUEUE, admitted).unwrap();
        review.record(signed.decision().clone(), |_| actor.principal == principal)
    };
    let receipt = Applied {
        proposal: empty.proposal().digest().unwrap(),
        decision: accept.decision().digest().unwrap(),
        operation: Hash::of(b"committed edit"),
    };
    let application =
        SignedApplication::sign(receipt.clone(), left_device, QUEUE, sign_left).unwrap();
    assert!(application.authenticate(OTHER_QUEUE, admitted).is_err());
    let impostor = SignedApplication::sign(receipt, right_device, QUEUE, sign_right).unwrap();
    let receive = |review: &mut Review, application: &SignedApplication| {
        let actor = application.authenticate(QUEUE, admitted).unwrap();
        review.observe(application.receipt().clone(), |_| actor == left_device)
    };

    let mut left = empty.clone();
    let accepting = add(&mut left, &accept).unwrap();
    assert!(left.plan_decision(false).is_err());
    assert!(receive(&mut left, &impostor).is_err());
    receive(&mut left, &application).unwrap();
    add(&mut left, &refuse).unwrap();
    let mut right = empty;
    add(&mut right, &refuse).unwrap();
    assert!(receive(&mut right, &application).is_err());
    add(&mut right, &accept).unwrap();
    receive(&mut right, &application).unwrap();
    assert_eq!(left, right);
    assert_eq!(left.outcome(), Outcome::Conflict);
    assert_eq!(left.receipts().count(), 1);

    let reconciliation = left.plan_decision(false).unwrap();
    assert_eq!(reconciliation.parents.len(), 2);
    let mut partial = reconciliation.clone();
    partial.parents.retain(|parent| parent == &accepting);
    assert!(add(&mut left, &vote(partial)).is_err());
    let resolution = vote(reconciliation);
    add(&mut left, &resolution).unwrap();
    add(&mut right, &resolution).unwrap();
    assert_eq!(left, right);
    assert_eq!(left.outcome(), Outcome::Refused);
    assert_eq!(left.decisions().count(), 3);
    assert_eq!(left.receipts().count(), 1);
}

#[test]
fn a_lost_acknowledgement_still_surfaces_the_receipt_after_a_conflict() {
    struct Owner {
        petitioner: [u8; 32],
        live_revision: String,
        authorized: bool,
        writes: usize,
        durable: Option<Applied>,
    }
    impl MutationGate for Owner {
        fn applied(&mut self, key: Hash, _: &Proposal) -> Result<Option<Applied>, String> {
            Ok(self
                .durable
                .clone()
                .filter(|receipt| receipt.proposal == key))
        }

        fn commit_once(
            &mut self,
            key: Hash,
            proposal: &Proposal,
            decision: &Decision,
        ) -> Result<Applied, String> {
            if let Some(receipt) = self.applied(key, proposal)? {
                return Ok(receipt);
            }
            if !self.authorized
                || proposal.revision != self.live_revision
                || proposal.authenticate(QUEUE)?.principal != self.petitioner
            {
                return Err("proposal is stale or its grant is no longer authorized".into());
            }
            self.writes += 1;
            self.live_revision = "source/3".into();
            self.durable = Some(Applied {
                proposal: key,
                decision: decision.digest()?,
                operation: Hash::of(b"committed by the origin"),
            });
            Err("test interruption after durable commit".into())
        }
    }

    let proposer = InMemoryProvider::from_seed([3; 32]);
    let proposal = proposal(&proposer).sign(&proposer, QUEUE, [7; 32]).unwrap();
    let mut owner = Owner {
        petitioner: proposer.master_public_key().to_bytes(),
        live_revision: "source/4".into(),
        authorized: true,
        writes: 0,
        durable: None,
    };
    let mut left = Review::hold(proposal, |p| p.authenticate(QUEUE).is_ok()).unwrap();
    let mut right = left.clone();
    let signer = Ed25519Keypair::from_seed([6; 32]);
    let actor = Actor {
        principal: [5; 32],
        device: [8; 32],
        signing_key: signer.public_key().to_bytes(),
    };
    let enter = |queue: &mut Review, vote| {
        let planned = queue.plan_decision(vote).unwrap();
        let signed = SignedDecision::sign(planned, actor, QUEUE, |message| {
            Ok(signer.sign(message).to_bytes())
        })
        .unwrap();
        queue
            .record(signed.decision().clone(), |_| {
                signed.authenticate(QUEUE, |listed| listed == actor).is_ok()
            })
            .unwrap();
        signed
    };
    enter(&mut left, true);
    assert!(left.admit(&mut owner).is_err());
    owner.live_revision = "source/2".into();
    owner.authorized = false;
    assert!(left.admit(&mut owner).is_err());
    assert_eq!(owner.writes, 0);
    owner.authorized = true;
    assert!(left.admit(&mut owner).is_err());
    assert_eq!(owner.writes, 1);
    assert_eq!(left.receipts().count(), 0);

    let refusal = enter(&mut right, false);
    left.record(refusal.decision().clone(), |_| {
        refusal
            .authenticate(QUEUE, |listed| listed == actor)
            .is_ok()
    })
    .unwrap();
    assert_eq!(left.outcome(), Outcome::Conflict);
    assert_eq!(
        left.admit(&mut owner).unwrap(),
        Hash::of(b"committed by the origin")
    );
    assert_eq!(
        left.admit(&mut owner).unwrap(),
        Hash::of(b"committed by the origin")
    );
    assert_eq!(owner.writes, 1);
    assert_eq!(left.receipts().count(), 1);
    assert_eq!(left.outcome(), Outcome::Conflict);
}
