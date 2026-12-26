//! A page's JSON-LD scripts, by the HTML content algorithms of JSON-LD 1.1.

use serde_json::Value;

use super::tree::{HTML, Page};
use super::{Content, Markup};
use crate::formats::jsonld::{Error, ErrorCode};

/// Which scripts make the page's JSON-LD document.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scripts<'a> {
    #[default]
    First,
    /// The first one with this profile, or else the first one.
    Profile(&'a str),
    /// All of them, in one array.
    All,
    /// The one that the fragment of the page's address names.
    Fragment(&'a str),
}

/// What an operation of `mere_jsonld` takes as its document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmbeddedJsonLd {
    pub document: Value,
    /// The address that relative references resolve against.
    pub base: String,
}

/// Reads a page as one JSON-LD document. A script that is missing or is not JSON is an error here,
/// while [`read`](super::read) reports it and reads the others.
pub fn json_ld_document<M: Markup>(
    markup: &M,
    address: &str,
    scripts: Scripts<'_>,
) -> Result<EmbeddedJsonLd, Error> {
    let failed = |detail| Error::Invalid {
        code: ErrorCode::LoadingDocumentFailed,
        detail,
    };
    let page = Page::new(markup, address, None).map_err(failed)?;
    let mut found = json_ld_scripts(&page);
    let none = || failed("the page has no JSON-LD script".to_owned());
    let document = match scripts {
        Scripts::First => {
            let (order, text) = found.next().ok_or_else(none)?;
            parsed(order, text)?
        },
        Scripts::Profile(profile) => {
            let found: Vec<_> = found.collect();
            let has_it = |(order, _): &&(u64, &str)| {
                let media_type = page.attribute(*order as usize, "type");
                media_type.is_some_and(|media_type| has_profile(media_type, profile))
            };
            let named = found.iter().find(has_it).or(found.first());
            let &(order, text) = named.ok_or_else(none)?;
            parsed(order, text)?
        },
        Scripts::Fragment(fragment) => {
            let id = decoded(fragment);
            let named = (1..page.len()).find(|place| page.attribute(*place, "id") == Some(&id));
            let (order, text) = found
                .find(|(order, _)| named == Some(*order as usize))
                .ok_or_else(|| failed(format!("#{id} is not a JSON-LD script")))?;
            parsed(order, text)?
        },
        Scripts::All => {
            let mut all = Vec::new();
            for (order, text) in found {
                match parsed(order, text)? {
                    Value::Array(items) => all.extend(items),
                    item => all.push(item),
                }
            }
            Value::Array(all)
        },
    };
    Ok(EmbeddedJsonLd {
        document,
        base: page.base.as_str().to_owned(),
    })
}

/// The scripts that hold JSON-LD, with their places. One in no namespace counts too, because a page
/// that is sent as XHTML may lack the declaration.
pub(super) fn json_ld_scripts<'p, M: Markup>(
    page: &'p Page<'_, M>,
) -> impl Iterator<Item = (u64, &'p str)> {
    (1..page.len())
        .filter(|place| {
            let Content::Element { namespace, name } = page.content(*place) else {
                return false;
            };
            name == "script" && matches!(namespace, HTML | "")
        })
        .filter(|place| {
            page.attribute(*place, "type").is_some_and(|media_type| {
                let essence = media_type.split(';').next().unwrap_or_default();
                essence.trim().eq_ignore_ascii_case("application/ld+json")
            })
        })
        .map(|place| (place as u64, page.text(place)))
}

fn has_profile(media_type: &str, profile: &str) -> bool {
    media_type.split(';').skip(1).any(|parameter| {
        let (name, value) = parameter.split_once('=').unwrap_or_default();
        let mut profiles = value.trim().trim_matches('"').split_ascii_whitespace();
        name.trim().eq_ignore_ascii_case("profile") && profiles.any(|one| one == profile)
    })
}

fn parsed(order: u64, text: &str) -> Result<Value, Error> {
    serde_json::from_str(text).map_err(|error| Error::Invalid {
        code: ErrorCode::InvalidScriptElement,
        detail: format!("the script at {order}: {error}"),
    })
}

/// A percent sign that encodes nothing stays, as in HTML.
fn decoded(fragment: &str) -> String {
    let mut parts = fragment.split('%');
    let mut bytes = parts.next().unwrap_or_default().as_bytes().to_vec();
    for part in parts {
        let digits = part
            .get(..2)
            .filter(|digits| digits.bytes().all(|digit| digit.is_ascii_hexdigit()));
        match digits.and_then(|digits| u8::from_str_radix(digits, 16).ok()) {
            Some(byte) => {
                bytes.push(byte);
                bytes.extend(&part.as_bytes()[2..]);
            },
            None => {
                bytes.push(b'%');
                bytes.extend(part.as_bytes());
            },
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(test)]
mod tests {
    use super::{decoded, has_profile};

    #[test]
    fn a_media_type_can_have_several_profiles() {
        let one = "application/ld+json;profile=http://a/b";
        let two = r#"application/ld+json; charset=utf-8; Profile="http://c/ http://a/b""#;
        for (media_type, yes) in [
            (one, true),
            (two, true),
            ("application/ld+json", false),
            ("application/ld+json;profile=http://a/bc", false),
            ("application/ld+json;profiles=http://a/b", false),
        ] {
            assert_eq!(has_profile(media_type, "http://a/b"), yes, "{media_type}");
        }
    }

    #[test]
    fn fragments_are_decoded_as_in_html() {
        for (fragment, id) in [
            ("a%20b", "a b"),
            ("%C3%A9t%C3%A9", "été"),
            ("100%", "100%"),
            ("%+f%zz%4", "%+f%zz%4"),
            ("%41%42", "AB"),
        ] {
            assert_eq!(decoded(fragment), id);
        }
    }
}
