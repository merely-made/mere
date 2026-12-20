use std::sync::LazyLock;

use super::intern::{TermId, TermTable};
use super::load::{Limits, NoPacks, Profile, load_local_lens};
use super::resolve::PackRef;

pub const CORE_PACK_ID: &str = "https://mere.computer/packs/core";

pub const DECLARATIONS_PACK_ID: &str = "https://mere.computer/packs/declarations";

pub static CORE_PACK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/core_pack.cbor"));

pub mod prefixes {
    include!(concat!(env!("OUT_DIR"), "/core_prefixes.rs"));
}

pub fn expand(curie: &str) -> Option<String> {
    let (prefix, reference) = curie.split_once(':')?;
    if reference.starts_with("//") {
        return None;
    }
    prefixes::PREFIXES
        .iter()
        .find(|(name, _)| *name == prefix)
        .map(|(_, namespace)| format!("{namespace}{reference}"))
}

pub mod ids {
    use super::super::intern::TermId;

    include!(concat!(env!("OUT_DIR"), "/core_ids.rs"));
}

static CORE: LazyLock<Profile> = LazyLock::new(|| {
    load_local_lens(&PackRef::Core, &NoPacks, &Limits::default())
        .expect("the embedded core pack loads")
});

pub fn profile() -> &'static Profile {
    &CORE
}

pub fn terms() -> &'static TermTable {
    &CORE.terms
}

pub fn digest() -> &'static str {
    static DIGEST: LazyLock<String> =
        LazyLock::new(|| CORE.selection.pins[0].pin.digest.0.to_string());
    &DIGEST
}

pub fn iri(id: TermId) -> &'static str {
    ids::TERMS[id.0 as usize].0
}
