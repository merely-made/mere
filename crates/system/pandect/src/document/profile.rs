// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Deterministic profile over Eidetic Bundle. The index is private typed
//! metadata. Every address is also visible to the generic closure walker.
use super::*;
use eidetic::{
    TypedPayload,
    bundle::{Bundle, BundleMember},
};

pub const KIND: &str = "mere.document-checkpoint/v1";
const HEADER: &str = "mere.document-header/v1";
const CONTEXT: &str = "mere.attributed-context/v1";

pub fn schema(name: &str) -> SchemaRef {
    SchemaRef::from_id(ManifestId::of_blob(name.as_bytes()))
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
struct SourceIndex {
    entry: String,
    parts: BTreeMap<String, (SchemaRef, Hash)>,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
enum BaseIndex {
    SameAsWorking,
    NeverSaved,
    Distinct(SourceIndex),
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
struct EvidenceIndex {
    kind: Kind,
    source: Hash,
    revision: String,
    extractor: String,
    version: String,
    settings: Vec<u8>,
    inputs: BTreeMap<String, (SchemaRef, Hash)>,
    output: (SchemaRef, Hash),
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
struct Header {
    version: u8,
    binding: Binding,
    working: SourceIndex,
    baseline: BaseIndex,
    graph_revision: String,
    context_profile: u8,
    facets: BTreeMap<String, (SchemaRef, Hash)>,
    assets: BTreeMap<String, (SchemaRef, Hash)>,
    evidence_profile: String,
    evidence: BTreeMap<String, EvidenceIndex>,
    dependencies: BTreeMap<String, ManifestId>,
}

impl Part {
    fn descriptor(&self) -> (SchemaRef, Hash) {
        (self.schema, Hash::of(&self.bytes))
    }
}

type Index = BTreeMap<String, (SchemaRef, Hash)>;
type Parts = BTreeMap<String, Part>;

fn index(parts: &Parts) -> Index {
    parts
        .iter()
        .map(|(k, v)| (k.clone(), v.descriptor()))
        .collect()
}

impl Source {
    fn index(&self) -> SourceIndex {
        SourceIndex {
            entry: self.entry.clone(),
            parts: index(&self.parts),
        }
    }
}
fn collect(parts: &mut Parts, prefix: &str, source: &Parts) {
    for (id, part) in source {
        parts.insert(format!("{prefix}/{id}"), part.clone());
    }
}
impl Capture {
    pub(super) fn members(&self) -> Result<Parts, String> {
        self.validate()?;
        let mut parts = BTreeMap::new();
        collect(&mut parts, "working", &self.working.parts);
        let baseline = match &self.baseline {
            Baseline::SameAsWorking => BaseIndex::SameAsWorking,
            Baseline::NeverSaved => BaseIndex::NeverSaved,
            Baseline::Distinct(base) => {
                collect(&mut parts, "saved-baseline", &base.parts);
                BaseIndex::Distinct(base.index())
            },
        };
        collect(&mut parts, "facet", &self.owned_facets);
        collect(&mut parts, "asset", &self.assets);
        let mut evidence = BTreeMap::new();
        for (id, e) in &self.evidence {
            let key = hex::encode(id);
            collect(&mut parts, &format!("input/{key}"), &e.inputs);
            parts.insert(format!("output/{key}"), e.output.clone());
            evidence.insert(
                id.clone(),
                EvidenceIndex {
                    kind: e.kind.clone(),
                    source: e.source,
                    revision: e.revision.clone(),
                    extractor: e.extractor.clone(),
                    version: e.version.clone(),
                    settings: e.settings.clone(),
                    inputs: index(&e.inputs),
                    output: e.output.descriptor(),
                },
            );
        }
        let header = Header {
            version: 1,
            binding: self.binding.clone(),
            working: self.working.index(),
            baseline,
            graph_revision: self.context.scope().revision.clone(),
            context_profile: 1,
            facets: index(&self.owned_facets),
            assets: index(&self.assets),
            evidence_profile: self.evidence_profile.clone(),
            evidence,
            dependencies: self.dependencies.clone(),
        };
        parts.insert(
            "header".into(),
            Part {
                schema: schema(HEADER),
                bytes: eidetic::pack::to_canonical(&header).map_err(err)?,
            },
        );
        parts.insert(
            "context".into(),
            Part {
                schema: schema(CONTEXT),
                bytes: self.context.encode()?,
            },
        );
        Ok(parts)
    }
}

fn take(parts: &mut Parts, key: &str, expected: (SchemaRef, Hash)) -> Result<Part, String> {
    let part = parts
        .remove(key)
        .ok_or_else(|| format!("missing required member {key}"))?;
    if part.descriptor() != expected {
        return Err(format!("mismatched member {key}"));
    }
    Ok(part)
}
fn unpack(parts: &mut Parts, prefix: &str, index: Index) -> Result<Parts, String> {
    index
        .into_iter()
        .map(|(k, v)| Ok((k.clone(), take(parts, &format!("{prefix}/{k}"), v)?)))
        .collect()
}
fn source(parts: &mut Parts, prefix: &str, source: SourceIndex) -> Result<Source, String> {
    Ok(Source {
        entry: source.entry,
        parts: unpack(parts, prefix, source.parts)?,
    })
}
pub(super) fn restore_members(
    mut parts: Parts,
    dependencies: BTreeMap<String, ManifestId>,
) -> Result<Capture, String> {
    let header = parts.remove("header").ok_or("missing header")?;
    let context = parts.remove("context").ok_or("missing context")?;
    if header.schema != schema(HEADER) || context.schema != schema(CONTEXT) {
        return Err("wrong header or context schema".into());
    }
    let header: Header = eidetic::pack::from_canonical(&header.bytes).map_err(err)?;
    let context = Context::decode(&context.bytes)?;
    if header.version != 1
        || header.context_profile != 1
        || header.dependencies != dependencies
        || header.graph_revision != context.scope().revision
    {
        return Err("unsupported or mismatched checkpoint header".into());
    }
    let mut evidence = BTreeMap::new();
    for (id, e) in header.evidence {
        let key = hex::encode(&id);
        evidence.insert(
            id,
            Evidence {
                kind: e.kind,
                source: e.source,
                revision: e.revision,
                extractor: e.extractor,
                version: e.version,
                settings: e.settings,
                inputs: unpack(&mut parts, &format!("input/{key}"), e.inputs)?,
                output: take(&mut parts, &format!("output/{key}"), e.output)?,
            },
        );
    }
    let c = Capture {
        binding: header.binding,
        context,
        evidence,
        evidence_profile: header.evidence_profile,
        working: source(&mut parts, "working", header.working)?,
        baseline: match header.baseline {
            BaseIndex::SameAsWorking => Baseline::SameAsWorking,
            BaseIndex::NeverSaved => Baseline::NeverSaved,
            BaseIndex::Distinct(base) => {
                Baseline::Distinct(source(&mut parts, "saved-baseline", base)?)
            },
        },
        owned_facets: unpack(&mut parts, "facet", header.facets)?,
        assets: unpack(&mut parts, "asset", header.assets)?,
        dependencies,
    };
    if !parts.is_empty() {
        return Err("undeclared checkpoint member".into());
    }
    c.validate()?;
    Ok(c)
}

pub(super) fn bundle(
    document: Uuid,
    mut ids: BTreeMap<String, ManifestId>,
    dependencies: &BTreeMap<String, ManifestId>,
) -> Bundle {
    for (k, v) in dependencies {
        ids.insert(format!("dependency/{k}"), *v);
    }
    Bundle {
        bundle_kind: KIND.into(),
        bundle_id: document.to_string(),
        description: String::new(),
        members: ids
            .into_iter()
            .map(|(kind, manifest)| BundleMember {
                kind,
                manifest,
                required: true,
                note: None,
            })
            .collect(),
    }
}

pub(super) fn open(root: &Part, members: &BTreeMap<String, Part>) -> Result<Capture, String> {
    if root.schema != Bundle::schema_ref() {
        return Err("not a bundle".into());
    }
    let bundle = Bundle::deserialize_from_bytes(&root.bytes).map_err(err)?;
    if bundle.bundle_kind != KIND || bundle.members.windows(2).any(|p| p[0].kind >= p[1].kind) {
        return Err("unexpected profile or unordered/duplicate member".into());
    }
    let mut parts = BTreeMap::new();
    let mut dependencies = BTreeMap::new();
    for m in bundle.members {
        if !m.required {
            return Err("optional role in required member set".into());
        }
        let p = members
            .get(&m.manifest.store_key())
            .ok_or("missing verified member")?;
        if let Some(name) = m.kind.strip_prefix("dependency/") {
            dependencies.insert(name.to_owned(), m.manifest);
        } else {
            parts.insert(m.kind, p.clone());
        }
    }
    let capture = restore_members(parts, dependencies)?;
    if capture.binding.document.to_string() != bundle.bundle_id {
        return Err("document mismatch".into());
    }
    Ok(capture)
}
