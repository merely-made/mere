#![cfg(feature = "data-integrity")]

mod chains;
mod dramatis;
mod made_here;
mod refusals;
mod vectors;

use std::fmt::Write;

use mere::ContextCache;
use mere::identity::proof::{self, ProofError, ProofOptions, Verified};
use serde_json::Value;
use sha2::{Digest, Sha256};

const CONTEXTS: [(&str, &str, &str); 3] = [
    (
        "https://www.w3.org/ns/credentials/v2",
        include_str!("../fixtures/data_integrity/credentials-v2.jsonld"),
        "59955ced6697d61e03f2b2556febe5308ab16842846f5b586d7f1f7adec92734",
    ),
    (
        "https://www.w3.org/ns/credentials/examples/v2",
        include_str!("../fixtures/data_integrity/examples-v2.jsonld"),
        "57393fbc69d6efb9b9b5dc9cb6b9880b0944360abfe2eaf459c9e58cf2279d7c",
    ),
    (
        "https://w3id.org/citizenship/v4rc1",
        include_str!("../fixtures/data_integrity/citizenship-v4rc1.jsonld"),
        "5038c7383afd7ab2158f1b997913a8f60978a0abcf96e0b0d08e29f146d2db1e",
    ),
];

fn contexts() -> ContextCache {
    CONTEXTS
        .into_iter()
        .fold(ContextCache::new(), |cache, (iri, document, digest)| {
            let document = document.replace("\r\n", "\n");
            assert_eq!(hex(&Sha256::digest(document.as_bytes())), digest);
            cache.with(iri, document.into_bytes())
        })
}

fn verify(
    document: &Value,
    controllers: &[Value],
    options: &ProofOptions<'_>,
) -> Result<Verified, ProofError> {
    let document = serde_json::to_vec(document).unwrap();
    proof::verify(&document, controllers, &contexts(), options)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut result, byte| {
        write!(result, "{byte:02x}").unwrap();
        result
    })
}
