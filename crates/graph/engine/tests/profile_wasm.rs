use eidetic::pack::{NoReview, TrustPolicy};
use identity::Ed25519Keypair;
use mere::model::GraphStratum;
use mere::profile::core::{CORE_PACK_ID, ids};
use mere::profile::lens::AdmittedAs;
use mere::profile::load::{Limits, NoPacks, load};
use mere::profile::resolve::PackRef;

fn core_loads() {
    let policy = TrustPolicy {
        release_key: Ed25519Keypair::from_seed([1; 32]).public_key(),
        review: NoReview,
    };
    let p =
        load(&PackRef::Core, &NoPacks, &policy, &Limits::default()).expect("the core pack loads");
    assert_eq!(p.selection.lens.id, CORE_PACK_ID);
    assert_eq!(p.selection.pins[0].admitted, AdmittedAs::Local);
    assert_eq!(p.terms.len(), ids::TERMS.len());
    let grouped = "https://mere.computer/ns/rel#user-grouped";
    assert_eq!(p.terms.stratum(grouped), GraphStratum::Surface);
    assert_eq!(
        p.terms.stratum("https://foreign.test/p"),
        GraphStratum::Resource
    );
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn the_core_pack_loads() {
    core_loads();
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test::wasm_bindgen_test]
fn the_core_pack_loads() {
    core_loads();
}
