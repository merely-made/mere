use std::collections::{BTreeMap, BTreeSet, VecDeque};

use eidetic::pack::{
    Admission, Origin, Pin, Refusal, Requirement, Selection, Verdict, verify_envelope,
};
use eidetic::schema::TrustEnvelope;

use super::lens::AdmittedAs;
use super::load::{Limits, LoadRefusal};
use super::owl2rl::{OWL2_RL_PACK, OWL2_RL_PACK_ID};
use super::pack::{DecodedPack, decode};
use super::rdfs::{RDFS_PACK, RDFS_PACK_01, RDFS_PACK_ID};

#[derive(Clone, Debug)]
pub struct Offered {
    pub canonical: Vec<u8>,
    pub envelope: TrustEnvelope,
    pub origin: Origin,
}

pub trait PackSource {
    fn offer(&self, id: &str) -> Vec<Offered>;
    fn handler_known(&self, id: &str) -> bool;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackRef {
    Core,
    Select(Selection),
    Pinned(Pin),
}

pub fn satisfies(version: &str, bound: &str) -> bool {
    let (Ok(v), Ok(req)) = (
        semver::Version::parse(version),
        semver::VersionReq::parse(&format!("^{bound}")),
    ) else {
        return false;
    };
    req.matches(&v)
}

#[derive(Clone, Debug)]
pub(crate) struct Chosen {
    pub pack: DecodedPack,
    pub admitted: AdmittedAs,
}

pub(crate) struct Resolution {
    pub packs: Vec<Chosen>,
    pub lens: String,
    pub capabilities: BTreeSet<String>,
}

pub(crate) type AdmitOffer<'a> = dyn Fn(&str, &Verdict, Origin) -> Result<Admission, Refusal> + 'a;

struct Resolver<'a> {
    source: &'a dyn PackSource,
    admit_offer: &'a AdmitOffer<'a>,
    limits: &'a Limits,
    chosen: BTreeMap<String, Chosen>,
    edges: BTreeMap<String, BTreeSet<String>>,
    capabilities: BTreeSet<String>,
}

pub(crate) fn resolve(
    lens: &PackRef,
    core: DecodedPack,
    source: &dyn PackSource,
    admit_offer: &AdmitOffer<'_>,
    limits: &Limits,
    saved_rdfs: Option<&Pin>,
) -> Result<Resolution, LoadRefusal> {
    let core_id = core.header.id.clone();
    let mut r = Resolver {
        source,
        admit_offer,
        limits,
        chosen: BTreeMap::new(),
        edges: BTreeMap::new(),
        capabilities: BTreeSet::new(),
    };
    let admitted = r.admit(&core, &TrustEnvelope::self_asserted(), Origin::Local)?;
    r.chosen.insert(
        core_id.clone(),
        Chosen {
            pack: core,
            admitted,
        },
    );
    let lens_id = match lens {
        PackRef::Core => core_id.clone(),
        PackRef::Select(s) => r.require("the caller", &s.pack, &s.version)?,
        PackRef::Pinned(pin) => r.pinned(pin)?,
    };
    let lens_pack = &r.chosen[&lens_id].pack;
    let Some(body) = &lens_pack.lens else {
        return Err(LoadRefusal::NotALens { pack: lens_id });
    };
    let entailed = [
        (body.entail.rdfs, RDFS_PACK_ID),
        (body.entail.owl2_rl, OWL2_RL_PACK_ID),
    ];
    let mut queue: VecDeque<(String, Requirement)> = body
        .select
        .iter()
        .map(|s| {
            let req = Requirement::Pack {
                pack: s.pack.clone(),
                version: s.version.clone(),
            };
            (lens_id.clone(), req)
        })
        .collect();
    // An implicit selection made by an older engine carries no version
    // bound in the lens. Reopening must still reproduce its exact pin.
    if entailed[0].0 {
        if let Some(pin) = saved_rdfs {
            r.pinned(pin)?;
        }
        for (from, requirement) in &queue {
            if let Requirement::Pack { pack, version } = requirement
                && pack == RDFS_PACK_ID
            {
                r.require(from, pack, version)?;
            }
        }
    }
    for (_, embedded) in entailed.into_iter().filter(|(on, _)| *on) {
        if r.chosen.contains_key(embedded) {
            r.edges
                .entry(lens_id.clone())
                .or_default()
                .insert(embedded.to_owned());
            continue;
        }
        let (pack, offer) = r
            .decoded(embedded)?
            .pop()
            .expect("the embedded entailment offer");
        let id = r.choose(pack, &offer)?;
        r.edges.entry(lens_id.clone()).or_default().insert(id);
    }
    let mut expanded = BTreeSet::new();
    let mut pending: Vec<String> = r.chosen.keys().cloned().collect();
    loop {
        for id in pending.drain(..) {
            if expanded.insert(id.clone()) {
                let reqs = r.chosen[&id].pack.header.requires.clone();
                queue.extend(reqs.into_iter().map(|q| (id.clone(), q)));
            }
        }
        let Some((from, req)) = queue.pop_front() else {
            break;
        };
        match req {
            Requirement::Capability { capability } => {
                r.capabilities.insert(capability);
            },
            Requirement::Pack { pack, version } => {
                let to = r.require(&from, &pack, &version)?;
                r.edges.entry(from).or_default().insert(to.clone());
                pending.push(to);
            },
        }
    }
    let order = order(&core_id, &r.chosen, &r.edges)?;
    let mut chosen = r.chosen;
    let packs = order.iter().filter_map(|id| chosen.remove(id)).collect();
    Ok(Resolution {
        packs,
        lens: lens_id,
        capabilities: r.capabilities,
    })
}

