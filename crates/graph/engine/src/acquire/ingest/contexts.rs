use std::sync::{LazyLock, OnceLock};

use mere_jsonld::{ContextError, ContextSource, RemoteDocument};
use serde_json::Value;

use super::*;

#[cfg(feature = "bundled-contexts")]
const SECURITY: [(&str, &[u8]); 3] = [
    (
        "https://w3id.org/security/data-integrity/v2",
        include_bytes!("../../../assets/data-integrity-v2.jsonld"),
    ),
    (
        "https://w3id.org/security/multikey/v1",
        include_bytes!("../../../assets/multikey-v1.jsonld"),
    ),
    (
        "https://w3id.org/security/jwk/v1",
        include_bytes!("../../../assets/jwk-v1.jsonld"),
    ),
];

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
        static MINIMAL: LazyLock<ContextCache> =
            LazyLock::new(|| ContextCache::new().with(MERE_CONTEXT_URL, MERE_MINIMAL_CONTEXT));
        MINIMAL.clone()
    }

    /// The contexts that come with Mere. All callers share one, so each context is read once.
    pub fn full() -> Self {
        static FULL: LazyLock<ContextCache> = LazyLock::new(|| {
            #[allow(unused_mut)]
            let mut cache = ContextCache::minimal();
            #[cfg(feature = "bundled-contexts")]
            {
                for (iri, bytes) in SECURITY {
                    cache.hold(&[iri], bytes.to_vec());
                }
                cache.hold(SCHEMA_ORG_URLS, SCHEMA_ORG_CONTEXT.into());
                cache.hold(ACTIVITYSTREAMS_URLS, ACTIVITYSTREAMS_CONTEXT.into());
                cache.hold(DUBLIN_CORE_URLS, DUBLIN_CORE_CONTEXT.into());
            }
            cache
        });
        FULL.clone()
    }

    /// Adds a context. What this cache shares with its clones is read again, so keep the result for several documents.
    /// A replacement for a pinned security context must match it byte for byte, or the URL becomes unavailable.
    pub fn with(mut self, url: impl Into<String>, document: impl Into<Vec<u8>>) -> Self {
        let url = url.into();
        let bytes = document.into();
        #[cfg(feature = "bundled-contexts")]
        if SECURITY
            .iter()
            .any(|&(iri, pinned)| url == iri && bytes != pinned)
        {
            Arc::make_mut(&mut self.documents).remove(&url);
            self.processed = Default::default();
            return self;
        }
        self.hold(&[url], bytes);
        self
    }

    fn hold(&mut self, urls: &[impl AsRef<str>], bytes: Vec<u8>) {
        let held = Arc::new(Held {
            bytes,
            parsed: OnceLock::new(),
        });
        let urls = urls
            .iter()
            .map(|url| (url.as_ref().to_owned(), held.clone()));
        Arc::make_mut(&mut self.documents).extend(urls);
        // Another document could have had one of these addresses
        self.processed = Default::default();
    }

    /// The same contexts for documents that together may only ask for so many definitions of terms.
    pub(crate) fn within(&self, budget: &Arc<AtomicUsize>) -> Self {
        Self {
            budget: Some(Arc::clone(budget)),
            ..self.clone()
        }
    }

    /// A parser that asks [`offline_loader`] for each of these contexts once.
    pub(crate) fn parser(&self) -> JsonLdParser {
        let parser = JsonLdParser::new().with_context_cache(self.processed.clone());
        match &self.budget {
            Some(budget) => parser.with_context_budget(Arc::clone(budget)),
            None => parser,
        }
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

    pub(crate) fn get(&self, url: &str) -> Option<&[u8]> {
        self.documents.get(url).map(|held| held.bytes.as_slice())
    }
}

pub fn is_bundled_context(url: &str) -> bool {
    #[cfg(feature = "bundled-contexts")]
    {
        SCHEMA_ORG_URLS.contains(&url)
            || ACTIVITYSTREAMS_URLS.contains(&url)
            || DUBLIN_CORE_URLS.contains(&url)
            || SECURITY.iter().any(|&(iri, _)| iri == url)
    }
    #[cfg(not(feature = "bundled-contexts"))]
    {
        let _ = url;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dataset::View;
    use crate::formats::parse::parse_jsonld;

    #[cfg(feature = "bundled-contexts")]
    const PAGE: &[u8] = br#"{"@context": "https://schema.org", "name": "a"}"#;

    fn predicates(contexts: ContextCache, document: &[u8]) -> Vec<String> {
        let dataset = parse_jsonld(document, contexts, None, Default::default()).unwrap();
        let quads = dataset.quads(View::Live);
        quads
            .map(|quad| quad.predicate.into_string().to_string())
            .collect()
    }

    #[cfg(feature = "bundled-contexts")]
    #[test]
    fn every_caller_shares_what_has_been_read() {
        assert_eq!(
            predicates(ContextCache::full(), PAGE),
            ["http://schema.org/name"]
        );
        let again = ContextCache::full()
            .parser()
            .for_slice(PAGE)
            .with_load_document_callback(|url, _| Err(format!("{url} is asked for again").into()));
        assert_eq!(again.map(|quad| quad.unwrap()).count(), 1);
    }

    #[test]
    fn another_document_at_an_address_counts() {
        let document = br#"{"@context": "http://c/", "a": "o"}"#;
        let with = |to: &str| {
            let context = format!(r#"{{"@context": {{"a": "{to}"}}}}"#);
            ContextCache::minimal().with("http://c/", context)
        };
        let one = with("http://v/1");
        assert_eq!(predicates(one.clone(), document), ["http://v/1"]);
        let other = one
            .clone()
            .with("http://c/", br#"{"@context": {"a": "http://v/2"}}"#);
        assert_eq!(predicates(other, document), ["http://v/2"]);
        assert_eq!(predicates(one, document), ["http://v/1"]);
        assert_eq!(predicates(with("http://v/3"), document), ["http://v/3"]);
    }
}

#[cfg(all(test, feature = "bundled-contexts"))]
#[test]
fn security_contexts_are_available_offline_and_cannot_be_substituted() {
    let full = ContextCache::full();
    for (iri, bytes) in SECURITY {
        assert!(is_bundled_context(iri));
        assert_eq!(full.get(iri), Some(bytes));
        assert!(full.context(iri).unwrap().document["@context"].is_object());
        let mut changed = bytes.to_vec();
        changed.push(b' ');
        let rejected = full.clone().with(iri, changed);
        assert!(rejected.get(iri).is_none());
        assert!(rejected.context(iri).is_err());
        assert_eq!(full.get(iri), Some(bytes));
    }
}
