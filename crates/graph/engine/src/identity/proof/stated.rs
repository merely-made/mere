use std::collections::{BTreeSet, HashSet};

use oxrdf::{GraphName, Literal, NamedNode, Quad, Term, vocab::rdf};
use serde_json::{Map, Value};

use super::{ProofError, ProofOptions, Suite};
use crate::identity::VerificationRelationship;
use crate::identity::moment::{milliseconds, signed};

const TYPE: &str = "DataIntegrityProof";
const CREATED: &str = "http://purl.org/dc/terms/created";
const DATETIME: &str = "http://www.w3.org/2001/XMLSchema#dateTime";
const MEMBERS: [&str; 13] = [
    "@context",
    "challenge",
    "created",
    "cryptosuite",
    "domain",
    "expires",
    "id",
    "nonce",
    "previousProof",
    "proofPurpose",
    "proofValue",
    "type",
    "verificationMethod",
];
/// P-384 has the longest signature: 96 bytes, which are at most 132 characters.
const LONGEST_SIGNATURE: usize = 96;
const LONGEST_ENCODING: usize = 132;

/// Everything that a proof says about itself.
pub(super) struct Stated {
    pub suite: Suite,
    pub id: Option<NamedNode>,
    pub method: NamedNode,
    pub purpose: VerificationRelationship,
    pub created: Option<String>,
    pub expires: Option<String>,
    pub domain: BTreeSet<String>,
    pub challenge: Option<String>,
    pub nonce: Option<String>,
    pub previous: BTreeSet<String>,
    pub signature: Vec<u8>,
}

pub(super) type Proof = Map<String, Value>;

pub(super) fn text<'v>(proof: &'v Proof, key: &str) -> Option<&'v str> {
    proof.get(key).and_then(Value::as_str)
}

pub(super) fn suite_of(proof: &Proof) -> Result<Suite, ProofError> {
    let kind = text(proof, "type").ok_or(ProofError::InvalidProofOption("type"))?;
    if kind != TYPE {
        return Err(ProofError::UnsupportedProof(kind.to_owned()));
    }
    let name = text(proof, "cryptosuite").ok_or(ProofError::InvalidProofOption("cryptosuite"))?;
    Suite::named(name).ok_or_else(|| ProofError::UnsupportedProof(name.to_owned()))
}

/// The document that a method's URL points into.
pub(super) fn controller_of(method: &str) -> &str {
    method
        .split_once('#')
        .map_or(method, |(document, _)| document)
}

