//! What an address that should give JSON-LD has given, by JSON-LD 1.1's API, 9.4 and 9.5. The host sends the request,
//! follows the redirects, and asks its person before it goes to another address.

use super::link::{JSON_LD_CONTEXT_REL, parse_links};
use crate::formats::jsonld::{Error, ErrorCode};

/// The types to ask for, for a document.
pub const JSON_LD_ACCEPT: &str = "application/ld+json, application/json;q=0.9, text/html;q=0.1, \
                                  application/xhtml+xml;q=0.1";
/// The same for a context.
pub const CONTEXT_ACCEPT: &str = "application/ld+json;profile=\"http://www.w3.org/ns/json-ld#context\", \
                                  application/ld+json;q=0.9, application/json;q=0.8";

const JSON_LD: &str = "application/ld+json";

/// An answer without its body.
#[derive(Clone, Copy, Debug)]
pub struct Retrieved<'a> {
    pub status: u16,
    /// Where it came from, after all redirects.
    pub url: &'a str,
    pub content_type: &'a str,
    /// The value of each `Link` header.
    pub links: &'a [&'a str],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JsonLdSource {
    /// The body is the document.
    Body {
        /// Where the server has a context for it, if it is plain JSON.
        context: Option<String>,
    },
    /// The body is a page, and [`json_ld_document`](crate::acquire::markup::json_ld_document) finds the document in
    /// its scripts.
    Page,
    /// The document is at this address, which is asked in the same way.
    At(String),
}

pub fn json_ld_source(answer: &Retrieved<'_>) -> Result<JsonLdSource, Error> {
    let &Retrieved {
        status,
        url,
        content_type,
        links,
    } = answer;
    let wrong = |code, detail| Err(Error::Invalid { code, detail });
    if !(200..300).contains(&status) {
        let detail = format!("{url} answered with status {status}");
        return wrong(ErrorCode::LoadingDocumentFailed, detail);
    }
    let links = links.iter().flat_map(|value| parse_links(value));
    let media_type = essence(content_type);
    if media_type == JSON_LD {
        return Ok(JsonLdSource::Body { context: None });
    }
    if media_type == "application/json" || media_type.ends_with("+json") {
        let contexts = links.filter(|link| link.has_rel(JSON_LD_CONTEXT_REL));
        let mut contexts = contexts.filter_map(|link| link.resolve(url));
        let context = contexts.next();
        if contexts.next().is_some() {
            let detail = format!("{url} names more than one");
            return wrong(ErrorCode::MultipleContextLinkHeaders, detail);
        }
        return Ok(JsonLdSource::Body { context });
    }
    let of_json_ld = |media_type: &str| essence(media_type) == JSON_LD;
    let elsewhere = links
        .filter(|link| link.has_rel("alternate") && link.param("type").is_some_and(of_json_ld))
        .filter_map(|link| link.resolve(url))
        .find(|address| address != url);
    match (elsewhere, media_type.as_str()) {
        (Some(address), _) => Ok(JsonLdSource::At(address)),
        (None, "text/html" | "application/xhtml+xml") => Ok(JsonLdSource::Page),
        (None, other) => {
            let detail = format!("{url} gave {other:?}, which is no JSON");
            wrong(ErrorCode::LoadingDocumentFailed, detail)
        },
    }
}

/// A media type without its parameters.
fn essence(media_type: &str) -> String {
    let essence = media_type.split(';').next().unwrap_or_default();
    essence.trim().to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::{JsonLdSource, Retrieved, json_ld_source};
    use crate::formats::jsonld::ErrorCode;

    const URL: &str = "http://ex.org/a/thing";

    fn source(content_type: &str, links: &[&str]) -> Result<JsonLdSource, ErrorCode> {
        let answer = Retrieved {
            status: 200,
            url: URL,
            content_type,
            links,
        };
        json_ld_source(&answer).map_err(|error| error.code().unwrap())
    }

    #[test]
    fn the_media_type_decides_which_links_count() {
        let context = r#"<c.jsonld>; rel="http://www.w3.org/ns/json-ld#context""#;
        let other = r#"</d>; rel="alternate"; type="Application/LD+JSON; profile=x""#;
        let itself = r#"<thing>; rel=alternate; type="application/ld+json""#;
        let body = |context: Option<&str>| {
            Ok(JsonLdSource::Body {
                context: context.map(str::to_owned),
            })
        };
        let found = body(Some("http://ex.org/a/c.jsonld"));
        let at = Ok(JsonLdSource::At("http://ex.org/d".to_owned()));
        assert_eq!(
            source("application/ld+json", &[context, context]),
            body(None)
        );
        assert_eq!(source("application/json", &[other]), body(None));
        assert_eq!(source("Application/JSON; charset=utf-8", &[context]), found);
        assert_eq!(
            source("application/activity+json", &[other, context]),
            found
        );
        let both = format!("{context}, {context}");
        for links in [&[context, context][..], &[both.as_str()]] {
            let refused = Err(ErrorCode::MultipleContextLinkHeaders);
            assert_eq!(source("application/json", links), refused);
        }
        for media_type in ["text/html", "application/xhtml+xml"] {
            assert_eq!(source(media_type, &[context]), Ok(JsonLdSource::Page));
            assert_eq!(source(media_type, &[itself]), Ok(JsonLdSource::Page));
            assert_eq!(source(media_type, &[itself, other]), at);
        }
        assert_eq!(source("text/turtle", &[other]), at);
        for media_type in ["text/turtle", "text/json", ""] {
            let refused = Err(ErrorCode::LoadingDocumentFailed);
            assert_eq!(source(media_type, &[context]), refused, "{media_type}");
        }
    }

    #[test]
    fn an_answer_without_a_document_is_refused() {
        for (status, fine) in [
            (199, false),
            (200, true),
            (299, true),
            (303, false),
            (404, false),
        ] {
            let answer = Retrieved {
                status,
                url: URL,
                content_type: "application/ld+json",
                links: &[],
            };
            assert_eq!(json_ld_source(&answer).is_ok(), fine, "{status}");
        }
    }
}
