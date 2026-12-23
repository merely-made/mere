//! Literals that a page writes as dates, as XML or as HTML.

use std::fmt::Write;
use std::str::FromStr;

use oxrdf::vocab::xsd;
use oxrdf::{Literal, NamedNodeRef};
use oxsdatatypes::{Date, DateTime, Duration, GYear, GYearMonth, Time};

use super::tree::Page;
use super::{Content, Markup};

/// A string with a language, or without one if the page's language tag is not valid.
pub(super) fn plain(value: impl Into<String>, language: Option<&str>) -> Literal {
    let value = value.into();
    if let Some(language) = language
        && let Ok(literal) = Literal::new_language_tagged_literal(value.clone(), language)
    {
        return literal;
    }
    Literal::new_simple_literal(value)
}

/// The datatype whose lexical form a `time` element or a `datetime` attribute has.
pub(super) fn time_datatype(value: &str) -> Option<NamedNodeRef<'static>> {
    fn is<T: FromStr>(value: &str) -> bool {
        value.parse::<T>().is_ok()
    }
    if is::<Duration>(value) {
        Some(xsd::DURATION)
    } else if is::<DateTime>(value) {
        Some(xsd::DATE_TIME)
    } else if is::<Date>(value) {
        Some(xsd::DATE)
    } else if is::<Time>(value) {
        Some(xsd::TIME)
    } else if is::<GYearMonth>(value) {
        Some(xsd::G_YEAR_MONTH)
    } else if is::<GYear>(value) {
        Some(xsd::G_YEAR)
    } else {
        None
    }
}

const VOID: [&str; 13] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track",
    "wbr",
];
const RAW: [&str; 7] = [
    "style",
    "script",
    "xmp",
    "iframe",
    "noembed",
    "noframes",
    "plaintext",
];

/// What `innerHTML` gives for an element.
pub(super) fn html<M: Markup>(page: &Page<'_, M>, place: usize) -> String {
    let mut out = String::new();
    let mut open: Vec<(usize, &str)> = Vec::new();
    let mut raw = 0;
    for inner in place + 1..page.end(place) {
        close(&mut out, &mut open, inner);
        match page.content(inner) {
            Content::Element { name, .. } => {
                let _ = write!(out, "<{name}");
                for (name, value) in page.attributes(inner) {
                    let _ = write!(out, " {name}=\"");
                    escape(&mut out, value, |c| match c {
                        '&' => Some("&amp;"),
                        '\u{a0}' => Some("&nbsp;"),
                        '"' => Some("&quot;"),
                        '<' => Some("&lt;"),
                        '>' => Some("&gt;"),
                        _ => None,
                    });
                    out.push('"');
                }
                out.push('>');
                if RAW.contains(&name) {
                    raw = page.end(inner);
                }
                if !VOID.contains(&name) {
                    open.push((page.end(inner), name));
                }
            },
            Content::Text(text) if inner < raw => out.push_str(text),
            Content::Text(text) => escape(&mut out, text, |c| match c {
                '&' => Some("&amp;"),
                '\u{a0}' => Some("&nbsp;"),
                '<' => Some("&lt;"),
                '>' => Some("&gt;"),
                _ => None,
            }),
            Content::Comment(text) => {
                let _ = write!(out, "<!--{text}-->");
            },
            Content::Other => {},
        }
    }
    close(&mut out, &mut open, usize::MAX);
    out
}

