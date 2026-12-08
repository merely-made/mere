// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use insigne::DerivedKeyAttestation;

/// Device-bound signatures provided by custody. A signing refusal, including
/// a lock while the operation is prepared, prevents publication.
pub trait DomainSigner {
    fn attest(&self, salt: &[u8]) -> Result<DerivedKeyAttestation, String>;
    fn sign_message(&self, salt: &[u8], message: &[u8]) -> Result<[u8; 64], String>;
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
