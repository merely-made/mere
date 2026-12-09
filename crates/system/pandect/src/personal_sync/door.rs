// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! A personal graph's door, for an attested device (persona document D57,
//! D58, D64): its proof is the attestation of its transport key under the
//! graph's writer salt, by a persona the roster admits. A listed device
//! presents its documents instead, judged by the app's directory and rule.

use insigne::DerivedKeyAttestation;
use p2panda_core::cbor::{decode_cbor_strict, encode_cbor};
use stickleback::stable_writer_subject;

use super::{SyncRoster, personal_graph_identity_salt};

/// The largest proof the door decodes.
pub const MAX_PERSONAL_GRAPH_PROOF_BYTES: usize = 4096;

/// An attestation as the door's proof: its CBOR.
pub fn personal_graph_proof(attestation: &DerivedKeyAttestation) -> Vec<u8> {
    encode_cbor(attestation).unwrap_or_default()
}

/// Whether `proof` admits the session peer `peer` to `graph`: an
/// attestation of that key under the graph's writer salt, by a master the
/// roster admits. Bounded and strictly decoded.
pub fn personal_graph_proof_admits(
    graph: [u8; 32],
    roster: &SyncRoster,
    peer: [u8; 32],
    proof: &[u8],
) -> bool {
    if proof.len() > MAX_PERSONAL_GRAPH_PROOF_BYTES {
        return false;
    }
    let Ok(attestation) = decode_cbor_strict::<DerivedKeyAttestation, _>(proof) else {
        return false;
    };
    stable_writer_subject(peer, Some(&attestation), &personal_graph_identity_salt(graph))
        .is_ok_and(|master| roster.admits(&master))
}

#[cfg(test)]
mod tests {
    use identity::{IdentityProvider, InMemoryProvider};

    use super::*;

    const GRAPH: [u8; 32] = [0x4d; 32];

    fn device(seed: u8, graph: [u8; 32]) -> ([u8; 32], [u8; 32], Vec<u8>) {
        let identity = InMemoryProvider::from_seed([seed; 32]);
        let salt = personal_graph_identity_salt(graph);
        let key = identity.derive_keypair(&salt).unwrap().public_key().to_bytes();
        let proof = personal_graph_proof(&identity.attest_derived_key(&salt).unwrap());
        (identity.master_public_key().to_bytes(), key, proof)
    }

    #[test]
    fn a_rostered_devices_attestation_admits_its_key() {
        let (master, key, proof) = device(1, GRAPH);
        assert!(personal_graph_proof_admits(GRAPH, &SyncRoster::new([master]), key, &proof));
    }

    #[test]
    fn the_door_refuses_what_the_proof_does_not_say() {
        let (master, key, proof) = device(1, GRAPH);
        let roster = SyncRoster::new([master]);
        let (other_master, other_key, _) = device(2, GRAPH);
        // Another persona, though its key is well attested.
        assert!(!personal_graph_proof_admits(GRAPH, &SyncRoster::new([other_master]), key, &proof));
        // Another peer presenting this proof.
        assert!(!personal_graph_proof_admits(GRAPH, &roster, other_key, &proof));
        // Another graph's attestation.
        let (_, elsewhere_key, elsewhere) = device(1, [0x4e; 32]);
        assert!(!personal_graph_proof_admits(GRAPH, &roster, elsewhere_key, &elsewhere));
        // Bytes that are not an attestation, or too many of them.
        assert!(!personal_graph_proof_admits(GRAPH, &roster, key, b"not cbor"));
        let mut long = proof.clone();
        long.resize(MAX_PERSONAL_GRAPH_PROOF_BYTES + 1, 0);
        assert!(!personal_graph_proof_admits(GRAPH, &roster, key, &long));
    }
}
