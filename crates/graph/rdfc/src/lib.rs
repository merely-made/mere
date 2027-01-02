mod algorithm;
mod cores;
mod line;
mod lines;
mod numbers;
mod texts;

use std::collections::BTreeMap;

pub use line::{
    write_canonical_iri, write_canonical_literal, write_canonical_quad, write_canonical_term,
};
pub use lines::Lines;
pub use numbers::Terms;
use oxrdf::Quad;
pub use texts::Texts;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HashAlgorithm {
    #[default]
    Sha256,
    Sha384,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    pub hash: HashAlgorithm,
    /// Absolute ceiling. None selects the size-dependent default; Some(usize::MAX) removes it.
    pub max_hndq_calls: Option<usize>,
    /// Absolute ceiling, independent of the call limit. None uses the scaled default.
    pub max_permutations: Option<usize>,
}

pub const DEFAULT_MAX_HNDQ_CALLS: usize = 4_000;
pub const DEFAULT_MAX_PERMUTATIONS: usize = 100_000;

impl Options {
    /// Explicit ceilings stay absolute, even when equal to a default base.
    pub fn limits(&self, blanks: usize) -> (usize, usize) {
        let extra = blanks.saturating_mul(4);
        (
            self.max_hndq_calls
                .unwrap_or_else(|| DEFAULT_MAX_HNDQ_CALLS.saturating_add(extra)),
            self.max_permutations
                .unwrap_or_else(|| DEFAULT_MAX_PERMUTATIONS.saturating_add(extra)),
        )
    }
}

impl Default for Options {
    fn default() -> Self {
        Self {
            hash: HashAlgorithm::Sha256,
            max_hndq_calls: None,
            max_permutations: None,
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
    let mut terms = numbers::Numbers::default();
    let rows = terms.rows(quads);
    canonicalize_rows(&terms, rows, options).map(Canonicalized::from)
}

/// The canonical form of a dataset whose terms have numbers.
#[derive(Debug)]
pub struct CanonicalRows {
    pub lines: Lines,
    /// The place of the text of each blank node, and the number in its canonical label.
    issued: Vec<(u32, u32)>,
    pub hndq_calls: usize,
    pub permutations: usize,
}

impl CanonicalRows {
    /// The label of each blank node, and its canonical one.
    pub fn issued(&self) -> impl Iterator<Item = (&str, String)> {
        self.issued.iter().map(|&(at, number)| {
            let label = self.lines.text_at(at);
            (&label["_:".len()..], format!("c14n{number}"))
        })
    }
}

impl From<CanonicalRows> for Canonicalized {
    fn from(canonical: CanonicalRows) -> Self {
        Self {
            nquads: canonical.lines.text(),
            issued: canonical
                .issued()
                .map(|(label, canonical)| (label.to_owned(), canonical))
                .collect(),
            hndq_calls: canonical.hndq_calls,
            permutations: canonical.permutations,
        }
    }
}

/// Each row comes once. It has the numbers of a subject, a predicate, an object and a graph, and 0 is the default
/// graph.
pub fn canonicalize_rows(
    terms: &impl Terms,
    rows: Vec<[u32; 4]>,
    options: &Options,
) -> Result<CanonicalRows, Error> {
    algorithm::canonicalize_rows(terms, rows, options)
}

#[cfg(test)]
mod tests;
