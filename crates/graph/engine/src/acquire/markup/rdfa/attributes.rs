use std::borrow::Cow;

use super::super::{Markup, tree::Page};

/// The attributes of an element that RDFa reads.
#[derive(Default)]
pub(super) struct Attributes<'a> {
    pub about: Option<&'a str>,
    pub content: Option<&'a str>,
    pub datatype: Option<&'a str>,
    pub date_time: Option<&'a str>,
    pub href: Option<&'a str>,
    pub id: Option<&'a str>,
    pub in_list: bool,
    pub language: Option<&'a str>,
    namespaces: Vec<(String, &'a str)>,
    pub prefixes: Option<&'a str>,
    pub property: Option<&'a str>,
    pub rel: Option<Cow<'a, str>>,
    pub resource: Option<&'a str>,
    pub rev: Option<Cow<'a, str>>,
    pub role: Option<&'a str>,
    pub src: Option<&'a str>,
    pub type_of: Option<&'a str>,
    pub vocabulary: Option<&'a str>,
    pub xml_base: Option<&'a str>,
    pub xml_language: Option<&'a str>,
    /// Whether an attribute is here that has a meaning without the others.
    pub any: bool,
}

impl<'a> Attributes<'a> {
    pub fn of<M: Markup>(page: &Page<'a, M>, place: usize) -> Self {
        let mut found = Self::default();
        for (name, value) in page.attributes(place) {
            let field = match &*name {
                "about" => &mut found.about,
                "href" => &mut found.href,
                "lang" => &mut found.language,
                "prefix" => &mut found.prefixes,
                "property" => &mut found.property,
                "resource" => &mut found.resource,
                "role" => &mut found.role,
                "src" => &mut found.src,
                "typeof" => &mut found.type_of,
                "vocab" => &mut found.vocabulary,
                "xml:base" => &mut found.xml_base,
                "xml:lang" => &mut found.xml_language,
                "rel" | "rev" => {
                    let field = if name == "rel" {
                        &mut found.rel
                    } else {
                        &mut found.rev
                    };
                    *field = Some(Cow::Borrowed(value));
                    found.any = true;
                    continue;
                },
                "content" | "datatype" | "datetime" | "id" => {
                    let field = match &*name {
                        "content" => &mut found.content,
                        "datatype" => &mut found.datatype,
                        "datetime" => &mut found.date_time,
                        _ => &mut found.id,
                    };
                    *field = Some(value);
                    continue;
                },
                "inlist" => {
                    found.in_list = true;
                    continue;
                },
                name if name.starts_with("xmlns:") => {
                    let prefix = name["xmlns:".len()..].to_owned();
                    found.namespaces.push((prefix, value));
                    found.any = true;
                    continue;
                },
                _ => continue,
            };
            *field = Some(value);
            found.any = true;
        }
        found
    }

    /// The prefixes of `xmlns:` attributes.
    pub fn namespaces(&self) -> impl Iterator<Item = (&str, &'a str)> {
        self.namespaces
            .iter()
            .map(|(prefix, address)| (prefix.as_str(), *address))
    }

    /// Beside `property`, HTML keeps only the link names with a colon.
    pub fn keep_full_link_names(&mut self) {
        for field in [&mut self.rel, &mut self.rev] {
            let Some(names) = field else { continue };
            let kept: Vec<_> = names
                .split_ascii_whitespace()
                .filter(|name| name.contains(':'))
                .collect();
            *field = (!kept.is_empty()).then(|| Cow::Owned(kept.join(" ")));
        }
    }
}
