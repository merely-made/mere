// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! The loader's entry point (declared-lens §4): strict decode, digest, COSE
//! verdict and policy, resolution, declare-and-verify, interning, hand-off.
//! It does no I/O; refusals and diagnostics are typed data (R8, engine-split
//! D26), each located by pack id and, where one applies, term IRI.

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

/// Bounds on the work a load may do (Stack 8); each is a typed refusal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limits {
    pub max_pack_bytes: usize,
    pub max_packs: usize,
    pub max_terms: usize,
    pub max_rules: usize,
}

impl Default for Limits {
    /// Room for the 1,000-term pack L1 costed, sixty-four packs and a
    /// hundred thousand terms, and 512 rules across the resolved packs.
    fn default() -> Self {
        Self {
            max_pack_bytes: 4 << 20,
            max_packs: 64,
            max_terms: 100_000,
            max_rules: DEFAULT_MAX_RULES,
        }
    }
}

/// Why a load is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadRefusal {
    /// The bytes offered as `pack` are not a canonical `mere.pack/2` document.
    Decode { pack: String, error: HeaderError },
    /// An offer for `requested` is the pack `found`.
    WrongId { requested: String, found: String },
    /// No offered document matches the pin.
    DigestMismatch { pin: Pin },
    /// The lens `pack` has no lens body.
    NotALens { pack: String },
    /// Refused by the trust policy: `Broken`, or unsigned or unaccepted across trust.
    Trust { pack: String, refusal: Refusal },
    /// These packs require each other.
    Cycle { packs: Vec<String> },
    /// `pack` is needed at two incompatible versions: the one held and a bound it misses.
    TwoVersions { pack: String, versions: [String; 2] },
    /// No offered version of `pack` satisfies `version`, required by `required_by`.
    Unsatisfied {
        pack: String,
        version: String,
        required_by: String,
    },
    /// Two offered documents of `pack` share one version.
    Ambiguous { pack: String, version: String },
    /// Two packs declare `term` with different rows and the lens settles neither.
    Overlap { term: String, packs: [String; 2] },
    /// `pack` declares `term` outside every namespace it provides.
    Undeclared { pack: String, term: String },
    /// `pack` names a handler for `term` the host does not know.
    UnknownHandler {
        pack: String,
        term: String,
        handler: String,
    },
    /// The core pack `pack` sets no observed default for `axis` (R2).
    MissingDefault { pack: String, axis: &'static str },
    /// A bound in [`Limits`] was reached.
    Limit { limit: &'static str, max: usize },
    #[cfg(feature = "query")]
    RuleSet {
        iri: String,
        pack: String,
        reason: String,
    },
}

/// Accepted, with a note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Diagnostic {
    /// A chain held no value the engine observes; the core default applies (D32).
    UnobservedValue {
        pack: String,
        term: String,
        axis: String,
        value: String,
    },
    /// An axis the engine does not observe; the row keeps it (D31).
    UnobservedAxis {
        pack: String,
        term: String,
        axis: String,
    },
    /// Defaults outside the core pack are not honoured (D13).
    DefaultsIgnored { pack: String },
    /// A settlement no overlap needed.
    UnusedSettlement { term: String, pack: String },
    /// Something the pack carries that a later phase interprets.
    NotYetInterpreted { pack: String, what: String },
    /// A selected pack is itself a lens; only the root lens's body governs,
    /// so its select, settle and presentation choices are not applied.
    NestedLensIgnored { pack: String },
}

/// The loaded semantic profile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub selection: SelectionRecord,
    pub terms: TermTable,
    /// Capability IRIs the packs require of their environment (D16), for the host.
    pub capabilities: BTreeSet<String>,
    pub lens: LensChoices,
    pub diagnostics: Vec<Diagnostic>,
}

/// Load the lens `lens` over the core pack.
///
/// # Errors
///
/// A [`LoadRefusal`] naming the rule and where.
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
    )
    .map(|loaded| loaded.shapes.profile)
}

/// A shape body from a resolved pack. The pack's bytes, identity and origin
/// have passed the standard loader. Interpret and validate this body before use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShapePackBody {
    pub pin: Pin,
    pub provides: Vec<String>,
    pub body: BodyValue,
}

/// The resolved profile and shape bodies from that same resolution. A shape
/// interpreter needs no second read from the caller's pack source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShapeSelection {
    pub profile: Profile,
    pub packs: Vec<ShapePackBody>,
}

/// Resolve a lens with its shape bodies for a SHACL interpreter.
///
/// # Errors
///
/// A load refusal naming the rule and where.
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
    )
    .map(|loaded| loaded.shapes)
}

/// Resolve a user-selected, unsigned local pack with an exact lens pin.
/// The caller supplies the bytes and the action that establishes local origin.
/// The core and these bytes are the only packs on offer.
///
/// # Errors
///
/// A load refusal naming the rule and where.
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
    )
    .map(|loaded| loaded.shapes)
}

/// Admit a lens from an application's bundled and explicitly selected local packs.
///
/// # Errors
///
/// Returns a refusal for invalid selections or any offer outside unsigned local origin.
pub fn load_local_lens(
    lens: &PackRef,
    source: &dyn PackSource,
    limits: &Limits,
) -> Result<Profile, LoadRefusal> {
    load_inner(lens, source, &admit_local, limits, false, false).map(|loaded| loaded.shapes.profile)
}

/// A validated rule set and the resolved pack that declared it.
#[cfg(feature = "query")]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActiveRuleSet {
    pub iri: String,
    pub declaring_pin: Pin,
    pub set: crate::rules::ValidatedRuleSet,
}

/// Checked rules and the shape-interpreter inputs from one resolution.
#[cfg(feature = "query")]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleShapeSelection {
    pub shapes: ShapeSelection,
    pub rules: Vec<ActiveRuleSet>,
}

#[cfg(feature = "query")]
/// Resolve a pinned lens once and admit its rules for the shape interpreter.
///
/// # Errors
///
/// Refuses invalid packs, missing rule sets and unadmitted rules.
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
    )?;
    Ok(RuleShapeSelection {
        shapes: loaded.shapes,
        rules: loaded.rules,
    })
}

#[cfg(feature = "query")]
/// Resolve a user-selected local lens from its retained canonical bytes.
///
/// # Errors
///
/// Refuses invalid packs, missing rule sets and unadmitted rules.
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

#[cfg(feature = "query")]
/// Resolve a local lens and its authored rule and shape dependencies.
///
/// # Errors
///
/// Refuses invalid packs, missing rule sets and unadmitted rules.
pub fn load_local_rule_shape_lens(
    lens: &PackRef,
    source: &dyn PackSource,
    limits: &Limits,
) -> Result<RuleShapeSelection, LoadRefusal> {
    let loaded = load_inner(lens, source, &admit_local, limits, true, true)?;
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
) -> Result<Loaded, LoadRefusal> {
    let core = decode("the core pack", CORE_PACK, limits)?;
    let resolution = resolve(lens, core, source, admit_offer, limits)?;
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

/// A source that offers nothing and knows no handler: the core pack alone.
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
