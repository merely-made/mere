// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Deliberate export is a new disclosure. Never turn the source bundle
//! into an outgoing one by changing metadata on its manifests.
use super::restore::Historical;
use super::*;
use eidetic::{
    NoFetcher, PrivacyClass, Store, TypedPayload,
    bundle::{Bundle, BundleLimits, verify_bundle_closure},
    custody::{CustodyScope, save_scoped_payload},
};
use mere::checkpoint::{Scope, Syntax};
use oxrdf::Quad;

pub trait Disclosure {
    /// Check the selected revision and destination independently of local read
    /// access. This includes showing, resource, revision and profile identifiers.
    fn header(&self, binding: &Binding, scope: &Scope) -> bool;
    fn redaction(&self) -> crate::graph_codicil::RedactionPolicy {
        Default::default()
    }
    fn dependency(&self, _role: &str, _private: ManifestId, _public: ManifestId) -> bool {
        false
    }
    fn statement(&self, quad: &Quad) -> bool;
    /// Required metadata and context have already passed the checks above.
    /// An unauthorized required member refuses complete export.
    fn member(&self, role: &str, part: &Part) -> bool;
}

/// Reconstruct a self-contained document *after* a caller has authorized
/// and decrypted a version-specific group envelope. The externally bound
/// digest commits to every role, schema and byte. It is not an access grant.
pub fn open_group_copy(bytes: &[u8], digest: Hash) -> Result<Capture, String> {
    let limits = BundleLimits::default();
    if bytes.len() as u64 > limits.max_bytes || Hash::of(bytes) != digest {
        return Err("wrong or oversized document copy".into());
    }
    let (version, parts): (String, BTreeMap<String, Part>) =
        eidetic::pack::from_canonical(bytes).map_err(err)?;
    if version != "mere.group-document/v1" || parts.len() > limits.max_members {
        return Err("unsupported document copy or member limit exceeded".into());
    }
    profile::restore_members(parts, BTreeMap::new())
}

impl Historical {
    /// Exact disclosure into a private group. The returned bytes are clear
    /// input to the version sealer, never an offer or a public manifest.
    pub fn group_copy(&self, policy: &impl Disclosure) -> Result<(Hash, Vec<u8>), String> {
        let c = self.capture();
        if !c.dependencies.is_empty()
            || !policy.header(&c.binding, c.context.scope())
            || c.context.quads().iter().any(|q| !policy.statement(q))
            || c.owned_facets
                .keys()
                .any(|name| !policy.redaction().allows_facet(name))
        {
            return Err("document is not authorized and self-contained".into());
        }
        let parts = c.members()?;
        if !parts.iter().all(|(role, part)| policy.member(role, part)) {
            return Err("required private member".into());
        }
        let bytes = eidetic::pack::to_canonical(&("mere.group-document/v1", parts)).map_err(err)?;
        let digest = Hash::of(&bytes);
        if &open_group_copy(&bytes, digest)? != c {
            return Err("copy differs from reviewed selection".into());
        }
        Ok((digest, bytes))
    }

    /// Derive a new, explicitly reduced selection, never a replacement for
    /// the original root. No historical links survive an identity change.
    /// A caller must review the native text and each requested facet; this
    /// does not strip identifiers the author wrote inside those members.
    pub fn portable_document(
        &self,
        document: Uuid,
        policy: &impl Disclosure,
    ) -> Result<Capture, String> {
        let c = self.capture();
        if document.is_nil() || document == c.binding.document {
            return Err("portable selection needs a new document identity".into());
        }
        let working = self.native(policy)?;
        let identifier = format!("urn:uuid:{document}");
        let domain = "portable.document".to_owned();
        let mut owned_facets = BTreeMap::new();
        for (name, part) in &c.owned_facets {
            if policy.redaction().allows_facet(name)
                && policy.member(&format!("facet/{name}"), part)
            {
                owned_facets.insert(name.clone(), part.clone());
            }
        }
        let selection = Capture {
            binding: Binding {
                document,
                domain: domain.clone(),
                format: c.binding.format.clone(),
                generation: 1,
                showing: identifier.clone(),
                resource: identifier.clone(),
            },
            working,
            baseline: Baseline::NeverSaved,
            context: Context::new(
                Scope {
                    domain,
                    revision: document.to_string(),
                    selection: identifier,
                    history: false,
                    vocabularies: Default::default(),
                },
                [],
                [],
            )?,
            owned_facets,
            assets: Default::default(),
            dependencies: Default::default(),
            evidence: Default::default(),
            evidence_profile: "portable.source-and-facets/v1".into(),
        };
        selection.validate()?;
        Ok(selection)
    }

    /// Issue a reduced capture in fresh public custody. The same closure
    /// and policy checks as an exact disclosure apply to the new dataset.
    pub async fn disclose_portable(
        &self,
        document: Uuid,
        outgoing: &mut dyn Store,
        selection_policy: &impl Disclosure,
        output_policy: &impl Disclosure,
    ) -> Result<ManifestId, String> {
        let selection = self.portable_document(document, selection_policy)?;
        disclose_capture(selection, outgoing, BTreeMap::new(), output_policy).await
    }

