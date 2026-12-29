use mere::identity::proof::{ProofError, ProofOptions, Suite};
use serde_json::Value;

use super::{hex, verify};

macro_rules! vector {
    ($name:literal) => {
        (
            $name,
            include_str!(concat!("../fixtures/data_integrity/", $name, ".json")),
        )
    };
}

const VECTORS: [((&str, &str), Suite); 9] = [
    (vector!("eddsa-rdfc-2022"), Suite::EddsaRdfc2022),
    (vector!("eddsa-rdfc-2022-employment"), Suite::EddsaRdfc2022),
    (vector!("eddsa-jcs-2022"), Suite::EddsaJcs2022),
    (vector!("ecdsa-rdfc-2019-p256"), Suite::EcdsaRdfc2019),
    (
        vector!("ecdsa-rdfc-2019-p256-employment"),
        Suite::EcdsaRdfc2019,
    ),
    (vector!("ecdsa-jcs-2019-p256"), Suite::EcdsaJcs2019),
    (vector!("ecdsa-rdfc-2019-p384"), Suite::EcdsaRdfc2019),
    (
        vector!("ecdsa-rdfc-2019-p384-employment"),
        Suite::EcdsaRdfc2019,
    ),
    (vector!("ecdsa-jcs-2019-p384"), Suite::EcdsaJcs2019),
];

#[test]
fn every_published_example_verifies_and_every_step_matches() {
    for ((name, text), suite) in VECTORS {
        let vector: Value = serde_json::from_str(text).unwrap();
        let secured = &vector["securedDocument"];
        let method = secured["proof"]["verificationMethod"].as_str().unwrap();
        let (controller, _) = method.split_once('#').unwrap();
        let verified = verify(secured, &[], &ProofOptions::assertion(controller))
            .unwrap_or_else(|error| panic!("{name}: {error}"));

        let [proof] = verified.proofs.as_slice() else {
            panic!("{name}: {} proofs", verified.proofs.len());
        };
        assert!(verified.previous.is_empty() && verified.unchecked.is_empty());
        assert_eq!((proof.place, proof.suite), (0, suite), "{name}");
        assert_eq!(proof.controller, controller, "{name}");
        assert_eq!(proof.verification_method, method, "{name}");
        let created = secured["proof"]["created"].as_str();
        assert_eq!(proof.created.as_deref(), created, "{name}");
        assert_eq!(proof.document, vector["unsecuredDocument"], "{name}");
        assert_eq!(
            proof.canonical_document, vector["canonicalDocument"],
            "{name}"
        );
        assert_eq!(proof.canonical_proof, vector["canonicalProof"], "{name}");
        assert_eq!(hex(&proof.document_hash), vector["documentHash"], "{name}");
        assert_eq!(hex(&proof.proof_hash), vector["proofHash"], "{name}");
        assert_eq!(hex(&proof.signature), vector["signature"], "{name}");
        if name.contains("p384") {
            let mut damaged = secured.clone();
            let mut signature = proof.signature.clone();
            signature[1] ^= 1;
            damaged["proof"]["proofValue"] =
                Value::String(format!("z{}", bs58::encode(signature).into_string()));
            assert!(
                matches!(
                    verify(&damaged, &[], &ProofOptions::assertion(controller)),
                    Err(ProofError::SignatureMismatch)
                ),
                "{name}"
            );
        }
    }
}
