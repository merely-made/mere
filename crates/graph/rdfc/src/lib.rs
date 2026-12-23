mod algorithm;
mod intern;
mod line;

use std::collections::BTreeMap;

pub use line::write_canonical_quad;
use oxrdf::Quad;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HashAlgorithm {
    #[default]
    Sha256,
    Sha384,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    pub hash: HashAlgorithm,
    pub max_hndq_calls: Option<usize>,
    pub max_permutations: Option<usize>,
}

pub const DEFAULT_MAX_HNDQ_CALLS: usize = 4_000;
pub const DEFAULT_MAX_PERMUTATIONS: usize = 100_000;

impl Default for Options {
    fn default() -> Self {
        Self {
            hash: HashAlgorithm::Sha256,
            max_hndq_calls: Some(DEFAULT_MAX_HNDQ_CALLS),
            max_permutations: Some(DEFAULT_MAX_PERMUTATIONS),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    TripleTerm,
    HndqCallLimitExceeded(usize),
    PermutationLimitExceeded(usize),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TripleTerm => f.write_str("RDFC-1.0 does not define RDF 1.2 triple terms"),
            Self::HndqCallLimitExceeded(n) => {
                write!(
                    f,
                    "more than {n} calls to Hash N-Degree Quads: a possible poison dataset"
                )
            },
            Self::PermutationLimitExceeded(n) => {
                write!(f, "more than {n} permutations: a possible poison dataset")
            },
        }
    }
}

impl std::error::Error for Error {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Canonicalized {
    pub nquads: String,
    pub issued: BTreeMap<String, String>,
    pub hndq_calls: usize,
    pub permutations: usize,
}

pub fn canonicalize(quads: &[Quad], options: &Options) -> Result<Canonicalized, Error> {
    algorithm::canonicalize(quads, options)
}
