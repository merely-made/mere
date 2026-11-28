// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! The dramatis pack (declared-lens D48): authored in `packs/dramatis.toml`,
//! compiled by build.rs, embedded as canonical bytes and loaded once through
//! Mere's loader as a local, unsigned lens over the core. Facts are written by
//! IRI and matched on the generated ids (D20).

use std::sync::LazyLock;

use eidetic::pack::{Origin, Selection, TermKind};
use eidetic::schema::TrustEnvelope;
use mere::profile::intern::{TermId, TermTable};
use mere::profile::load::{Limits, Profile, load_local_lens};
use mere::profile::resolve::{Offered, PackRef, PackSource};

/// The dramatis pack's canonical CBOR.
pub static DRAMATIS_PACK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/dramatis_pack.cbor"));

/// The core pack interns first, so dramatis ids start after its terms.
const CORE: u32 = mere::profile::core::ids::TERMS.len() as u32;

/// The dramatis terms' dense ids, generated from the pack.
pub mod ids {
    use super::CORE;
    use mere::profile::intern::TermId;

    include!(concat!(env!("OUT_DIR"), "/dramatis_ids.rs"));
}

/// The namespace every dramatis term lives under.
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

/// The core profile with the dramatis pack layered on it, loaded once.
pub fn profile() -> &'static Profile {
    &PROFILE
}

/// The core and dramatis terms.
pub fn terms() -> &'static TermTable {
    &PROFILE.terms
}

/// A dramatis term's IRI.
///
/// # Panics
///
/// When `id` is not a dramatis id.
pub fn iri(id: TermId) -> &'static str {
    terms().iri(id).expect("a dramatis term id")
}

/// The id of `predicate` when the dramatis pack declares it as a predicate.
pub fn predicate(predicate: &str) -> Option<TermId> {
    let id = terms().id(predicate)?;
    let entry = terms().get(id)?;
    (entry.kind == TermKind::Predicate && entry.pack == ids::PACK_ID).then_some(id)
}

/// The id of `class` when the dramatis pack declares it as a class.
pub fn class(class: &str) -> Option<TermId> {
    let id = terms().id(class)?;
    let entry = terms().get(id)?;
    (entry.kind == TermKind::Class && entry.pack == ids::PACK_ID).then_some(id)
}

/// Whether `iri` is in the dramatis namespace, declared or not.
pub fn in_namespace(iri: &str) -> bool {
    iri.starts_with(NAMESPACE)
}
