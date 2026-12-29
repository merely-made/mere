use std::collections::BTreeSet;

use eidetic::pack::{
    Admission, BodyValue, HeaderError, Origin, PackKind, Pin, Refusal, SignerReview, TrustPolicy,
    Verdict,
};
use eidetic::schema::TrustEnvelope;

use super::core::{CORE_PACK, CORE_PACK_ID};
use super::intern::{TermTable, intern};
use super::lens::{LensChoices, ResolvedPin, SelectionRecord, choices};
use super::pack::{decode, verify_declarations};
use super::resolve::{AdmitOffer, Offered, PackRef, PackSource, resolve};

pub const DEFAULT_MAX_RULES: usize = 512;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limits {
    pub max_pack_bytes: usize,
    pub max_packs: usize,
    pub max_terms: usize,
    pub max_rules: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_pack_bytes: 4 << 20,
            max_packs: 64,
            max_terms: 100_000,
            max_rules: DEFAULT_MAX_RULES,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadRefusal {
    Decode { pack: String, error: HeaderError },
    WrongId { requested: String, found: String },
    DigestMismatch { pin: Pin },
    NotALens { pack: String },
    Trust { pack: String, refusal: Refusal },
    Cycle { packs: Vec<String> },
    TwoVersions { pack: String, versions: [String; 2] },
    Unsatisfied {
        pack: String,
        version: String,
        required_by: String,
    },
    Ambiguous { pack: String, version: String },
    Overlap { term: String, packs: [String; 2] },
    Undeclared { pack: String, term: String },
    UnknownHandler {
        pack: String,
        term: String,
        handler: String,
    },
    MissingDefault { pack: String, axis: &'static str },
    Limit { limit: &'static str, max: usize },
    #[cfg(feature = "query")]
    RuleSet {
        iri: String,
        pack: String,
        reason: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Diagnostic {
    UnobservedValue {
        pack: String,
        term: String,
        axis: String,
        value: String,
    },
    UnobservedAxis {
        pack: String,
        term: String,
        axis: String,
    },
    DefaultsIgnored { pack: String },
    UnusedSettlement { term: String, pack: String },
    NotYetInterpreted { pack: String, what: String },
    NestedLensIgnored { pack: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub selection: SelectionRecord,
    pub terms: TermTable,
    pub capabilities: BTreeSet<String>,
    pub lens: LensChoices,
    pub diagnostics: Vec<Diagnostic>,
}

pub fn load<R: SignerReview>(
    lens: &PackRef,
    source: &dyn PackSource,
    policy: &TrustPolicy<R>,
    limits: &Limits,
) -> Result<Profile, LoadRefusal> {
    load_inner(
        lens,
        source,
        &|id, verdict, origin| policy.admit(id, verdict, origin),
        limits,
        false,
        false,
        None,
    )
    .map(|loaded| loaded.shapes.profile)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShapePackBody {
    pub pin: Pin,
    pub provides: Vec<String>,
    pub body: BodyValue,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShapeSelection {
    pub profile: Profile,
    pub packs: Vec<ShapePackBody>,
}

pub fn load_shape_selection<R: SignerReview>(
    lens: &PackRef,
    source: &dyn PackSource,
    policy: &TrustPolicy<R>,
    limits: &Limits,
) -> Result<ShapeSelection, LoadRefusal> {
    load_inner(
        lens,
        source,
        &|id, verdict, origin| policy.admit(id, verdict, origin),
        limits,
        true,
        false,
        None,
    )
    .map(|loaded| loaded.shapes)
}

pub fn load_local_shape_selection(
    bytes: &[u8],
    limits: &Limits,
) -> Result<ShapeSelection, LoadRefusal> {
    let pack = decode("the local pack", bytes, limits)?;
    let source = LocalPack {
        id: &pack.pin.id,
        bytes,
    };
    load_inner(
        &PackRef::Pinned(pack.pin.clone()),
        &source,
        &admit_local,
        limits,
        true,
        false,
        None,
    )
    .map(|loaded| loaded.shapes)
}

pub fn load_local_lens(
    lens: &PackRef,
    source: &dyn PackSource,
    limits: &Limits,
) -> Result<Profile, LoadRefusal> {
    load_inner(lens, source, &admit_local, limits, false, false, None)
        .map(|loaded| loaded.shapes.profile)
}

#[cfg(feature = "query")]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActiveRuleSet {
    pub iri: String,
    pub declaring_pin: Pin,
    pub set: crate::rules::ValidatedRuleSet,
}

#[cfg(feature = "query")]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleShapeSelection {
    pub shapes: ShapeSelection,
    pub rules: Vec<ActiveRuleSet>,
}

#[cfg(feature = "query")]
pub fn load_rule_shape_selection<R: SignerReview>(
    lens: &PackRef,
    source: &dyn PackSource,
    policy: &TrustPolicy<R>,
    limits: &Limits,
) -> Result<RuleShapeSelection, LoadRefusal> {
    let loaded = load_inner(
        lens,
        source,
        &|id, verdict, origin| policy.admit(id, verdict, origin),
        limits,
        true,
        true,
        None,
    )?;
    Ok(RuleShapeSelection {
        shapes: loaded.shapes,
        rules: loaded.rules,
    })
}

#[cfg(feature = "query")]
pub fn load_local_rule_shape_selection(
    bytes: &[u8],
    limits: &Limits,
) -> Result<RuleShapeSelection, LoadRefusal> {
    let pack = decode("the local pack", bytes, limits)?;
    let source = LocalPack {
        id: &pack.pin.id,
        bytes,
    };
    load_local_rule_shape_lens(&PackRef::Pinned(pack.pin.clone()), &source, limits)
}

/// Reopen a saved selection, including lenses that implicitly selected RDFS
/// before 0.2.0. Re-admit every pack and compare the whole canonical record.
/// Pass `false` for `read_rules` when reopening a shapes-only validation.
///
/// # Errors
/// Refuses an invalid pack or a selection that cannot be reproduced exactly.
#[cfg(feature = "query")]
pub fn reopen_local_selection(
    bytes: &[u8],
    expected: &[u8],
    read_rules: bool,
    limits: &Limits,
) -> Result<RuleShapeSelection, LoadRefusal> {
    use super::rdfs::{RDFS_PACK_01, RDFS_PACK_ID};
    let pack = decode("the local pack", bytes, limits)?;
    let source = LocalPack {
        id: &pack.pin.id,
        bytes,
    };
    let lens = PackRef::Pinned(pack.pin.clone());
    let read =
        |pin: Option<&Pin>| load_inner(&lens, &source, &admit_local, limits, true, read_rules, pin);
    let matches = |loaded: &Loaded| {
        loaded
            .shapes
            .profile
            .selection
            .to_canonical()
            .is_ok_and(|value| value == expected)
    };
    let mut loaded = read(None)?;
    if !matches(&loaded) && loaded.shapes.profile.lens.entail.rdfs {
        let legacy = decode(RDFS_PACK_ID, RDFS_PACK_01, limits)?;
        loaded = read(Some(&legacy.pin))?;
    }
    if !matches(&loaded) {
        return Err(LoadRefusal::DigestMismatch { pin: pack.pin });
    }
    Ok(RuleShapeSelection {
        shapes: loaded.shapes,
        rules: loaded.rules,
    })
}

#[cfg(feature = "query")]
pub fn load_local_rule_shape_lens(
    lens: &PackRef,
    source: &dyn PackSource,
    limits: &Limits,
) -> Result<RuleShapeSelection, LoadRefusal> {
    let loaded = load_inner(lens, source, &admit_local, limits, true, true, None)?;
    Ok(RuleShapeSelection {
        shapes: loaded.shapes,
        rules: loaded.rules,
    })
}

#[cfg(feature = "query")]
fn rule_sets(
    active: &[String],
    packs: &[&super::pack::DecodedPack],
    lens: &str,
    max_rules: usize,
) -> Result<Vec<ActiveRuleSet>, LoadRefusal> {
    use std::collections::BTreeMap;

    let mut declarations = BTreeMap::new();
    let mut remaining_rules = max_rules;
    for pack in packs {
        let Some(body) = pack.header.body.get(&PackKind::Rules) else {
            continue;
        };
        let refuse = |iri: &str, reason: &str| LoadRefusal::RuleSet {
            iri: iri.to_owned(),
            pack: pack.pin.id.clone(),
            reason: reason.to_owned(),
        };
        let BodyValue::Map(sets) = body else {
            return Err(refuse("", "expected a map of rule sets"));
        };
        for (iri, body) in sets {
            if oxiri::Iri::parse(iri.as_str()).is_err()
                || !pack.header.provides.iter().any(|ns| iri.starts_with(ns))
            {
                return Err(LoadRefusal::Undeclared {
                    pack: pack.pin.id.clone(),
                    term: iri.clone(),
                });
            }
            let BodyValue::Map(fields) = body else {
                return Err(refuse(iri, "expected a rule set map"));
            };
            let [
                Some(BodyValue::Text(language)),
                Some(BodyValue::Text(revision)),
                Some(BodyValue::Text(text)),
                Some(BodyValue::Bytes(digest)),
            ] = ["language", "revision", "text", "digest"].map(|key| fields.get(key))
            else {
                return Err(refuse(iri, "expected language, revision, text and digest"));
            };
            if fields.len() != 4
                || language != crate::rules::LANGUAGE
                || revision != crate::rules::REVISION
            {
                return Err(refuse(iri, "unsupported rule-set format or draft revision"));
            }
            let set = crate::rules::admit_with_limit(text, Some(iri), remaining_rules).map_err(
                |error| match error {
                    crate::rules::RuleError::RuleLimit { .. } => LoadRefusal::Limit {
                        limit: "rules",
                        max: max_rules,
                    },
                    error => refuse(iri, &error.to_string()),
                },
            )?;
            remaining_rules -= set.rules().len();
            if set.digest().0.to_multihash_bytes() != *digest {
                return Err(refuse(iri, "normalized rule-set digest mismatch"));
            }
            let declared = ActiveRuleSet {
                iri: iri.clone(),
                declaring_pin: pack.pin.clone(),
                set,
            };
            if declarations.insert(iri.as_str(), declared).is_some() {
                return Err(refuse(iri, "rule set has multiple declaring packs"));
            }
        }
    }
    active
        .iter()
        .map(|iri| {
            declarations
                .remove(iri.as_str())
                .ok_or_else(|| LoadRefusal::RuleSet {
                    iri: iri.clone(),
                    pack: lens.to_owned(),
                    reason: "rule set is unresolved".into(),
                })
        })
        .collect()
}

fn admit_local(_: &str, verdict: &Verdict, origin: Origin) -> Result<Admission, Refusal> {
    match (verdict, origin) {
        (Verdict::Unsigned, Origin::Local) => Ok(Admission::Local),
        (Verdict::Broken(step), _) => Err(Refusal::Broken(*step)),
        (Verdict::Trusted(signers), _) => Err(Refusal::UnacceptedSigner(signers.clone())),
        (Verdict::Unsigned, _) => Err(Refusal::Unsigned),
    }
}

struct LocalPack<'a> {
    id: &'a str,
    bytes: &'a [u8],
}

impl PackSource for LocalPack<'_> {
    fn offer(&self, id: &str) -> Vec<Offered> {
        if id != self.id {
            return Vec::new();
        }
        vec![Offered {
            canonical: self.bytes.to_vec(),
            envelope: TrustEnvelope::self_asserted(),
            origin: Origin::Local,
        }]
    }

    fn handler_known(&self, _: &str) -> bool {
        false
    }
}

struct Loaded {
    shapes: ShapeSelection,
    #[cfg(feature = "query")]
    rules: Vec<ActiveRuleSet>,
}

fn load_inner(
    lens: &PackRef,
    source: &dyn PackSource,
    admit_offer: &AdmitOffer<'_>,
    limits: &Limits,
    read_shapes: bool,
    read_rules: bool,
    saved_rdfs: Option<&Pin>,
) -> Result<Loaded, LoadRefusal> {
    let core = decode("the core pack", CORE_PACK, limits)?;
    let resolution = resolve(lens, core, source, admit_offer, limits, saved_rdfs)?;
    let mut diagnostics = Vec::new();
    for chosen in &resolution.packs {
        verify_declarations(
            &chosen.pack,
            source,
            &mut diagnostics,
            read_shapes,
            read_rules,
        )?;
        let id = &chosen.pack.header.id;
        if chosen.pack.lens.is_some() && *id != resolution.lens && *id != CORE_PACK_ID {
            diagnostics.push(Diagnostic::NestedLensIgnored { pack: id.clone() });
        }
    }
    let root = resolution
        .packs
        .iter()
        .find(|c| c.pack.header.id == resolution.lens)
        .map(|c| &c.pack);
    let (lens_pin, body) = match root.and_then(|p| p.lens.as_ref().map(|b| (&p.pin, b))) {
        Some(found) => found,
        None => {
            return Err(LoadRefusal::NotALens {
                pack: resolution.lens,
            });
        },
    };
    let packs: Vec<_> = resolution.packs.iter().map(|c| &c.pack).collect();
    let terms = intern(&packs, body, limits, &mut diagnostics)?;
    let lens = choices(
        &resolution.lens,
        body,
        &mut diagnostics,
        read_shapes,
        read_rules,
    );
    #[cfg(feature = "query")]
    let rules = if read_rules {
        rule_sets(&lens.rules, &packs, &resolution.lens, limits.max_rules)?
    } else {
        Vec::new()
    };
    let selection = SelectionRecord {
        lens: lens_pin.clone(),
        pins: resolution
            .packs
            .iter()
            .map(|c| ResolvedPin {
                pin: c.pack.pin.clone(),
                admitted: c.admitted.clone(),
            })
            .collect(),
    };
    let shapes = if read_shapes {
        resolution
            .packs
            .into_iter()
            .filter_map(|chosen| {
                let mut header = chosen.pack.header;
                let body = header.body.remove(&PackKind::Shapes)?;
                Some(ShapePackBody {
                    pin: chosen.pack.pin,
                    provides: header.provides,
                    body,
                })
            })
            .collect()
    } else {
        Vec::new()
    };
    Ok(Loaded {
        shapes: ShapeSelection {
            profile: Profile {
                selection,
                terms,
                capabilities: resolution.capabilities,
                lens,
                diagnostics,
            },
            packs: shapes,
        },
        #[cfg(feature = "query")]
        rules,
    })
}

#[derive(Clone, Copy, Debug, Default)]
pub struct NoPacks;

impl PackSource for NoPacks {
    fn offer(&self, _id: &str) -> Vec<super::resolve::Offered> {
        Vec::new()
    }
    fn handler_known(&self, _id: &str) -> bool {
        false
    }
}