/// The content of an element as XML. Its outermost elements declare the namespaces that are in
/// scope there: `prefixes` has the page's own, in the order of their names. Many elements with many
/// prefixes can be much longer than the page, so this stops soon after `limit` bytes.
pub(super) fn xml<M: Markup>(
    page: &Page<'_, M>,
    place: usize,
    prefixes: &[(String, String)],
    limit: usize,
) -> String {
    let mut out = String::new();
    let mut open: Vec<(usize, String)> = Vec::new();
    let mut namespaces: Vec<(usize, &str)> = Vec::new();
    for inner in place + 1..page.end(place) {
        close(&mut out, &mut open, inner);
        while namespaces.pop_if(|(end, _)| *end <= inner).is_some() {}
        if out.len() > limit {
            break;
        }
        match page.content(inner) {
            Content::Element { namespace, name } => {
                let outermost = page.parent(inner) == place;
                let name = xml_name(name, |_| false);
                let _ = write!(out, "<{name}");
                let attributes: Vec<_> = page.attributes(inner).collect();
                let declares = |wanted: &str| attributes.iter().any(|(name, _)| name == wanted);
                for (name, value) in &attributes {
                    let name = xml_name(name, |prefix| {
                        prefix == "xml"
                            || prefix == "xmlns"
                            || prefixes
                                .binary_search_by(|(declared, _)| declared.as_str().cmp(prefix))
                                .is_ok()
                    });
                    attribute(&mut out, &name, value);
                }
                if !declares("xmlns")
                    && namespaces.last().is_none_or(|(_, used)| *used != namespace)
                {
                    attribute(&mut out, "xmlns", namespace);
                }
                if outermost {
                    for (prefix, address) in prefixes {
                        let name = format!("xmlns:{prefix}");
                        if !declares(&name) {
                            attribute(&mut out, &name, address);
                        }
                    }
                }
                out.push('>');
                namespaces.push((page.end(inner), namespace));
                open.push((page.end(inner), name));
            },
            Content::Text(text) => escape(&mut out, text, |c| match c {
                '&' => Some("&amp;"),
                '<' => Some("&lt;"),
                '>' => Some("&gt;"),
                '\r' => Some("&#xD;"),
                '\u{c}' => Some(" "),
                c => (c < ' ' && c != '\t' && c != '\n').then_some("\u{fffd}"),
            }),
            Content::Comment(text) => {
                let text = text.replace("--", "- -");
                let space = if text.ends_with('-') { " " } else { "" };
                let _ = write!(out, "<!--{text}{space}-->");
            },
            Content::Other => {},
        }
    }
    close(&mut out, &mut open, usize::MAX);
    out
}

fn close(out: &mut String, open: &mut Vec<(usize, impl std::fmt::Display)>, place: usize) {
    while let Some((_, name)) = open.pop_if(|(end, _)| *end <= place) {
        let _ = write!(out, "</{name}>");
    }
}

fn attribute(out: &mut String, name: &str, value: &str) {
    let _ = write!(out, " {name}=\"");
    escape(out, value, |c| match c {
        '&' => Some("&amp;"),
        '<' => Some("&lt;"),
        '"' => Some("&quot;"),
        '\t' => Some("&#x9;"),
        '\n' => Some("&#xA;"),
        '\r' => Some("&#xD;"),
        c => (c < ' ').then_some("\u{fffd}"),
    });
    out.push('"');
}

fn escape(out: &mut String, text: &str, replacement: impl Fn(char) -> Option<&'static str>) {
    for c in text.chars() {
        match replacement(c) {
            Some(replacement) => out.push_str(replacement),
            None => out.push(c),
        }
    }
}

/// A name that XML allows. HTML allows more, and gives the replacement for the other characters.
fn xml_name(name: &str, declared: impl Fn(&str) -> bool) -> String {
    let colon = name
        .split_once(':')
        .filter(|(prefix, _)| declared(prefix))
        .map(|(prefix, _)| prefix.len());
    let mut out = String::with_capacity(name.len());
    for (index, c) in name.char_indices() {
        let start = c.is_alphabetic() || c == '_';
        let inside = start || c.is_numeric() || matches!(c, '-' | '.' | '\u{b7}');
        let first = index == 0 || colon.is_some_and(|colon| index == colon + 1);
        if Some(index) == colon || start || (inside && !first) {
            out.push(c);
        } else {
            let _ = write!(out, "U{:06X}", u32::from(c));
        }
    }
    out
}
