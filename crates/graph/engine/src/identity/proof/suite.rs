use ed25519_dalek::{Signature as Ed25519Signature, VerifyingKey as Ed25519Key};
use insigne::TypedKey;
use p256::ecdsa::signature::Verifier;
use p256::ecdsa::{Signature as P256Signature, VerifyingKey as P256Key};
use p384::ecdsa::{Signature as P384Signature, VerifyingKey as P384Key};
use sha2::{Digest, Sha256, Sha384};

use super::ProofError;
use crate::CanonHash;

/// What a document is turned into before it is signed, and the kind of key that signs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Suite {
    EddsaRdfc2022,
    EddsaJcs2022,
    EcdsaRdfc2019,
    EcdsaJcs2019,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Form {
    /// The statements, as canonical N-Quads.
    Rdf,
    /// The text, as canonical JSON.
    Json,
}

impl Suite {
    const ALL: [Self; 4] = [
        Self::EddsaRdfc2022,
        Self::EddsaJcs2022,
        Self::EcdsaRdfc2019,
        Self::EcdsaJcs2019,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::EddsaRdfc2022 => "eddsa-rdfc-2022",
            Self::EddsaJcs2022 => "eddsa-jcs-2022",
            Self::EcdsaRdfc2019 => "ecdsa-rdfc-2019",
            Self::EcdsaJcs2019 => "ecdsa-jcs-2019",
        }
    }

    pub(super) fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|suite| suite.name() == name)
    }

    pub(super) const fn form(self) -> Form {
        match self {
            Self::EddsaRdfc2022 | Self::EcdsaRdfc2019 => Form::Rdf,
            Self::EddsaJcs2022 | Self::EcdsaJcs2019 => Form::Json,
        }
    }
}

pub(super) enum Key {
    Ed25519(Ed25519Key),
    P256(P256Key),
    P384(P384Key),
}

impl Key {
    pub fn new(suite: Suite, key: &TypedKey) -> Result<Self, ProofError> {
        match (suite, key) {
            (Suite::EddsaRdfc2022 | Suite::EddsaJcs2022, TypedKey::Ed25519(bytes)) => {
                Ed25519Key::from_bytes(bytes).ok().map(Self::Ed25519)
            },
            (Suite::EcdsaRdfc2019 | Suite::EcdsaJcs2019, TypedKey::P256(bytes)) => {
                P256Key::from_sec1_bytes(bytes).ok().map(Self::P256)
            },
            (Suite::EcdsaRdfc2019 | Suite::EcdsaJcs2019, TypedKey::P384(bytes)) => {
                P384Key::from_sec1_bytes(bytes).ok().map(Self::P384)
            },
            _ => None,
        }
        .ok_or(ProofError::WrongKey(suite))
    }

    /// The key's strength chooses the hash for the texts, and for the canonical form itself.
    pub const fn hash(&self) -> CanonHash {
        match self {
            Self::Ed25519(_) | Self::P256(_) => CanonHash::Sha256,
            Self::P384(_) => CanonHash::Sha384,
        }
    }

    pub fn verify(&self, data: &[u8], signature: &[u8]) -> Result<(), ProofError> {
        let holds = match self {
            Self::Ed25519(key) => Ed25519Signature::from_slice(signature)
                .map_err(|_| ProofError::InvalidSignatureEncoding)
                .map(|signature| key.verify_strict(data, &signature).is_ok())?,
            Self::P256(key) => P256Signature::from_slice(signature)
                .map_err(|_| ProofError::InvalidSignatureEncoding)
                .map(|signature| key.verify(data, &signature).is_ok())?,
            Self::P384(key) => P384Signature::from_slice(signature)
                .map_err(|_| ProofError::InvalidSignatureEncoding)
                .map(|signature| key.verify(data, &signature).is_ok())?,
        };
        holds.then_some(()).ok_or(ProofError::SignatureMismatch)
    }
}

pub(super) fn digest(hash: CanonHash, text: &str) -> Vec<u8> {
    match hash {
        CanonHash::Sha256 => Sha256::digest(text.as_bytes()).to_vec(),
        CanonHash::Sha384 => Sha384::digest(text.as_bytes()).to_vec(),
    }
}

#[test]
fn an_invalid_compressed_point_is_not_a_verification_key() {
    let mut bytes = [0xff; 49];
    bytes[0] = 2;
    for suite in [Suite::EcdsaRdfc2019, Suite::EcdsaJcs2019] {
        assert!(matches!(
            Key::new(suite, &TypedKey::P384(bytes)),
            Err(ProofError::WrongKey(s)) if suite == s
        ));
    }
}
