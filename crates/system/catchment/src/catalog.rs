use std::fmt;
use std::path::PathBuf;

use identity::PersonaId;
use muniment::StoreError;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const RESERVOIR_INDEX_SLOT: &str = "pandect/reservoir/index/v1";
pub const RESERVOIR_INDEX_SCHEMA: &str = "pandect.reservoir.index/v1";
pub const MERE_RECORD_SCHEMA: &str = "pandect.reservoir.mere/v1";

const MERE_ID_NAMESPACE: Uuid = Uuid::from_u128(0x6d65_7265_2d72_6573_6572_766f_6972_0001);

pub(crate) const MAX_DOMAIN_LEN: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct DomainId(String);

impl DomainId {
    pub fn new(id: impl Into<String>) -> Result<Self, ReservoirError> {
        let id = id.into();
        if valid_domain(&id) {
            Ok(Self(id))
        } else {
            Err(ReservoirError::InvalidDomain(id))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn valid_domain(id: &str) -> bool {
    let bytes = id.as_bytes();
    let edge = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
    !bytes.is_empty()
        && bytes.len() <= MAX_DOMAIN_LEN
        && edge(bytes[0])
        && edge(bytes[bytes.len() - 1])
        && bytes.iter().all(|&b| edge(b) || b == b'-' || b == b'.')
}

impl TryFrom<String> for DomainId {
    type Error = ReservoirError;
    fn try_from(id: String) -> Result<Self, Self::Error> {
        Self::new(id)
    }
}

impl From<DomainId> for String {
    fn from(id: DomainId) -> Self {
        id.0
    }
}

impl fmt::Display for DomainId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

pub use crate::ids::{MereBlobRef, MereId};

impl MereId {
    pub fn derive(persona: PersonaId, domain: &DomainId) -> Self {
        let mut name = persona.as_uuid().as_bytes().to_vec();
        name.push(b'/');
        name.extend_from_slice(domain.as_str().as_bytes());
        Self(Uuid::new_v5(&MERE_ID_NAMESPACE, &name))
    }

    pub fn as_uuid(&self) -> Uuid {
        self.0
    }
}

impl fmt::Display for MereId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MereRecord {
    pub schema: String,
    pub id: MereId,
    pub persona: PersonaId,
    pub domain: DomainId,
    pub created_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vault: Option<Uuid>,
}

#[derive(Debug)]
pub enum ReservoirError {
    InvalidDomain(String),
    VaultMismatch(DomainId),
    PersonaMismatch {
        expected: PersonaId,
        found: PersonaId,
    },
    Corrupt(String),
    Open { path: PathBuf, reason: String },
    Store(StoreError),
}

impl fmt::Display for ReservoirError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDomain(id) => write!(
                f,
                "invalid data domain {id:?}: use 1-64 lowercase letters or digits, with '-' or '.' between them"
            ),
            Self::VaultMismatch(domain) => {
                write!(f, "domain {domain} has a different vault binding")
            },
            Self::PersonaMismatch { expected, found } => write!(
                f,
                "reservoir belongs to persona {}, not {}",
                found.as_uuid(),
                expected.as_uuid()
            ),
            Self::Corrupt(reason) => write!(f, "reservoir index is corrupt: {reason}"),
            Self::Open { path, reason } => {
                write!(
                    f,
                    "could not open the reservoir at {}: {reason}",
                    path.display()
                )
            },
            Self::Store(error) => write!(f, "reservoir store failed: {error}"),
        }
    }
}

impl std::error::Error for ReservoirError {}

impl From<StoreError> for ReservoirError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}
