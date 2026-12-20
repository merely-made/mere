use eidetic::pack::{LensBody, Multihash, PackHeader, PackKind, Pin, VocabularyBody};
use eidetic::schema::{Hash, HashFn};

use super::load::{Diagnostic, Limits, LoadRefusal};
use super::resolve::PackSource;

pub const PIN_HASH: HashFn = HashFn::Blake3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodedPack {
    pub header: PackHeader,
    pub pin: Pin,
    pub vocabulary: Option<VocabularyBody>,
    pub lens: Option<LensBody>,
    pub canonical: Vec<u8>,
}

pub fn decode(
    requested: &str,
    canonical: &[u8],
    limits: &Limits,
) -> Result<DecodedPack, LoadRefusal> {
    if canonical.len() > limits.max_pack_bytes {
        return Err(LoadRefusal::Limit {
            limit: "pack bytes",
            max: limits.max_pack_bytes,
        });
    }
    let refuse = |error| LoadRefusal::Decode {
        pack: requested.to_string(),
        error,
    };
    let header = PackHeader::from_canonical(canonical).map_err(refuse)?;
    let pin = Pin {
        id: header.id.clone(),
        version: header.version.clone(),
        digest: Multihash(Hash::digest(PIN_HASH, canonical)),
    };
    let vocabulary = header.vocabulary().map_err(refuse)?;
    let lens = header.lens().map_err(refuse)?;
    Ok(DecodedPack {
        header,
        pin,
        vocabulary,
        lens,
        canonical: canonical.to_vec(),
    })
}

pub fn declare_and_verify(
    pack: &DecodedPack,
    source: &dyn PackSource,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<(), LoadRefusal> {
    verify_declarations(pack, source, diagnostics, false, false)
}

pub(crate) fn verify_declarations(
    pack: &DecodedPack,
    source: &dyn PackSource,
    diagnostics: &mut Vec<Diagnostic>,
    read_shapes: bool,
    read_rules: bool,
) -> Result<(), LoadRefusal> {
    let id = &pack.header.id;
    for term in pack.vocabulary.iter().flat_map(|v| &v.terms) {
        if !pack
            .header
            .provides
            .iter()
            .any(|ns| term.iri.starts_with(ns.as_str()))
        {
            return Err(LoadRefusal::Undeclared {
                pack: id.clone(),
                term: term.iri.clone(),
            });
        }
        if let Some(handler) = &term.handler
            && !source.handler_known(handler)
        {
            return Err(LoadRefusal::UnknownHandler {
                pack: id.clone(),
                term: term.iri.clone(),
                handler: handler.clone(),
            });
        }
    }
    for kind in &pack.header.kind {
        if !matches!(kind, PackKind::Vocabulary | PackKind::Lens)
            && !(read_shapes && *kind == PackKind::Shapes)
            && !(read_rules && *kind == PackKind::Rules)
        {
            diagnostics.push(Diagnostic::NotYetInterpreted {
                pack: id.clone(),
                what: format!("the {kind:?} body"),
            });
        }
    }
    Ok(())
}
