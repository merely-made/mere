// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Browser half of the document qualification. Only the explicitly exported
//! public store crosses the process boundary. Never import arbitrary keys
//! into IndexedDB or request absent members from the source.
#![cfg(target_arch = "wasm32")]

use eidetic::{
    BlobManifest, ManifestId, MemoryBackend, NoFetcher, Store, TypedPayload,
    bundle::{Bundle, BundleLimits, verify_bundle_closure},
    custody::{CustodyScope, replicate_scoped_bundle},
};
use muniment::IndexedDbBackend;
use pandect::document::{disclose::verify_public, profile::schema};
use std::collections::BTreeMap;
use wasm_bindgen::prelude::*;

type Wire = (ManifestId, BTreeMap<String, Vec<u8>>);
fn err(e: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&e.to_string())
}

fn supported(manifest: &BlobManifest) -> eidetic::Result<()> {
    if manifest.schema == Bundle::schema_ref()
        || [
            "mere.document-header/v1",
            "mere.attributed-context/v1",
            "text/markdown",
            "text/plain",
            "application/n-quads",
            "image/svg+xml",
            "application/json",
        ]
        .iter()
        .any(|s| schema(s) == manifest.schema)
    {
        Ok(())
    } else {
        Err(eidetic::Error::new("unsupported member schema"))
    }
}

async fn store() -> Result<IndexedDbBackend, JsValue> {
    IndexedDbBackend::open("kept-version-receiver", "parts")
        .await
        .map_err(err)
}

#[wasm_bindgen]
pub async fn receive(bytes: Vec<u8>) -> Result<String, JsValue> {
    let (root, rows): Wire = serde_json::from_slice(&bytes).map_err(err)?;
    let mut source = MemoryBackend::default();
    for (k, v) in rows {
        source.put(&k, &v).await.map_err(err)?;
    }
    verify_public(&mut source, root, BundleLimits::default(), &supported)
        .await
        .map_err(err)?;
    replicate_scoped_bundle(
        &mut source,
        None,
        &mut store().await?,
        None,
        CustodyScope::Public,
        root,
        BundleLimits::default(),
        &supported,
    )
    .await
    .map_err(err)?;
    serde_json::to_string(&root).map_err(err)
}

// Re-export only the verified closure, never the whole IndexedDB namespace.
#[wasm_bindgen]
pub async fn send_back(root: String) -> Result<String, JsValue> {
    let id: ManifestId = serde_json::from_str(&root).map_err(err)?;
    let mut db = store().await?.read_only();
    let mut out = MemoryBackend::default();
    replicate_scoped_bundle(
        &mut db,
        None,
        &mut out,
        None,
        CustodyScope::Public,
        id,
        BundleLimits::default(),
        &supported,
    )
    .await
    .map_err(err)?;
    let mut rows = BTreeMap::new();
    for key in out.list("").await.map_err(err)? {
        let bytes = out
            .get(&key)
            .await
            .map_err(err)?
            .ok_or_else(|| err("missing row"))?;
        rows.insert(key, bytes);
    }
    serde_json::to_string(&(id, rows)).map_err(err)
}

// Called from a new browser process. A successful read cannot rely on a
// JS object, the importer, the local file, a private key or a fetcher.
#[wasm_bindgen]
pub async fn reopen(root: String) -> Result<String, JsValue> {
    let id: ManifestId = serde_json::from_str(&root).map_err(err)?;
    let mut db = store().await?.read_only();
    let limits = BundleLimits::default;
    let c = verify_public(&mut db, id, limits(), &supported)
        .await
        .map_err(err)?;
    let clip = c.dependencies.get("clip").ok_or_else(|| err("no clip"))?;
    let nested = verify_bundle_closure(&mut db, &mut NoFetcher, None, *clip, limits(), &supported)
        .await
        .map_err(err)?;
    let body = |name: &str| -> Result<String, JsValue> {
        let mut matches = nested
            .members
            .iter()
            .filter(|m| m.manifest.schema == schema(name));
        let part = matches.next().ok_or_else(|| err(name))?;
        if matches.next().is_some() {
            return Err(err("ambiguous clip member"));
        }
        String::from_utf8(part.bytes.clone()).map_err(err)
    };
    let entry = c
        .working
        .parts
        .get(&c.working.entry)
        .ok_or_else(|| err("no source"))?;
    let text = std::str::from_utf8(&entry.bytes).map_err(err)?;
    let selector: serde_json::Value =
        serde_json::from_str(&body("application/json")?).map_err(err)?;
    let quote = selector["exact"]
        .as_str()
        .ok_or_else(|| err("missing selector"))?;
    if quote.is_empty() || text.matches(quote).count() != 1 {
        return Err(err("unresolved passage"));
    }
    let graph = c
        .context
        .export_rdf(mere::checkpoint::Syntax::NQuads)
        .map_err(err)?;
    let structured = body("application/n-quads")?;
    if structured != graph {
        return Err(err("relationship or attribution differs"));
    }
    Ok(
        serde_json::json!({"source":text,"quote":quote,"image":body("image/svg+xml")?,
        "graph":graph,"identity":c.binding.document})
        .to_string(),
    )
}
