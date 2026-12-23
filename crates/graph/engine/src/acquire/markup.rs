//! What a page states in its markup: in JSON-LD scripts, in RDFa attributes and in microdata.
//!
//! The host has parsed the page and lends its tree as [`Markup`]. A claim's `order` is the place of
//! the element that makes it, counted over all nodes in document order from the document itself.

mod literal;
mod microdata;
mod rdfa;
mod statements;
mod tree;

use std::borrow::Cow;

pub use microdata::{Vocabularies, VocabulariesError};
pub use rdfa::{processor_graph, vocabulary_expansion};

use super::page_claims::{
    ClaimIssue, Limits, PageClaimDiagnostic, PageClaims, Syntax, interpret_within,
};
use crate::ContextCache;
use statements::Statements;
use tree::Page;

/// A parsed page.
pub trait Markup {
    type Node: Copy;

    fn document(&self) -> Self::Node;

    /// All children in order, texts, comments and the document type too. The content of a
    /// `template` is not a child of it.
    fn children(&self, node: Self::Node) -> impl Iterator<Item = Self::Node>;

    fn content(&self, node: Self::Node) -> Content<'_>;

    /// The attributes, named as the page writes them: `property`, `xml:lang`, `xmlns:dc`.
    fn attributes(&self, node: Self::Node) -> impl Iterator<Item = (Cow<'_, str>, &str)>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Content<'a> {
    /// An element with its namespace and its local name.
    Element {
        namespace: &'a str,
        name: &'a str,
    },
    Text(&'a str),
    Comment(&'a str),
    Other,
}

/// The languages that have their own rules for RDFa.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HostLanguage {
    /// HTML, also when it is written as XML.
    #[default]
    Html,
    /// XHTML 1, whose link types such as `next` are terms.
    Xhtml1,
    /// SVG and other XML.
    Xml,
}

#[derive(Clone, Debug)]
pub struct ReadOptions {
    pub syntaxes: Vec<Syntax>,
    pub host_language: HostLanguage,
    /// The language of a page that does not name one, from its `Content-Language` header.
    pub language: Option<String>,
    /// Whether RDFa also states the `role` of an element.
    pub roles: bool,
    /// Whether names that have no meaning in RDFa are reported. Most pages have some, for example
    /// `nofollow`.
    pub warnings: bool,
    /// What is known about the vocabularies that microdata uses.
    pub vocabularies: Vocabularies,
    pub limits: Limits,
}

impl Default for ReadOptions {
    fn default() -> Self {
        Self {
            syntaxes: vec![Syntax::JsonLd, Syntax::Rdfa, Syntax::Microdata],
            host_language: HostLanguage::default(),
            language: None,
            roles: false,
            warnings: false,
            vocabularies: Vocabularies::default(),
            limits: Limits::default(),
        }
    }
}

/// Reads the page that came from `address`.
pub fn read<M: Markup>(
    markup: &M,
    address: &str,
    contexts: &ContextCache,
    options: &ReadOptions,
) -> PageClaims {
    let page = match Page::new(markup, address, options.language.as_deref()) {
        Ok(page) => page,
        Err(message) => {
            return PageClaims {
                blocks: Vec::new(),
                diagnostics: vec![PageClaimDiagnostic {
                    order: 0,
                    message,
                    syntax: Syntax::default(),
                    issue: ClaimIssue::Error,
                }],
            };
        },
    };
    let mut claims = PageClaims::default();
    for syntax in &options.syntaxes {
        let mut found = Statements::new(*syntax, options);
        match syntax {
            Syntax::JsonLd => {
                let (base, scripts) = (page.base.as_str(), json_ld_scripts(&page));
                claims.extend(interpret_within(contexts, base, scripts, options.limits));
                continue;
            },
            Syntax::Rdfa => rdfa::read(&page, options, &mut found),
            Syntax::Microdata => microdata::read(&page, options, &mut found),
        }
        claims.extend(found.finish());
    }
    claims
}

/// The scripts that hold JSON-LD, with their places.
fn json_ld_scripts<'p, M: Markup>(page: &'p Page<'_, M>) -> impl Iterator<Item = (u64, &'p str)> {
    (1..page.len())
        .filter(|place| page.is_html(*place, "script"))
        .filter(|place| {
            page.attribute(*place, "type").is_some_and(|media_type| {
                let essence = media_type.split(';').next().unwrap_or_default();
                essence.trim().eq_ignore_ascii_case("application/ld+json")
            })
        })
        .map(|place| (place as u64, page.text(place)))
}
