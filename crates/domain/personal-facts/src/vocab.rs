use std::sync::LazyLock;

use eidetic::pack::{Origin, Selection, TermKind};
use eidetic::schema::TrustEnvelope;
use mere::profile::intern::{TermId, TermTable};
use mere::profile::load::{Limits, Profile, load_local_lens};
use mere::profile::resolve::{Offered, PackRef, PackSource};

pub static DRAMATIS_PACK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/dramatis_pack.cbor"));

const CORE: u32 = mere::profile::core::ids::TERMS.len() as u32;

pub mod ids {
    use super::CORE;
    use mere::profile::intern::TermId;

    include!(concat!(env!("OUT_DIR"), "/dramatis_ids.rs"));
}

pub const NAMESPACE: &str = "https://mere.computer/ns/dramatis#";

pub(crate) const XSD_DATE: &str = "http://www.w3.org/2001/XMLSchema#date";
pub(crate) const XSD_TIME: &str = "http://www.w3.org/2001/XMLSchema#time";
pub(crate) const XSD_INT: &str = "http://www.w3.org/2001/XMLSchema#int";
pub(crate) const XSD_UNSIGNED_INT: &str = "http://www.w3.org/2001/XMLSchema#unsignedInt";
pub(crate) const XSD_UNSIGNED_LONG: &str = "http://www.w3.org/2001/XMLSchema#unsignedLong";
pub(crate) const RDF_JSON: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#JSON";

struct Bundled;

impl PackSource for Bundled {
    fn offer(&self, id: &str) -> Vec<Offered> {
        if id != ids::PACK_ID {
            return Vec::new();
        }
        vec![Offered {
            canonical: DRAMATIS_PACK.to_vec(),
            envelope: TrustEnvelope::self_asserted(),
            origin: Origin::Local,
        }]
    }

    fn handler_known(&self, _: &str) -> bool {
        false
    }
}

static PROFILE: LazyLock<Profile> = LazyLock::new(|| {
    let lens = PackRef::Select(Selection {
        pack: ids::PACK_ID.to_owned(),
        version: ids::PACK_VERSION.to_owned(),
    });
    load_local_lens(&lens, &Bundled, &Limits::default()).expect("the bundled dramatis pack loads")
});

pub fn profile() -> &'static Profile {
    &PROFILE
}

pub fn terms() -> &'static TermTable {
    &PROFILE.terms
}

pub fn iri(id: TermId) -> &'static str {
    terms().iri(id).expect("a dramatis term id")
}

pub fn predicate(predicate: &str) -> Option<TermId> {
    let id = terms().id(predicate)?;
    let entry = terms().get(id)?;
    (entry.kind == TermKind::Predicate && entry.pack == ids::PACK_ID).then_some(id)
}

pub fn class(class: &str) -> Option<TermId> {
    let id = terms().id(class)?;
    let entry = terms().get(id)?;
    (entry.kind == TermKind::Class && entry.pack == ids::PACK_ID).then_some(id)
}

pub fn in_namespace(iri: &str) -> bool {
    iri.starts_with(NAMESPACE)
}
