//! Records that carry kept versions and their releases between one person's devices.
use super::owner::Retained;
use super::{BTreeMap, Hash, ManifestId, Part, SchemaRef, err};
use catchment::MereBlobRef;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::BTreeSet;
use uuid::Uuid;

pub const ROUTE: &str = "mere/document-checkpoints/history";
pub const SESSION: &str = "mere.document-history/v1";
pub const COMMAND: &str = "mere.document-history.command/v1";
pub const LIST_SCHEMA: &str = "mere.document-history.list/v1";
pub const WIRE_LIMIT: usize = 768 * 1024;
pub const PIECE: usize = 512 * 1024;

/// The BLAKE3 digest naming one stretch of a member's bytes.
pub type Piece = [u8; 32];

pub fn piece(bytes: &[u8]) -> Piece {
    *Hash::of(bytes).as_bytes()
}

/// A retention event under its owner's signature.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kept {
    pub event: Retained,
    #[serde(with = "serde_bytes")]
    pub signature: Vec<u8>,
}

/// A signed release of one named retention event.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Released {
    pub request: Uuid,
    pub retained: Hash,
    #[serde(with = "serde_bytes")]
    pub signature: Vec<u8>,
}

impl Released {
    fn order(&self) -> (&[u8; 32], &[u8]) {
        (self.retained.as_bytes(), &self.signature)
    }

    pub fn message(retained: Hash) -> Result<Vec<u8>, String> {
        eidetic::pack::to_canonical(&("mere.release/v1", retained)).map_err(err)
    }
}

/// The members of a kept version, each named by the digests of its pieces in order.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contents {
    pub members: BTreeMap<String, (SchemaRef, Vec<Hash>)>,
    pub dependencies: BTreeMap<String, ManifestId>,
}

impl Contents {
    pub fn describe(
        parts: &BTreeMap<String, Part>,
        dependencies: BTreeMap<String, ManifestId>,
    ) -> Self {
        let members = parts
            .iter()
            .map(|(name, part)| {
                let pieces = part.bytes.chunks(PIECE).map(Hash::of).collect();
                (name.clone(), (part.schema, pieces))
            })
            .collect();
        Self {
            members,
            dependencies,
        }
    }

    pub fn pieces(&self) -> BTreeSet<Piece> {
        self.members
            .values()
            .flat_map(|(_, pieces)| pieces.iter().map(|hash| *hash.as_bytes()))
            .collect()
    }

