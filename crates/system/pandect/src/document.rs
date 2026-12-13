// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Native source, its accepted baseline, and one frozen RDF selection.
//! Producers own bytes; this profile never parses or executes a document.
use eidetic::{Hash, ManifestId, SchemaRef};
use mere::checkpoint::Context;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

pub mod disclose;
pub mod owner;
pub mod policy;
pub mod profile;
pub mod restore;
pub mod review;

/// Per-domain settings. Missing entries retain the agreed presets.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub triggers: Triggers,
    pub evidence: Profile,
    pub thinning: policy::Thinning,
    pub quota_bytes: Option<u64>,
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Binding {
    pub domain: String,
    pub document: Uuid,
    pub generation: u64,
    pub format: String,
    pub showing: String,
    pub resource: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub schema: SchemaRef,
    #[serde(with = "serde_bytes")]
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Source {
    pub entry: String,
    pub parts: BTreeMap<String, Part>,
}
impl Source {
    pub fn single(schema: SchemaRef, bytes: Vec<u8>) -> Self {
        Self {
            entry: "source".into(),
            parts: BTreeMap::from([("source".into(), Part { schema, bytes })]),
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        if !self.parts.contains_key(&self.entry) || self.parts.keys().any(|k| !valid_path(k)) {
            return Err("missing entry point or unsafe part name".into());
        }
        Ok(())
    }
    pub fn digest(&self) -> Result<Hash, String> {
        self.validate()?;
        let parts: BTreeMap<_, _> = self
            .parts
            .iter()
            .map(|(k, v)| (k, (v.schema, Hash::of(&v.bytes))))
            .collect();
        Ok(Hash::of(
            &eidetic::pack::to_canonical(&("mere.source/v1", &self.entry, parts)).map_err(err)?,
        ))
    }
}

fn valid_path(s: &str) -> bool {
    !s.contains(['\\', ':'])
        && !s.chars().any(char::is_control)
        && s.split('/').all(|c| !matches!(c, "" | "." | ".."))
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Baseline {
    SameAsWorking,
    Distinct(Source),
    NeverSaved,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub enum Kind {
    Resolution,
    Verification,
    Computation,
    Inclusion,
    Lexical,
    Incidental,
    Other(String),
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Evidence {
    pub kind: Kind,
    pub source: Hash,
    pub revision: String,
    pub extractor: String,
    pub version: String,
    pub settings: Vec<u8>,
    pub inputs: BTreeMap<String, Part>,
    pub output: Part,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub revision: String,
    pub selected: BTreeSet<Kind>,
    pub include: BTreeSet<Kind>,
    pub exclude: BTreeSet<Kind>,
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            revision: "mere.evidence/v1".into(),
            selected: BTreeSet::from([
                Kind::Resolution,
                Kind::Verification,
                Kind::Computation,
                Kind::Inclusion,
            ]),
            include: BTreeSet::new(),
            exclude: BTreeSet::new(),
        }
    }
}

impl Profile {
    /// Only previously produced outputs are eligible. None denotes an unavailable
    /// result. Explicit additions cannot turn incidental inference into evidence.
    pub fn select(
        &self,
        outputs: BTreeMap<String, (Kind, Option<Evidence>)>,
        extra: &BTreeSet<String>,
    ) -> Result<BTreeMap<String, Evidence>, String> {
        if extra.iter().any(|x| !outputs.contains_key(x)) {
            return Err("unknown selected output".into());
        }
        let mut selected = BTreeMap::new();
        for (id, (kind, result)) in outputs {
            if extra.contains(&id)
                || (kind != Kind::Incidental
                    && !self.exclude.contains(&kind)
                    && (self.include.contains(&kind) || self.selected.contains(&kind)))
            {
                let result = result.ok_or("selected output unavailable")?;
                if result.kind != kind || kind == Kind::Incidental {
                    return Err("ineligible evidence".into());
                }
                selected.insert(id, result);
            }
        }
        Ok(selected)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Capture {
    pub binding: Binding,
    pub working: Source,
    pub baseline: Baseline,
    pub context: Context,
    pub owned_facets: BTreeMap<String, Part>,
    pub evidence_profile: String,
    pub evidence: BTreeMap<String, Evidence>,
    pub assets: BTreeMap<String, Part>,
    pub dependencies: BTreeMap<String, ManifestId>,
}

impl Capture {
    pub fn validate(&self) -> Result<(), String> {
        let b = &self.binding;
        if b.document.is_nil()
            || b.domain != self.context.scope().domain
            || b.format.is_empty()
            || b.showing.is_empty()
            || self.evidence_profile.is_empty()
        {
            return Err("invalid checkpoint binding".into());
        }
        let digest = self.working.digest()?;
        if let Baseline::Distinct(base) = &self.baseline
            && base.digest()? == digest
        {
            return Err("distinct baseline equals working source".into());
        }
        if self
            .owned_facets
            .keys()
            .chain(self.assets.keys())
            .chain(self.dependencies.keys())
            .chain(self.evidence.keys())
            .any(|k| !valid_path(k))
        {
            return Err("invalid checkpoint member name".into());
        }
        for v in self.evidence.values() {
            if v.source != digest
                || v.kind == Kind::Incidental
                || v.revision != self.context.scope().revision
                || v.version.is_empty()
                || v.extractor.is_empty()
                || v.inputs.keys().any(|k| !valid_path(k))
            {
                return Err("ineligible or stale interpretation".into());
            }
        }
        Ok(())
    }
}

/// Observation, deliberately outside the retained profile.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RecordedRevision {
    pub binding: Binding,
    pub digest: Hash,
    pub local_hint: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub enum Trigger {
    Manual,
    Save,
    BeforeMacro,
    BeforeDestructiveBatch,
    DirtyClose,
    Periodic,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Triggers {
    pub enabled: BTreeSet<Trigger>,
    pub periodic_ms: Option<u64>,
}
impl Default for Triggers {
    fn default() -> Self {
        Self {
            enabled: BTreeSet::from([
                Trigger::Save,
                Trigger::BeforeMacro,
                Trigger::BeforeDestructiveBatch,
                Trigger::DirtyClose,
            ]),
            periodic_ms: None,
        }
    }
}
impl Triggers {
    pub fn due(&self, why: Trigger, dirty: bool, elapsed_ms: u64) -> bool {
        match why {
            Trigger::Manual => true,
            Trigger::Periodic => {
                dirty
                    && self
                        .periodic_ms
                        .is_some_and(|ms| ms > 0 && elapsed_ms >= ms)
            },
            Trigger::DirtyClose => dirty && self.enabled.contains(&why),
            _ => self.enabled.contains(&why),
        }
    }
}

#[cfg(test)]
mod tests;
