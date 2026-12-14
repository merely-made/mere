// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Signatures identify who asserted each review record. They do not certify
//! a grant, a paired device, or that a claimed owner has committed an edit.
use super::{Applied, Decision, Proposal, err};
use identity::{Ed25519PublicKey, Ed25519Signature, IdentityProvider};
use insigne::DerivedKeyAttestation;
use serde::{Deserialize, Serialize};

const PROOF_VERSION: &str = "mere.document-review-proof/v1";
/// Custody authorizes attestation and signatures for this prefix, not key release.
pub const CUSTODY_SALT_PREFIX: &str = "mere/document-review/v1/";
const MAX_PROPOSER_PROOF_BYTES: usize = 4096;

/// Exact audience of the personal queue, e.g. the resident's personal sync
/// graph. This value never addresses a document or an editable resource.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Audience(pub [u8; 32]);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Actor {
    pub principal: [u8; 32],
    /// The claimed device, covered by the signature. The paired lane still
    /// has to check that this key and principal may speak for the device.
    pub device: [u8; 32],
    pub signing_key: [u8; 32],
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Evidence {
    device: [u8; 32],
    attestation: DerivedKeyAttestation,
    #[serde(with = "serde_bytes")]
    signature: Vec<u8>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DeviceEvidence {
    actor: Actor,
    #[serde(with = "serde_bytes")]
    signature: Vec<u8>,
}

impl Audience {
    fn salt(self, device: [u8; 32]) -> Vec<u8> {
        format!(
            "{CUSTODY_SALT_PREFIX}{}/{}",
            hex::encode(self.0),
            hex::encode(device)
        )
        .into_bytes()
    }

    fn message<T: Serialize>(
        self,
        device: [u8; 32],
        kind: &str,
        statement: T,
    ) -> Result<Vec<u8>, String> {
        eidetic::pack::to_canonical(&(PROOF_VERSION, self.0, device, kind, statement)).map_err(err)
    }
}

impl Evidence {
    fn sign<T: Serialize>(
        identity: &dyn IdentityProvider,
        audience: Audience,
        device: [u8; 32],
        kind: &str,
        statement: T,
    ) -> Result<Self, String> {
        let salt = audience.salt(device);
        let message = audience.message(device, kind, statement)?;
        let attestation = identity.attest_derived_key(&salt).map_err(err)?;
        let (key, signature) = identity.sign_derived(&salt, &message).map_err(err)?;
        if key != *attestation.derived()
            || identity.master_public_key().to_bytes() != *attestation.master()
        {
            return Err("review signing custody changed".into());
        }
        Ok(Self {
            device,
            attestation,
            signature: signature.to_vec(),
        })
    }

    fn verify<T: Serialize>(
        &self,
        audience: Audience,
        kind: &str,
        statement: T,
    ) -> Result<Actor, String> {
        if self.device == [0; 32] {
            return Err("review proof has no device".into());
        }
        let checked = self
            .attestation
            .check(&audience.salt(self.device))
            .map_err(err)?;
        let message = audience.message(self.device, kind, statement)?;
        check_signature(checked.derived(), &self.signature, &message)?;
        Ok(Actor {
            principal: *checked.master(),
            device: self.device,
            signing_key: *checked.derived(),
        })
    }
}

fn check_signature(key: &[u8; 32], signature: &[u8], message: &[u8]) -> Result<(), String> {
    let key = Ed25519PublicKey::from_bytes(key).map_err(err)?;
    let signature = <[u8; 64]>::try_from(signature).map_err(err)?;
    if !key.verify(message, &Ed25519Signature::from_bytes(&signature)) {
        return Err("review signature does not verify".into());
    }
    Ok(())
}

impl DeviceEvidence {
    fn sign<T: Serialize>(
        actor: Actor,
        audience: Audience,
        kind: &str,
        statement: T,
        sign: impl FnOnce(&[u8]) -> Result<[u8; 64], String>,
    ) -> Result<Self, String> {
        let message = audience.message(actor.device, kind, (actor, statement))?;
        let signature = sign(&message)?.to_vec();
        check_signature(&actor.signing_key, &signature, &message)?;
        Ok(Self { actor, signature })
    }

    fn verify<T: Serialize>(
        &self,
        audience: Audience,
        kind: &str,
        statement: T,
        admitted_device: impl FnOnce(Actor) -> bool,
    ) -> Result<Actor, String> {
        let actor = self.actor;
        if actor.device == [0; 32] || !admitted_device(actor) {
            return Err("review signer is not the listed device author".into());
        }
        let message = audience.message(actor.device, kind, (actor, statement))?;
        check_signature(&actor.signing_key, &self.signature, &message)?;
        Ok(actor)
    }
}

impl Proposal {
    fn statement(&self) -> impl Serialize + '_ {
        (
            self.id,
            self.document,
            &self.revision,
            serde_bytes::Bytes::new(&self.change),
            &self.petitioner,
            &self.grant,
        )
    }

    /// Attach the original petitioner's evidence, without granting the request.
    pub fn sign(
        mut self,
        identity: &dyn IdentityProvider,
        audience: Audience,
        device: [u8; 32],
    ) -> Result<Self, String> {
        if !self.proof.is_empty()
            || self.petitioner != hex::encode(identity.master_public_key().to_bytes())
        {
            return Err("only the original petitioner can sign an unsigned proposal".into());
        }
        let proof = Evidence::sign(identity, audience, device, "proposal", self.statement())?;
        self.proof = eidetic::pack::to_canonical(&proof).map_err(err)?;
        self.authenticate(audience)?;
        Ok(self)
    }

    pub fn authenticate(&self, audience: Audience) -> Result<Actor, String> {
        if self.proof.len() > MAX_PROPOSER_PROOF_BYTES {
            return Err("petitioner proof exceeds its wire limit".into());
        }
        let proof: Evidence = eidetic::pack::from_canonical(&self.proof).map_err(err)?;
        let actor = proof.verify(audience, "proposal", self.statement())?;
        if self.petitioner != hex::encode(actor.principal) {
            return Err("signature is not from the petitioner".into());
        }
        Ok(actor)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignedDecision {
    decision: Decision,
    proof: DeviceEvidence,
}

impl SignedDecision {
    pub fn sign(
        mut decision: Decision,
        actor: Actor,
        audience: Audience,
        sign: impl FnOnce(&[u8]) -> Result<[u8; 64], String>,
    ) -> Result<Self, String> {
        decision.approver = hex::encode(actor.principal);
        decision.signer = hex::encode(actor.device);
        let proof = DeviceEvidence::sign(actor, audience, "decision", &decision, sign)?;
        Ok(Self { decision, proof })
    }

    pub fn decision(&self) -> &Decision {
        &self.decision
    }

    pub fn authenticate(
        &self,
        audience: Audience,
        admitted_device: impl FnOnce(Actor) -> bool,
    ) -> Result<Actor, String> {
        let actor = self
            .proof
            .verify(audience, "decision", &self.decision, admitted_device)?;
        if self.decision.approver != hex::encode(actor.principal)
            || self.decision.signer != hex::encode(actor.device)
        {
            return Err("signature is not from the decision's approver and device".into());
        }
        Ok(actor)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignedApplication {
    receipt: Applied,
    proof: DeviceEvidence,
}

impl SignedApplication {
    /// Sign the result from an owner gate. A receiving replica still checks
    /// that this actor owns the target and that the receipt binds its decision.
    pub fn sign(
        receipt: Applied,
        actor: Actor,
        audience: Audience,
        sign: impl FnOnce(&[u8]) -> Result<[u8; 64], String>,
    ) -> Result<Self, String> {
        let proof = DeviceEvidence::sign(actor, audience, "application", &receipt, sign)?;
        Ok(Self { receipt, proof })
    }

    pub fn receipt(&self) -> &Applied {
        &self.receipt
    }

    pub fn authenticate(
        &self,
        audience: Audience,
        admitted_device: impl FnOnce(Actor) -> bool,
    ) -> Result<Actor, String> {
        self.proof
            .verify(audience, "application", &self.receipt, admitted_device)
    }
}

#[cfg(test)]
#[path = "signed_tests.rs"]
mod tests;
