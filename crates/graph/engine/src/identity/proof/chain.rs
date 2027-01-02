use std::collections::HashMap;

use serde_json::{Map, Value};

use super::stated::{Proof, Stated, controller_of, suite_of, text};
use super::suite::{Form, Key, digest};
use super::transform::Transform;
use super::{ProofError, ProofOptions, Verified, VerifiedProof, json};
use crate::identity::{did_key_document, resolve_verification_method};
use crate::{CanonHash, ContextCache};

/// A document's proofs, each of which may have been made over others.
pub(super) struct Proofs<'a> {
    document: Map<String, Value>,
    proofs: Vec<Proof>,
    places: HashMap<String, usize>,
    controllers: &'a [Value],
    options: &'a ProofOptions<'a>,
    transform: Transform<'a>,
    checks: Vec<Check>,
    lossless: bool,
}

enum Check {
    Not,
    Underway,
    Holds(Box<VerifiedProof>),
}

impl<'a> Proofs<'a> {
    pub fn read(
        secured_document: &[u8],
        controllers: &'a [Value],
        contexts: &'a ContextCache,
        options: &'a ProofOptions<'a>,
    ) -> Result<Self, ProofError> {
        if secured_document.len() > options.limits.max_document_bytes {
            return Err(ProofError::DocumentLimit);
        }
        let Value::Object(mut document) =
            json::parse(secured_document).map_err(ProofError::Json)?
        else {
            return Err(ProofError::InvalidDocument);
        };
        let stated = match document.remove("proof") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(proofs)) => proofs,
            Some(proof) => vec![proof],
        };
        if stated.is_empty() {
            return Err(ProofError::MissingProof);
        }
        if stated.len() > options.limits.max_proofs {
            return Err(ProofError::ProofLimit);
        }
        let mut proofs = Vec::with_capacity(stated.len());
        let mut places = HashMap::new();
        for (place, proof) in stated.into_iter().enumerate() {
            let Value::Object(proof) = proof else {
                return Err(ProofError::InvalidProofOption("proof"));
            };
            if let Some(id) = proof.get("id") {
                let id = id.as_str().ok_or(ProofError::InvalidProofOption("id"))?;
                if places.insert(id.to_owned(), place).is_some() {
                    return Err(ProofError::RepeatedProofId(id.to_owned()));
                }
            }
            proofs.push(proof);
        }
        Ok(Self {
            document,
            checks: proofs.iter().map(|_| Check::Not).collect(),
            proofs,
            places,
            controllers,
            options,
            transform: Transform::new(contexts, options.limits),
            lossless: false,
        })
    }

    pub fn verify(mut self) -> Result<Verified, ProofError> {
        let own = self.own()?;
        for &place in &own {
            Stated::read(&self.proofs[place])?.as_expected(self.options)?;
            self.check(place)?;
        }
        let mut verified = Verified {
            proofs: Vec::new(),
            previous: Vec::new(),
            unchecked: Vec::new(),
        };
        for (place, check) in self.checks.into_iter().enumerate() {
            match check {
                Check::Holds(proof) if own.contains(&place) => verified.proofs.push(*proof),
                Check::Holds(proof) => verified.previous.push(*proof),
                Check::Not | Check::Underway => verified.unchecked.push(place),
            }
        }
        Ok(verified)
    }

    /// Where the proofs stand that the caller asks for. When there is none, the error says how
    /// close the nearest came.
    fn own(&self) -> Result<Vec<usize>, ProofError> {
        let expected = self.options.expected_controller;
        let mut own = Vec::new();
        let mut other_purpose = None;
        let mut unsupported = None;
        for (place, proof) in self.proofs.iter().enumerate() {
            let method = text(proof, "verificationMethod");
            if method.map(controller_of) != Some(expected) {
                continue;
            }
            match suite_of(proof) {
                Err(error) => unsupported = unsupported.or(Some(error)),
                Ok(_) if text(proof, "proofPurpose") != Some(self.options.purpose.property()) => {
                    other_purpose = Some(ProofError::WrongPurpose);
                },
                Ok(_) => own.push(place),
            }
        }
        if own.is_empty() {
            return Err(other_purpose
                .or(unsupported)
                .unwrap_or_else(|| ProofError::NoProofBy(expected.to_owned())));
        }
        Ok(own)
    }

    fn check(&mut self, place: usize) -> Result<(), ProofError> {
        match self.checks[place] {
            Check::Holds(_) => return Ok(()),
            Check::Underway => return Err(ProofError::CircularProofs),
            Check::Not => {},
        }
        self.checks[place] = Check::Underway;
        let stated = Stated::read(&self.proofs[place])?;
        stated.as_expected_before(self.options)?;
        let mut earlier = Vec::with_capacity(stated.previous.len());
        for id in &stated.previous {
            let place = *self
                .places
                .get(id)
                .ok_or_else(|| ProofError::MissingPreviousProof(id.clone()))?;
            self.check(place)
                .map_err(|error| ProofError::Previous(id.clone(), Box::new(error)))?;
            earlier.push(place);
        }
        earlier.sort_unstable();
        let proof = self.signature(place, stated, &earlier)?;
        self.checks[place] = Check::Holds(Box::new(proof));
        Ok(())
    }

    fn signature(
        &mut self,
        place: usize,
        stated: Stated,
        earlier: &[usize],
    ) -> Result<VerifiedProof, ProofError> {
        let method = stated.method.as_str();
        let resolved = self.resolve(method, &stated)?;
        let key = Key::new(stated.suite, &resolved.key)?;
        let hash = key.hash();

        let mut document = self.document.clone();
        if !earlier.is_empty() {
            let earlier = earlier.iter().map(|&place| self.proofs[place].clone());
            let earlier = earlier.map(Value::Object).collect();
            document.insert("proof".into(), Value::Array(earlier));
        }
        let mut configuration = self.proofs[place].clone();
        configuration.remove("proofValue");
        let form = stated.suite.form();
        let (canonical_proof, canonical_document) = match form {
            Form::Json => {
                json::share_context(&mut document, &configuration)?;
                (
                    json::canonical(&configuration)?,
                    json::canonical(&document)?,
                )
            },
            Form::Rdf => self.statements(&document, configuration, &stated, hash)?,
        };
        let proof_hash = digest(hash, &canonical_proof);
        let document_hash = digest(hash, &canonical_document);
        let signed = [proof_hash.as_slice(), &document_hash].concat();
        key.verify(&signed, &stated.signature)?;

        let document = Value::Object(document);
        if form == Form::Rdf {
            self.require_lossless(&document, &canonical_document, !earlier.is_empty(), hash)?;
        }
        Ok(VerifiedProof {
            place,
            id: stated.id.map(|id| id.into_string().to_string()),
            suite: stated.suite,
            purpose: stated.purpose,
            controller: resolved.controller,
            verification_method: resolved.id,
            created: stated.created,
            expires: stated.expires,
            previous: stated.previous.into_iter().collect(),
            document,
            canonical_document,
            canonical_proof,
            document_hash,
            proof_hash,
            signature: stated.signature,
        })
    }

    fn resolve(
        &self,
        method: &str,
        stated: &Stated,
    ) -> Result<crate::identity::ResolvedVerificationMethod, ProofError> {
        let controller = controller_of(method);
        let given = self
            .controllers
            .iter()
            .find(|document| document.get("id").and_then(Value::as_str) == Some(controller));
        let derived;
        let document = match given {
            Some(document) => document,
            None if controller.starts_with("did:key:") => {
                derived = did_key_document(controller).map_err(ProofError::Identity)?;
                &derived
            },
            None => return Err(ProofError::ControllerNeeded(controller.to_owned())),
        };
        let now = self.options.now_ms;
        resolve_verification_method(document, controller, method, stated.purpose, now)
            .map_err(ProofError::Identity)
    }

    fn statements(
        &mut self,
        document: &Map<String, Value>,
        mut configuration: Proof,
        stated: &Stated,
        hash: CanonHash,
    ) -> Result<(String, String), ProofError> {
        let context = document
            .get("@context")
            .filter(|context| !context.is_null())
            .ok_or(ProofError::MissingContext)?;
        // The document's context counts. Another one in the proof would be neither read nor signed.
        if configuration
            .insert("@context".into(), context.clone())
            .is_some_and(|own| own != *context)
        {
            return Err(ProofError::ContextMismatch);
        }
        let quads = self.transform.rdf(&configuration)?;
        if !stated.is_stated_by(&quads) {
            return Err(ProofError::InvalidProofConfiguration);
        }
        let proof = self.transform.canonicalize(&quads, hash)?;
        let quads = self.transform.rdf(document)?;
        Ok((proof, self.transform.canonicalize(&quads, hash)?))
    }

    /// What JSON-LD drops was not signed (Data Integrity 2.4.3). The document itself is looked
    /// through once, and the proofs that a later one was made over with that later one.
    fn require_lossless(
        &mut self,
        document: &Value,
        canonical: &str,
        chained: bool,
        hash: CanonHash,
    ) -> Result<(), ProofError> {
        if chained {
            let within = Some("proof");
            self.transform.claims(document, within, canonical, hash)?;
        }
        if self.lossless {
            return Ok(());
        }
        if chained {
            let quads = self.transform.rdf(&self.document)?;
            let canonical = self.transform.canonicalize(&quads, hash)?;
            let document = Value::Object(self.document.clone());
            self.transform.claims(&document, None, &canonical, hash)?;
        } else {
            self.transform.claims(document, None, canonical, hash)?;
        }
        self.lossless = true;
        Ok(())
    }
}
