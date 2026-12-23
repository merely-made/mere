use std::sync::{Arc, OnceLock};

use mere_jsonld::{ContextError, ContextSource, RemoteDocument};
use serde_json::Value;

use super::*;

#[derive(Clone)]
pub(super) struct Held {
    bytes: Vec<u8>,
    parsed: OnceLock<Result<Arc<Value>, String>>,
}

impl ContextSource for ContextCache {
    fn context(&self, iri: &str) -> Result<RemoteDocument, ContextError> {
        let held = self.documents.get(iri).ok_or(ContextError::NotSupplied)?;
        let parsed = held.parsed.get_or_init(|| {
            serde_json::from_slice(&held.bytes)
                .map(Arc::new)
                .map_err(|error| error.to_string())
        });
        Ok(RemoteDocument {
            url: iri.to_string(),
            document: parsed.clone().map_err(ContextError::Unreadable)?,
        })
    }
}

impl ContextCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn minimal() -> Self {
        Self::new().with(MERE_CONTEXT_URL, MERE_MINIMAL_CONTEXT)
    }

    pub fn full() -> Self {
        #[allow(unused_mut)]
        let mut cache = Self::minimal();
        #[cfg(feature = "bundled-contexts")]
        {
            cache = cache
                .register(SCHEMA_ORG_URLS, SCHEMA_ORG_CONTEXT)
                .register(ACTIVITYSTREAMS_URLS, ACTIVITYSTREAMS_CONTEXT)
                .register(DUBLIN_CORE_URLS, DUBLIN_CORE_CONTEXT);
        }
        cache
    }

    #[cfg(feature = "bundled-contexts")]
    pub(super) fn register(mut self, urls: &[&str], document: &'static [u8]) -> Self {
        for url in urls {
            self = self.with(*url, document);
        }
        self
    }

    pub fn with(mut self, url: impl Into<String>, document: impl Into<Vec<u8>>) -> Self {
        let held = Held {
            bytes: document.into(),
            parsed: OnceLock::new(),
        };
        Arc::make_mut(&mut self.documents).insert(url.into(), held);
        self
    }

    pub fn revision(&self) -> eidetic::Hash {
        let mut contexts: Vec<_> = self.documents.iter().collect();
        contexts.sort_unstable_by(|(left, _), (right, _)| left.cmp(right));
        let mut identity = b"mere.contexts/1\0".to_vec();
        for (url, held) in contexts {
            identity.extend_from_slice(&(url.len() as u64).to_be_bytes());
            identity.extend_from_slice(url.as_bytes());
            identity.extend(eidetic::Hash::of(&held.bytes).to_multihash_bytes());
        }
        eidetic::Hash::of(&identity)
    }

    pub(super) fn get(&self, url: &str) -> Option<&[u8]> {
        self.documents.get(url).map(|held| held.bytes.as_slice())
    }
}

pub fn is_bundled_context(url: &str) -> bool {
    #[cfg(feature = "bundled-contexts")]
    {
        SCHEMA_ORG_URLS.contains(&url)
            || ACTIVITYSTREAMS_URLS.contains(&url)
            || DUBLIN_CORE_URLS.contains(&url)
    }
    #[cfg(not(feature = "bundled-contexts"))]
    {
        let _ = url;
        false
    }
}
