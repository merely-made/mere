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

impl Historical {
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
        let mut selected = self.capture().clone();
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