    pub fn native(&self, policy: &impl Disclosure) -> Result<Source, String> {
        let capture = self.capture();
        if !policy.header(&capture.binding, capture.context.scope())
            || !capture
                .working
                .parts
                .iter()
                .all(|(k, p)| policy.member(&format!("working/{k}"), p))
        {
            return Err("file disclosure denied".into());
        }
        Ok(capture.working.clone())
    }
    pub fn rdf(&self, syntax: Syntax, policy: &impl Disclosure) -> Result<String, String> {
        let c = self.capture();
        if !policy.header(&c.binding, c.context.scope())
            || !c.context.quads().iter().all(|q| policy.statement(q))
            || !policy.member(
                "context",
                &Part {
                    schema: profile::schema("mere.attributed-context/v1"),
                    bytes: c.context.encode()?,
                },
            )
        {
            return Err("RDF disclosure would omit protected context".into());
        }
        c.context.export_rdf(syntax)
    }

    /// Supply a fresh outgoing store. Never resolve a dependency from a private
    /// locator on the recipient. Nested dependencies must have been explicitly
    /// reissued into outgoing custody and verified before assembly.
    pub async fn disclose(
        &self,
        outgoing: &mut dyn Store,
        public_dependencies: BTreeMap<String, ManifestId>,
        policy: &impl Disclosure,
    ) -> Result<ManifestId, String> {
        disclose_capture(
            self.capture().clone(),
            outgoing,
            public_dependencies,
            policy,
        )
        .await
    }
}

async fn disclose_capture(
    mut selected: Capture,
    outgoing: &mut dyn Store,
    public_dependencies: BTreeMap<String, ManifestId>,
    policy: &impl Disclosure,
) -> Result<ManifestId, String> {
    if !policy.header(&selected.binding, selected.context.scope())
        || !selected.context.quads().iter().all(|q| policy.statement(q))
    {
        return Err("checkpoint disclosure would omit protected context".into());
    }
    if !selected.dependencies.keys().eq(public_dependencies.keys()) {
        return Err("disclosure dependency set differs".into());
    }
    if !selected
        .dependencies
        .iter()
        .all(|(role, private)| policy.dependency(role, *private, public_dependencies[role]))
        || selected
            .owned_facets
            .keys()
            .any(|name| !policy.redaction().allows_facet(name))
    {
        return Err("unverified dependency or private runtime facet".into());
    }
    selected.dependencies = public_dependencies;
    let parts = selected.members()?;
    if !parts.iter().all(|(role, part)| policy.member(role, part)) {
        return Err("required private member".into());
    }
    let mut ids = BTreeMap::new();
    for (role, part) in parts {
        let id = save_scoped_payload(
            outgoing,
            None,
            CustodyScope::Public,
            part.schema,
            &part.bytes,
            PrivacyClass::PublicPortable,
        )
        .await
        .map_err(err)?;
        ids.insert(role, id);
    }
    let b = profile::bundle(selected.binding.document, ids, &selected.dependencies);
    let root = save_scoped_payload(
        outgoing,
        None,
        CustodyScope::Public,
        Bundle::schema_ref(),
        &b.serialize_to_bytes().map_err(err)?,
        PrivacyClass::PublicPortable,
    )
    .await
    .map_err(err)?;
    let verified = verify_public(outgoing, root, BundleLimits::default(), &|_| Ok(())).await?;
    if verified != selected {
        return Err("outgoing checkpoint differs from selection".into());
    }
    Ok(root)
}

/// Open an exported bundle from a fresh store. No producer, decryption key,
/// private locator or network fallback is required. Recipient policy applies
/// to every member, including nested dependencies, before returning a capture.
/// This authenticates the contents against the supplied root, not its issuer.
pub async fn verify_public(
    outgoing: &mut dyn Store,
    root: ManifestId,
    limits: BundleLimits,
    authorize: &dyn Fn(&eidetic::BlobManifest) -> eidetic::Result<()>,
) -> Result<Capture, String> {
    let closure = verify_bundle_closure(outgoing, &mut NoFetcher, None, root, limits, &|m| {
        if m.custody_scope()? == Some(CustodyScope::Public)
            && m.privacy == PrivacyClass::PublicPortable
        {
            authorize(m)
        } else {
            Err(eidetic::Error::new("expected a public outgoing member"))
        }
    })
    .await
    .map_err(err)?;
    let mut bodies = BTreeMap::new();
    for m in closure.members {
        bodies.insert(
            m.manifest.id.store_key(),
            Part {
                schema: m.manifest.schema,
                bytes: m.bytes,
            },
        );
    }
    profile::open(
        bodies
            .get(&root.store_key())
            .ok_or("missing outgoing root")?,
        &bodies,
    )
}
