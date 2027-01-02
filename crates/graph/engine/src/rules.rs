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
use spargebra::{algebra::QueryExpression, term::TripleTemplate};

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
    head: Vec<TripleTemplate>,
    anonymous: std::collections::BTreeMap<oxrdf::Variable, String>,
    body: QueryExpression,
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
    pub fn head(&self) -> &[TripleTemplate] {
        &self.head
    }
    pub fn body(&self) -> &QueryExpression {
        &self.body
    }
    /// The canonical blank label for an anonymous slot in the body.
    /// Generated slots are variables in the algebra but belong to the
    /// anonymous part of a replay key, even if a user chose a similar name.
    pub fn anonymous_label(&self, variable: &oxrdf::Variable) -> Option<&str> {
        self.anonymous.get(variable).map(String::as_str)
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

#[cfg(test)]
#[test]
fn rule_hashes_match_the_published_reader() {
    for (name, expected, source) in [
        (
            "rdf",
            "051bfb300c665e2cfd5ad35296326e7d02b928f4d04cef8e508c56ce425b4b5c",
            include_str!("entailment/rdf.srl"),
        ),
        (
            "rdfs01",
            "7405deea20862b916a66879c16ea0c39b6629209e1c0f1efb6329b52f52142ad",
            include_str!("profile/rdfs/rules-0.1.0.srl"),
        ),
        (
            "rdfs02",
            "1a9429bfbab3b91c6e87db199c9e58536f0036699bce28b2c7b5395df68d37df",
            include_str!("profile/rdfs/rules.srl"),
        ),
        (
            "owl",
            "c1f7ed742b81bc32e28d06c256742b94ba8190daaf80b398256d11c5edf049c6",
            include_str!("profile/owl2rl/rules.srl"),
        ),
        (
            "data",
            "ac8db90460fe839e19b34193d83710c020259db5c27b0c234499d62af9471d9a",
            r#"BASE <https://example.org/> DATA { <x> <p> [ <q> "abc" ] . _:a <z> "01"^^<http://www.w3.org/2001/XMLSchema#integer> } DATA { _:b <z> "abc"@en }"#,
        ),
        (
            "authored",
            "d467ed59a3caf512e51b7641d3fd7f7a028cd9eaa820f51d296ed1104c48c848",
            r#"PREFIX : <urn:ex:> RULE :r { ?s :q ?t } WHERE { ?s :p ?t . ?t :u ?v . FILTER (?v > 2 && ?t != ?s) }"#,
        ),
        (
            "blanks",
            "4b7bd30553f49cd5ca4a9b0b9d00bebfb89df7b0fcc519ca121df73db4361423",
            r#"BASE <https://example.org/> RULE { ?s <p> [ <q> ?o ] } WHERE { ?s <r> ?o }"#,
        ),
    ] {
        let parsed = parse::parse(source, None, DEFAULT_MAX_RULES).expect(name);
        assert_eq!(Hash::of(&parsed.canonical).to_hex(), expected, "{name}");
    }
}

#[cfg(test)]
#[test]
fn anonymous_slots_are_neither_authored_variables_nor_shared_across_fragments() {
    let source = "RULE { ?s <urn:r> ?v } WHERE { ?s <urn:p> [] . FILTER(isIRI(?s)) [] <urn:q> ?v }";
    let set = admit(source, None).unwrap();
    let rule = &set.rules()[0];
    assert_eq!(rule.anonymous.len(), 2);
    assert!(rule.canonical().contains("?s <urn:p> _:b0 ."));
    assert!(rule.canonical().contains("_:b1 <urn:q> ?v ."));
    assert!(matches!(
        admit("RULE { ?a <urn:p> ?o } WHERE { _:a <urn:p> ?o }", None),
        Err(RuleError::IllFormed(_))
    ));
}
