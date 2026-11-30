// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use super::DomainHeader;
use insigne::DerivedKeyAttestation;
use p2panda_core::traits::Provenance;
use p2panda_core::{Header, Signature, VerifyingKey, identity::Signer};
use std::cell::RefCell;

/// Device-bound signatures provided by custody. A signing refusal, including
/// a lock while the operation is prepared, prevents publication.
pub trait DomainSigner {
    fn attest(&self, salt: &[u8]) -> Result<DerivedKeyAttestation, String>;
    fn sign_message(&self, salt: &[u8], message: &[u8]) -> Result<[u8; 64], String>;
}

pub(super) struct SigningRequest<'a> {
    public: VerifyingKey,
    custody: &'a dyn DomainSigner,
    salt: &'a [u8],
    refusal: RefCell<Option<String>>,
}

impl<'a> SigningRequest<'a> {
    pub(super) fn new(public: VerifyingKey, custody: &'a dyn DomainSigner, salt: &'a [u8]) -> Self {
        Self {
            public,
            custody,
            salt,
            refusal: RefCell::default(),
        }
    }

    pub(super) fn finish(self, header: &Header<DomainHeader>) -> Result<(), String> {
        if let Some(error) = self.refusal.into_inner() {
            return Err(error);
        }
        header
            .verify()
            .then_some(())
            .ok_or_else(|| "custody signature differs from its attested writer".into())
    }
}

impl Signer for SigningRequest<'_> {
    fn verifying_key(&self) -> VerifyingKey {
        self.public
    }
    fn sign(&self, message: &[u8]) -> Signature {
        match self.custody.sign_message(self.salt, message) {
            Ok(bytes) => Signature::from_bytes(&bytes),
            // Header::builder takes an infallible Signer. finish consumes
            // the saved refusal before a header can leave DomainLog::sign.
            Err(reason) => {
                self.refusal.replace(Some(reason));
                Signature::from_bytes(&[0; 64])
            },
        }
    }
}

#[cfg(test)]
impl DomainSigner for identity::InMemoryProvider {
    fn attest(&self, salt: &[u8]) -> Result<DerivedKeyAttestation, String> {
        identity::IdentityProvider::attest_derived_key(self, salt).map_err(|e| e.to_string())
    }
    fn sign_message(&self, salt: &[u8], message: &[u8]) -> Result<[u8; 64], String> {
        Ok(identity::IdentityProvider::derive_keypair(self, salt)
            .map_err(|e| e.to_string())?
            .sign(message)
            .to_bytes())
    }
}
