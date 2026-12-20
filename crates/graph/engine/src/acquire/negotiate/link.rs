use super::format_for_media_type;
use crate::formats::RdfFormat;

pub const JSON_LD_CONTEXT_REL: &str = "http://www.w3.org/ns/json-ld#context";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub target: String,
    pub params: Vec<(String, String)>,
}

impl Link {
    #[must_use]
    pub fn param(&self, name: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    pub fn rels(&self) -> impl Iterator<Item = &str> {
        self.param("rel").unwrap_or("").split_ascii_whitespace()
    }

    #[must_use]
    pub fn has_rel(&self, relation: &str) -> bool {
        self.rels().any(|r| r.eq_ignore_ascii_case(relation))
    }

    #[must_use]
    pub fn resolve(&self, base: &str) -> Option<String> {
        let base = oxiri::Iri::parse(base).ok()?;
        let target = oxiri::IriRef::parse(self.target.as_str()).ok()?;
        if target.is_absolute() {
            return Some(target.into_inner().to_owned());
        }
        base.resolve(&target).ok().map(oxiri::Iri::into_inner)
    }
}

#[must_use]
pub fn parse_links(value: &str) -> Vec<Link> {
    let mut links = Vec::new();
    let mut rest = value;
    loop {
        rest = rest.trim_start_matches(|c: char| c == ',' || c.is_ascii_whitespace());
        if rest.is_empty() {
            return links;
        }
        match link_value(rest) {
            Some((link, after)) => {
                links.push(link);
                rest = after;
            },
            None => rest = skip_to_comma(rest),
        }
    }
}

fn skip_to_comma(s: &str) -> &str {
    let (mut quoted, mut angled, mut escaped) = (false, false, false);
    for (i, c) in s.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' if !angled => quoted = !quoted,
            '<' if !quoted => angled = true,
            '>' if !quoted => angled = false,
            ',' if !quoted && !angled => return &s[i + 1..],
            _ => {},
        }
    }
    ""
}

fn link_value(s: &str) -> Option<(Link, &str)> {
    let s = s.strip_prefix('<')?;
    let end = s.find('>')?;
    let target = s[..end].trim().to_owned();
    let mut rest = &s[end + 1..];
    let mut params = Vec::new();
    loop {
        rest = rest.trim_start();
        let Some(after) = rest.strip_prefix(';') else {
            break;
        };
        rest = after.trim_start();
        let name_end = rest
            .find(|c: char| c == '=' || c == ';' || c == ',' || c.is_ascii_whitespace())
            .unwrap_or(rest.len());
        let name = rest[..name_end].to_ascii_lowercase();
        rest = rest[name_end..].trim_start();
        let mut value = String::new();
        if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            if let Some(quoted) = after.strip_prefix('"') {
                let mut chars = quoted.char_indices();
                let mut closed = None;
                while let Some((i, c)) = chars.next() {
                    match c {
                        '\\' => {
                            if let Some((_, escaped)) = chars.next() {
                                value.push(escaped);
                            }
                        },
                        '"' => {
                            closed = Some(i + 1);
                            break;
                        },
                        _ => value.push(c),
                    }
                }
                rest = &quoted[closed?..];
            } else {
                let end = after
                    .find(|c: char| c == ';' || c == ',')
                    .unwrap_or(after.len());
                value = after[..end].trim_end().to_owned();
                rest = &after[end..];
            }
        }
        if !name.is_empty() {
            params.push((name, value));
        }
    }
    Some((Link { target, params }, rest))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alternate {
    pub iri: String,
    pub format: RdfFormat,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Discovery {
    pub alternates: Vec<Alternate>,
    pub described_by: Vec<String>,
    pub json_ld_contexts: Vec<String>,
}

#[must_use]
pub fn discover(header: &str, response_url: &str) -> Discovery {
    let mut found = Discovery::default();
    for link in parse_links(header) {
        let Some(iri) = link.resolve(response_url) else {
            continue;
        };
        if link.has_rel("alternate") {
            let format = link.param("type").and_then(format_for_media_type);
            if let Some(format) = format {
                found.alternates.push(Alternate {
                    iri: iri.clone(),
                    format,
                });
            }
        }
        if link.has_rel("describedby") {
            found.described_by.push(iri.clone());
        }
        if link.has_rel(JSON_LD_CONTEXT_REL) {
            found.json_ld_contexts.push(iri);
        }
    }
    found
}