    /// Rebuilds the members, refusing any piece that is missing or altered.
    pub fn assemble(
        &self,
        mut read: impl FnMut(Piece) -> Option<Vec<u8>>,
    ) -> Result<BTreeMap<String, Part>, String> {
        let mut total = 0;
        self.members
            .iter()
            .map(|(name, (schema, pieces))| {
                let mut bytes = Vec::new();
                for hash in pieces {
                    let next = read(*hash.as_bytes()).ok_or("a kept body is not on this device yet")?;
                    if Hash::of(&next) != *hash || next.len() > PIECE {
                        return Err("a kept body does not match its record".into());
                    }
                    total += next.len() as u64;
                    if total > eidetic::bundle::BundleLimits::default().max_bytes {
                        return Err("a kept version exceeds the bundle limit".into());
                    }
                    bytes.extend_from_slice(&next);
                }
                Ok((
                    name.clone(),
                    Part {
                        schema: *schema,
                        bytes,
                    },
                ))
            })
            .collect()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub enum Record {
    Kept {
        kept: Kept,
        contents: Contents,
        bodies: Vec<MereBlobRef>,
    },
    Released(Released),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub enum Command {
    /// Offers one piece before the version that names it.
    Body(#[serde(with = "serde_bytes")] Vec<u8>),
    Keep { kept: Kept, contents: Contents },
    Release(Released),
}

/// What a device can show for one record. Bodies are fetched by digest on request.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub enum Entry {
    Kept { kept: Kept, contents: Contents },
    Released(Released),
}

/// `held_here` says whether this device itself can serve every body.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Listed {
    pub entry: Entry,
    pub held_here: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Ledger {
    kept: BTreeMap<Uuid, (Kept, Contents)>,
    released: BTreeMap<Uuid, Vec<Released>>,
    bodies: BTreeMap<Piece, Vec<MereBlobRef>>,
}

impl Ledger {
    /// Folds one record. Order and repetition do not matter; the first claim to an id stands.
    pub fn record(&mut self, persona: [u8; 32], record: Record) -> Result<(), String> {
        match record {
            Record::Kept {
                kept,
                contents,
                bodies,
            } => {
                let claimant = eidetic::custody::CustodyScope::Persona(persona);
                if kept.event.request.claimant != claimant {
                    return Err("a kept version belongs to another person".into());
                }
                let offered: BTreeSet<_> =
                    bodies.iter().map(|b| b.content).collect();
                if offered != contents.pieces() {
                    return Err("a kept version does not name its own bodies".into());
                }
                let id = kept.event.request.id;
                match self.kept.get(&id) {
                    Some((prior, _)) if prior.event != kept.event => {
                        return Err("conflicting kept version".into());
                    },
                    Some(_) => {},
                    None => {
                        self.kept.insert(id, (kept, contents));
                    },
                }
                for body in bodies {
                    let held = self
                        .bodies
                        .entry(body.content)
                        .or_default();
                    if !held.contains(&body) {
                        held.push(body);
                    }
                }
            },
            Record::Released(release) => {
                let held = self.released.entry(release.request).or_default();
                if !held.contains(&release) {
                    held.push(release);
                    held.sort_by(|a, b| a.order().cmp(&b.order()));
                }
            },
        }
        Ok(())
    }

    /// Whether `device` itself offers every body of this version.
    pub fn held_by(&self, id: Uuid, device: [u8; 32]) -> bool {
        self.kept.get(&id).is_some_and(|(_, contents)| {
            contents
                .pieces()
                .into_iter()
                .all(|piece| self.body(piece).iter().any(|b| b.origin_device == device))
        })
    }

    pub fn has_release(&self, release: &Released) -> bool {
        self.released
            .get(&release.request)
            .is_some_and(|held| held.iter().any(|r| r.retained == release.retained))
    }

    fn is_released(&self, kept: &Kept) -> bool {
        self.released
            .get(&kept.event.request.id)
            .is_some_and(|held| {
                kept.event
                    .event()
                    .is_ok_and(|event| held.iter().any(|r| r.retained == event))
            })
    }

    pub fn entries(&self) -> impl Iterator<Item = Entry> + '_ {
        self.kept
            .values()
            .map(|(kept, contents)| Entry::Kept {
                kept: kept.clone(),
                contents: contents.clone(),
            })
            .chain(self.released.values().flatten().cloned().map(Entry::Released))
    }

    pub fn listing(&self, device: [u8; 32]) -> Vec<Listed> {
        self.entries()
            .map(|entry| Listed {
                held_here: match &entry {
                    Entry::Kept { kept, .. } => self.held_by(kept.event.request.id, device),
                    Entry::Released(_) => true,
                },
                entry,
            })
            .collect()
    }

    /// Bodies a version still needs, by digest.
    pub fn wanted(&self) -> BTreeSet<Piece> {
        self.kept
            .values()
            .filter(|(kept, _)| !self.is_released(kept))
            .flat_map(|(_, contents)| contents.pieces())
            .collect()
    }

    pub fn body(&self, piece: Piece) -> &[MereBlobRef] {
        self.bodies.get(&piece).map_or(&[], Vec::as_slice)
    }

    /// Copies no surviving version needs.
    pub fn unwanted(&self) -> Vec<&MereBlobRef> {
        let wanted = self.wanted();
        self.bodies
            .values()
            .flatten()
            .filter(|b| !wanted.contains(&b.content))
            .collect()
    }
}

pub fn pack<T: Serialize>(value: &T) -> Result<Vec<u8>, String> {
    let bytes = eidetic::pack::to_canonical(value).map_err(err)?;
    if bytes.len() > WIRE_LIMIT {
        return Err("document history exceeds its wire limit".into());
    }
    Ok(bytes)
}

pub fn unpack<T: DeserializeOwned + Serialize>(bytes: &[u8]) -> Result<T, String> {
    if bytes.len() > WIRE_LIMIT {
        return Err("document history exceeds its wire limit".into());
    }
    eidetic::pack::from_canonical(bytes).map_err(err)
}

/// The file name a kept version was made from, without its private path.
pub fn file_name(selection: &str) -> Option<&str> {
    let path = selection.split(['?', '#']).next()?;
    path.rsplit('/').next().filter(|name| !name.is_empty())
}
