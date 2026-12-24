use mere::identity::proof::{ProofError, ProofOptions, Verified};
use serde_json::{Value, json};

use super::verify;

const CHAINS: &str = include_str!("../fixtures/data_integrity/proof-sets-and-chains.json");
const FIRST: &str = "urn:uuid:26329423-bec9-4b2e-88cb-a7c7d9dc4544";
const SECOND: &str = "urn:uuid:8cc9022b-6b14-4cf3-8571-74972c5feb54";
const THIRD: &str = "urn:uuid:d94f792a-c546-4d06-b38a-da070ab56c23";

fn example(name: &str) -> Value {
    serde_json::from_str::<Value>(CHAINS).unwrap()[name].take()
}

fn signer(document: &Value, place: usize) -> String {
    let method = document["proof"][place]["verificationMethod"].as_str();
    method.unwrap().split_once('#').unwrap().0.to_owned()
}

fn verify_as(document: &Value, controller: &str) -> Result<Verified, ProofError> {
    verify(document, &[], &ProofOptions::assertion(controller))
}

fn places(verified: &Verified) -> (Vec<usize>, Vec<usize>, Vec<usize>) {
    let place = |proofs: &[mere::identity::proof::VerifiedProof]| {
        proofs.iter().map(|proof| proof.place).collect()
    };
    (
        place(&verified.proofs),
        place(&verified.previous),
        verified.unchecked.clone(),
    )
}

#[test]
fn each_signer_of_a_set_is_checked_alone() {
    let one = example("proofSet1");
    let method = one["proof"]["verificationMethod"].as_str().unwrap();
    let verified = verify_as(&one, method.split_once('#').unwrap().0).unwrap();
    assert_eq!(places(&verified), (vec![0], vec![], vec![]));

    let two = example("proofSet2");
    for (own, other) in [(0, 1), (1, 0)] {
        let verified = verify_as(&two, &signer(&two, own)).unwrap();
        assert_eq!(places(&verified), (vec![own], vec![], vec![other]));
        let proof = &verified.proofs[0];
        assert_eq!(proof.id.as_deref(), two["proof"][own]["id"].as_str());
        assert!(proof.document.get("proof").is_none());

        // Someone else's broken proof is not this signer's.
        let mut altered = two.clone();
        altered["proof"][other]["proofValue"] = two["proof"][own]["proofValue"].clone();
        assert!(verify_as(&altered, &signer(&two, own)).is_ok());
        let broken = verify_as(&altered, &signer(&two, other));
        assert!(matches!(broken, Err(ProofError::SignatureMismatch)));
    }
    let stranger = verify_as(
        &two,
        "did:key:z6MkrJVnaZkeFzdQyMZu1cgjg7k1pZZ6pvBQ7XJPt4swbTQ2",
    );
    assert!(matches!(stranger, Err(ProofError::NoProofBy(_))));
}

#[test]
fn a_chained_proof_brings_the_proofs_that_it_was_made_over() {
    let three = example("proofChain1");
    let verified = verify_as(&three, &signer(&three, 2)).unwrap();
    assert_eq!(places(&verified), (vec![2], vec![0, 1], vec![]));
    assert_eq!(verified.proofs[0].previous, [FIRST, SECOND]);
    let covered = verified.proofs[0].document["proof"].as_array().unwrap();
    assert_eq!(covered[..], three["proof"].as_array().unwrap()[..2]);

    let four = example("proofChain2");
    let verified = verify_as(&four, &signer(&four, 3)).unwrap();
    assert_eq!(places(&verified), (vec![3], vec![0, 1, 2], vec![]));
    let verified = verify_as(&four, &signer(&four, 0)).unwrap();
    assert_eq!(places(&verified), (vec![0], vec![], vec![1, 2, 3]));

    // The order in the document means nothing to the statements that were signed.
    let mut turned = four.clone();
    turned["proof"].as_array_mut().unwrap().reverse();
    let verified = verify_as(&turned, &signer(&four, 3)).unwrap();
    assert_eq!(places(&verified), (vec![0], vec![1, 2, 3], vec![]));
}

#[test]
fn a_chain_is_as_good_as_its_first_link() {
    let four = example("proofChain2");
    let last = signer(&four, 3);

    let mut altered = four.clone();
    altered["proof"][0]["proofValue"] = four["proof"][1]["proofValue"].clone();
    match verify_as(&altered, &last) {
        Err(ProofError::Previous(third, error)) => {
            assert_eq!(third, THIRD);
            assert!(matches!(
                *error,
                ProofError::Previous(first, error)
                    if first == FIRST && matches!(*error, ProofError::SignatureMismatch)
            ));
        },
        other => panic!("{other:?}"),
    }
    let second = verify_as(&altered, &signer(&four, 1)).unwrap();
    assert_eq!(places(&second), (vec![1], vec![], vec![0, 2, 3]));

    let mut altered = four.clone();
    altered["proof"].as_array_mut().unwrap().remove(1);
    assert!(matches!(
        verify_as(&altered, &signer(&four, 2)),
        Err(ProofError::MissingPreviousProof(id)) if id == SECOND
    ));

    // Without the name of a link, the signature is over less than it was made over.
    let mut altered = four.clone();
    altered["proof"][2]["previousProof"] = json!(FIRST);
    assert!(matches!(
        verify_as(&altered, &signer(&four, 2)),
        Err(ProofError::SignatureMismatch)
    ));

    let mut altered = four.clone();
    altered["proof"][0]["previousProof"] = json!(THIRD);
    assert!(circular(verify_as(&altered, &last)));
    let mut altered = four.clone();
    altered["proof"][0]["previousProof"] = json!(FIRST);
    assert!(circular(verify_as(&altered, &signer(&four, 0))));

    let mut altered = four.clone();
    altered["proof"][1]["id"] = json!(FIRST);
    assert!(matches!(
        verify_as(&altered, &last),
        Err(ProofError::RepeatedProofId(id)) if id == FIRST
    ));

    let mut altered = four.clone();
    altered["proof"][0]["cryptosuite"] = json!("bbs-2023");
    let refused = verify_as(&altered, &signer(&four, 2));
    let Err(ProofError::Previous(first, error)) = refused else {
        panic!("{refused:?}");
    };
    assert_eq!(first, FIRST);
    assert!(matches!(*error, ProofError::UnsupportedProof(name) if name == "bbs-2023"));

    let mut options = ProofOptions::assertion(&last);
    options.limits.max_proofs = 3;
    let refused = verify(&four, &[], &options);
    assert!(matches!(refused, Err(ProofError::ProofLimit)));
}

fn circular(refused: Result<Verified, ProofError>) -> bool {
    let mut error = refused.unwrap_err();
    while let ProofError::Previous(_, inner) = error {
        error = *inner;
    }
    matches!(error, ProofError::CircularProofs)
}