impl Stated {
    pub fn read(proof: &Proof) -> Result<Self, ProofError> {
        let suite = suite_of(proof)?;
        if let Some(extra) = proof.keys().find(|key| !MEMBERS.contains(&key.as_str())) {
            return Err(ProofError::UnsupportedProofOption(extra.clone()));
        }
        let string = |key: &'static str| match proof.get(key) {
            None => Ok(None),
            Some(Value::String(value)) => Ok(Some(value.clone())),
            Some(_) => Err(ProofError::InvalidProofOption(key)),
        };
        let strings = |key: &'static str| match proof.get(key) {
            Some(Value::Array(values)) => values
                .iter()
                .map(|value| value.as_str().map(str::to_owned))
                .collect::<Option<BTreeSet<_>>>()
                .ok_or(ProofError::InvalidProofOption(key)),
            _ => Ok(string(key)?.into_iter().collect()),
        };
        let iri = |key: &'static str| {
            string(key)?
                .map(NamedNode::new)
                .transpose()
                .map_err(|_| ProofError::InvalidProofOption(key))
        };
        let moment = |key: &'static str| {
            let value = string(key)?;
            match value.as_deref().map(milliseconds) {
                Some(None) => Err(ProofError::InvalidProofOption(key)),
                Some(Some(_)) | None => Ok(value),
            }
        };
        let previous = strings("previousProof")?;
        if previous
            .iter()
            .any(|id| NamedNode::new(id.to_owned()).is_err())
        {
            return Err(ProofError::InvalidProofOption("previousProof"));
        }
        Ok(Self {
            suite,
            id: iri("id")?,
            method: iri("verificationMethod")?
                .ok_or(ProofError::InvalidProofOption("verificationMethod"))?,
            purpose: text(proof, "proofPurpose")
                .and_then(VerificationRelationship::named)
                .ok_or(ProofError::InvalidProofOption("proofPurpose"))?,
            created: moment("created")?,
            expires: moment("expires")?,
            domain: strings("domain")?,
            challenge: string("challenge")?,
            nonce: string("nonce")?,
            previous,
            signature: signature(text(proof, "proofValue"))
                .ok_or(ProofError::InvalidSignatureEncoding)?,
        })
    }

    /// Data Integrity 4.4 compares what the caller expects. What a proof says beyond that is
    /// refused too: a domain or a challenge that nobody checked would protect nobody.
    pub fn as_expected(&self, options: &ProofOptions<'_>) -> Result<(), ProofError> {
        let domain: BTreeSet<&str> = options.domain.iter().copied().collect();
        if !self.domain.iter().map(String::as_str).eq(domain) {
            return Err(ProofError::WrongDomain);
        }
        if self.challenge.as_deref() != options.challenge {
            return Err(ProofError::WrongChallenge);
        }
        self.in_time(options)
    }

    /// The same for a previous proof, which may leave out what the caller expects of its own.
    pub fn as_expected_before(&self, options: &ProofOptions<'_>) -> Result<(), ProofError> {
        let silent = ProofOptions {
            domain: if self.domain.is_empty() {
                &[]
            } else {
                options.domain
            },
            challenge: self.challenge.as_ref().and(options.challenge),
            ..*options
        };
        self.as_expected(&silent)
    }

    fn in_time(&self, options: &ProofOptions<'_>) -> Result<(), ProofError> {
        let Some(end) = self.expires.as_deref().and_then(milliseconds) else {
            return Ok(());
        };
        let now = options.now_ms.ok_or(ProofError::TimeNeeded)?;
        (signed(now) < end).then_some(()).ok_or(ProofError::Expired)
    }

    /// Whether the statements say what the text says, whatever the context made of its terms.
    pub fn is_stated_by(&self, quads: &[Quad]) -> bool {
        let Some(first) = quads.first() else {
            return false;
        };
        let subject_fits = match &self.id {
            Some(id) => first.subject == *id,
            None => first.subject.is_blank_node(),
        };
        let found: HashSet<(NamedNode, Term)> = quads
            .iter()
            .map(|quad| (quad.predicate.clone(), quad.object.clone()))
            .collect();
        subject_fits
            && found == self.statements()
            && quads.iter().all(|quad| {
                quad.subject == first.subject && quad.graph_name == GraphName::DefaultGraph
            })
    }

    fn statements(&self) -> HashSet<(NamedNode, Term)> {
        let security =
            |term: &str| NamedNode::new_unchecked(format!("https://w3id.org/security#{term}"));
        let plain = |text: &str| Term::from(Literal::from(text.to_owned()));
        let moment = |text: &str| {
            Literal::new_typed_unchecked(text.to_owned(), NamedNode::new_unchecked(DATETIME)).into()
        };
        let suite = Literal::new_typed_unchecked(self.suite.name(), security("cryptosuiteString"));
        let purpose = match self.purpose {
            VerificationRelationship::AssertionMethod => "assertionMethod",
            VerificationRelationship::Authentication => "authenticationMethod",
            VerificationRelationship::CapabilityDelegation => "capabilityDelegationMethod",
            VerificationRelationship::CapabilityInvocation => "capabilityInvocationMethod",
            VerificationRelationship::KeyAgreement => "keyAgreementMethod",
        };
        let mut statements = HashSet::from([
            (rdf::TYPE, security(TYPE).into()),
            (security("cryptosuite"), suite.into()),
            (security("proofPurpose"), security(purpose).into()),
            (security("verificationMethod"), self.method.clone().into()),
        ]);
        let mut say = |predicate, object| {
            statements.insert((predicate, object));
        };
        if let Some(created) = &self.created {
            say(NamedNode::new_unchecked(CREATED), moment(created));
        }
        if let Some(expires) = &self.expires {
            say(security("expiration"), moment(expires));
        }
        if let Some(challenge) = &self.challenge {
            say(security("challenge"), plain(challenge));
        }
        if let Some(nonce) = &self.nonce {
            say(security("nonce"), plain(nonce));
        }
        for domain in &self.domain {
            say(security("domain"), plain(domain));
        }
        for id in &self.previous {
            say(
                security("previousProof"),
                NamedNode::new_unchecked(id.to_owned()).into(),
            );
        }
        statements
    }
}

fn signature(value: Option<&str>) -> Option<Vec<u8>> {
    let encoded = value?.strip_prefix('z')?;
    if encoded.len() > LONGEST_ENCODING {
        return None;
    }
    let mut bytes = [0; LONGEST_SIGNATURE];
    let length = bs58::decode(encoded).onto(&mut bytes).ok()?;
    Some(bytes[..length].to_vec())
}