impl Resolver<'_> {
    fn require(&mut self, from: &str, id: &str, bound: &str) -> Result<String, LoadRefusal> {
        if let Some(held) = self.chosen.get(id) {
            let version = &held.pack.header.version;
            if satisfies(version, bound) {
                return Ok(id.to_string());
            }
            let offered = self.decoded(id)?;
            if offered
                .iter()
                .any(|(p, _)| satisfies(&p.header.version, bound))
            {
                return Err(LoadRefusal::TwoVersions {
                    pack: id.to_string(),
                    versions: [version.clone(), bound.to_string()],
                });
            }
            return Err(unsatisfied(from, id, bound));
        }
        let mut matching: Vec<_> = self
            .decoded(id)?
            .into_iter()
            .filter(|(p, _)| satisfies(&p.header.version, bound))
            .collect();
        matching.sort_by_key(|(p, _)| std::cmp::Reverse(version_of(p)));
        let Some((best, offer)) = matching.first() else {
            return Err(unsatisfied(from, id, bound));
        };
        if matching
            .iter()
            .any(|(p, _)| p.header.version == best.header.version && p.pin != best.pin)
        {
            return Err(LoadRefusal::Ambiguous {
                pack: id.to_string(),
                version: best.header.version.clone(),
            });
        }
        self.choose(best.clone(), offer)
    }

    fn pinned(&mut self, pin: &Pin) -> Result<String, LoadRefusal> {
        if let Some(held) = self.chosen.get(&pin.id) {
            return if held.pack.pin == *pin {
                Ok(pin.id.clone())
            } else {
                Err(LoadRefusal::DigestMismatch { pin: pin.clone() })
            };
        }
        let found = self
            .decoded(&pin.id)?
            .into_iter()
            .find(|(p, _)| p.pin == *pin);
        let (pack, offer) =
            found.ok_or_else(|| LoadRefusal::DigestMismatch { pin: pin.clone() })?;
        self.choose(pack, &offer)
    }

    fn choose(&mut self, pack: DecodedPack, offer: &Offered) -> Result<String, LoadRefusal> {
        if self.chosen.len() >= self.limits.max_packs {
            return Err(LoadRefusal::Limit {
                limit: "packs",
                max: self.limits.max_packs,
            });
        }
        let admitted = self.admit(&pack, &offer.envelope, offer.origin)?;
        let id = pack.header.id.clone();
        self.chosen.insert(id.clone(), Chosen { pack, admitted });
        Ok(id)
    }

    fn decoded(&self, id: &str) -> Result<Vec<(DecodedPack, Offered)>, LoadRefusal> {
        let local = |bytes: &[u8]| Offered {
            canonical: bytes.to_vec(),
            envelope: TrustEnvelope::self_asserted(),
            origin: Origin::Local,
        };
        let offers = match id {
            RDFS_PACK_ID => vec![local(RDFS_PACK_01), local(RDFS_PACK)],
            OWL2_RL_PACK_ID => vec![local(OWL2_RL_PACK)],
            _ => self.source.offer(id),
        };
        offers
            .into_iter()
            .map(|offer| {
                let pack = decode(id, &offer.canonical, self.limits)?;
                if pack.header.id != id {
                    return Err(LoadRefusal::WrongId {
                        requested: id.to_string(),
                        found: pack.header.id,
                    });
                }
                Ok((pack, offer))
            })
            .collect()
    }

    fn admit(
        &self,
        pack: &DecodedPack,
        envelope: &TrustEnvelope,
        origin: Origin,
    ) -> Result<AdmittedAs, LoadRefusal> {
        let verdict = verify_envelope(&pack.canonical, envelope);
        match (self.admit_offer)(&pack.header.id, &verdict, origin) {
            Ok(Admission::Release) => Ok(AdmittedAs::Release),
            Ok(Admission::Reviewed(key)) => Ok(AdmittedAs::Reviewed {
                signer: key.to_bytes().iter().map(|b| format!("{b:02x}")).collect(),
            }),
            Ok(Admission::Local) => Ok(AdmittedAs::Local),
            Err(refusal) => Err(LoadRefusal::Trust {
                pack: pack.header.id.clone(),
                refusal,
            }),
        }
    }
}

fn version_of(pack: &DecodedPack) -> semver::Version {
    semver::Version::parse(&pack.header.version).unwrap_or(semver::Version::new(0, 0, 0))
}

fn unsatisfied(from: &str, id: &str, bound: &str) -> LoadRefusal {
    LoadRefusal::Unsatisfied {
        pack: id.to_string(),
        version: bound.to_string(),
        required_by: from.to_string(),
    }
}

fn order(
    core: &str,
    chosen: &BTreeMap<String, Chosen>,
    edges: &BTreeMap<String, BTreeSet<String>>,
) -> Result<Vec<String>, LoadRefusal> {
    let mut out = vec![core.to_string()];
    let mut done: BTreeSet<&str> = BTreeSet::from([core]);
    let ready = |id: &str, done: &BTreeSet<&str>| {
        edges
            .get(id)
            .is_none_or(|tos| tos.iter().all(|t| done.contains(t.as_str())))
    };
    while let Some(next) = chosen
        .keys()
        .find(|id| !done.contains(id.as_str()) && ready(id, &done))
    {
        done.insert(next);
        out.push(next.clone());
    }
    if out.len() < chosen.len() {
        let packs = chosen
            .keys()
            .filter(|k| !done.contains(k.as_str()))
            .cloned()
            .collect();
        return Err(LoadRefusal::Cycle { packs });
    }
    Ok(out)
}
