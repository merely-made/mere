mod evaluate;
mod parse;
pub mod shacl;
mod validate;

pub use evaluate::{
    Changes, Closure, EvalOptions, RuleEvalError, RuleGraphScope, RuleReplayContext, evaluate,
    evaluate_replay, evaluate_with_options, materialize, materialize_replay,
    materialize_replay_with_options, materialize_scoped, materialize_with_options,
};

use eidetic::pack::Multihash;
use eidetic::schema::{Hash, HashFn};
use oxrdf::{NamedNode, Triple};
use spargebra::{algebra::GraphPattern, term::TriplePattern};

pub use crate::profile::load::DEFAULT_MAX_RULES;

pub const LANGUAGE: &str = "https://www.w3.org/TR/sparql12-rl/";
pub const REVISION: &str = "https://www.w3.org/TR/2026/WD-sparql12-rl-20261126/";
pub const BASE_GRAPH: &str = "urn:mere:sparql-rl:base";
pub const WORKING: &str = "urn:mere:sparql-rl:working:";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuleError {
    Syntax(String),
    IllFormed(String),
    Unstratified,
    ImportsUnsupported,
    UnsupportedData,
    RuleLimit { max: usize },
}

impl std::fmt::Display for RuleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Syntax(error) => write!(f, "SPARQL-RL syntax: {error}"),
            Self::IllFormed(error) => write!(f, "Ill-formed SPARQL-RL rule: {error}"),
            Self::Unstratified => f.write_str("SPARQL-RL rule set has a closed dependency cycle"),
            Self::ImportsUnsupported => f.write_str("Rule imports must resolve through the pack"),
            Self::UnsupportedData => f.write_str("Inline data uses subjects outside RDF 1.2"),
            Self::RuleLimit { max } => write!(f, "SPARQL-RL rule count exceeds {max}"),
        }
    }
}

impl std::error::Error for RuleError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidatedRule {
    name: Option<NamedNode>,
    base_iri: Option<String>,
    head: Vec<TriplePattern>,
    body: GraphPattern,
    canonical: String,
    stratum: usize,
    run_once: bool,
}

impl ValidatedRule {
    pub fn name(&self) -> Option<&NamedNode> {
        self.name.as_ref()
    }
    pub fn base_iri(&self) -> Option<&str> {
        self.base_iri.as_deref()
    }
    pub fn head(&self) -> &[TriplePattern] {
        &self.head
    }
    pub fn body(&self) -> &GraphPattern {
        &self.body
    }
    pub fn canonical(&self) -> &str {
        &self.canonical
    }
    pub fn stratum(&self) -> usize {
        self.stratum
    }
    pub fn run_once(&self) -> bool {
        self.run_once
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidatedRuleSet {
    rules: Vec<ValidatedRule>,
    data: Vec<Triple>,
    digest: Multihash,
}

impl ValidatedRuleSet {
    pub fn rules(&self) -> &[ValidatedRule] {
        &self.rules
    }
    pub fn data(&self) -> &[Triple] {
        &self.data
    }
    pub fn digest(&self) -> &Multihash {
        &self.digest
    }
}

pub fn check_syntax(source: &str, base: Option<&str>) -> Result<(), RuleError> {
    parse::parse(source, base, DEFAULT_MAX_RULES).map(|_| ())
}

pub fn check_well_formed(source: &str, base: Option<&str>) -> Result<(), RuleError> {
    let parsed = parse::parse(source, base, DEFAULT_MAX_RULES)?;
    parsed.well_formed
}

pub fn admit(source: &str, base: Option<&str>) -> Result<ValidatedRuleSet, RuleError> {
    admit_with_limit(source, base, DEFAULT_MAX_RULES)
}

pub fn admit_with_limit(
    source: &str,
    base: Option<&str>,
    max_rules: usize,
) -> Result<ValidatedRuleSet, RuleError> {
    let mut parsed = parse::parse(source, base, max_rules)?;
    if parsed.imports {
        return Err(RuleError::ImportsUnsupported);
    }
    if parsed.unsupported_data {
        return Err(RuleError::UnsupportedData);
    }
    parsed.well_formed?;
    validate::stratify(&mut parsed.rules)?;
    let digest = Multihash(Hash::digest(HashFn::Blake3, &parsed.canonical));
    Ok(ValidatedRuleSet {
        rules: parsed.rules,
        data: parsed.data,
        digest,
    })
}
