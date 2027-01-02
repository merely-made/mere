//! A page's nodes in document order, so that every pass is a loop and none recurses.

use std::borrow::Cow;
use std::rc::Rc;

use oxiri::{Iri, IriRef};
use oxrdf::NamedNode;

use super::{Content, Markup};

pub(super) const HTML: &str = "http://www.w3.org/1999/xhtml";

pub(super) struct Page<'a, M: Markup> {
    markup: &'a M,
    places: Vec<Place<M::Node>>,
    /// All texts one after another.
    text: String,
    pub address: Rc<Iri<String>>,
    /// The address that relative references resolve against, without a fragment.
    pub base: Iri<String>,
    /// The language of elements that do not name one.
    pub language: Option<Rc<str>>,
}

struct Place<N> {
    node: N,
    parent: usize,
    /// The place after the last descendant.
    end: usize,
    /// How much text comes before.
    text: usize,
}

impl<'a, M: Markup> Page<'a, M> {
    pub fn new(markup: &'a M, address: &str, language: Option<&str>) -> Result<Self, String> {
        let mut places: Vec<Place<M::Node>> = Vec::new();
        let mut pending = vec![(markup.document(), 0)];
        let mut children = Vec::new();
        let mut text = String::new();
        while let Some((node, parent)) = pending.pop() {
            let place = places.len();
            places.push(Place {
                node,
                parent,
                end: place + 1,
                text: text.len(),
            });
            if let Content::Text(here) = markup.content(node) {
                text.push_str(here);
            }
            children.extend(markup.children(node).map(|child| (child, place)));
            pending.extend(children.drain(..).rev());
        }
        for place in (1..places.len()).rev() {
            let Place { parent, end, .. } = places[place];
            places[parent].end = places[parent].end.max(end);
        }
        let base = Iri::parse(address.to_owned())
            .map_err(|error| format!("The page has no usable address: {error}"))?;
        let mut page = Self {
            markup,
            places,
            text,
            address: Rc::new(base.clone()),
            base,
            language: None,
        };
        let declared = (0..page.places.len())
            .filter(|place| page.is_html(*place, "base"))
            .find_map(|place| page.attribute(place, "href"))
            .and_then(|href| resolve(&page.base, href))
            .and_then(|address| Iri::parse(address.into_string().to_string()).ok())
            .filter(|address| !matches!(address.scheme(), "data" | "javascript"));
        page.base = without_fragment(declared.unwrap_or(page.base));
        page.language = (0..page.places.len())
            .filter(|place| page.is_html(*place, "meta"))
            .filter(|place| {
                let name = page.attribute(*place, "http-equiv").unwrap_or_default();
                name.eq_ignore_ascii_case("content-language")
            })
            .find_map(|place| page.attribute(place, "content"))
            .filter(|languages| !languages.contains(','))
            .and_then(|languages| languages.split_ascii_whitespace().next())
            .or(language)
            .map(Rc::from);
        Ok(page)
    }

    pub fn len(&self) -> usize {
        self.places.len()
    }

    pub fn end(&self, place: usize) -> usize {
        self.places[place].end
    }

    pub fn parent(&self, place: usize) -> usize {
        self.places[place].parent
    }

    pub fn content(&self, place: usize) -> Content<'a> {
        self.markup.content(self.places[place].node)
    }

    pub fn is_element(&self, place: usize) -> bool {
        matches!(self.content(place), Content::Element { .. })
    }

    pub fn is_html(&self, place: usize, local: &str) -> bool {
        matches!(self.content(place), Content::Element { namespace: HTML, name } if name == local)
    }

    pub fn attributes(&self, place: usize) -> impl Iterator<Item = (Cow<'a, str>, &'a str)> {
        self.markup.attributes(self.places[place].node)
    }

    pub fn attribute(&self, place: usize, name: &str) -> Option<&'a str> {
        self.attributes(place)
            .find_map(|(found, value)| (found == name).then_some(value))
    }

    /// The text of an element's descendants.
    pub fn text(&self, place: usize) -> &str {
        let after = self.places.get(self.end(place));
        let end = after.map_or(self.text.len(), |after| after.text);
        &self.text[self.places[place].text..end]
    }
}

pub(super) fn without_fragment(address: Iri<String>) -> Iri<String> {
    match address.as_str().find('#') {
        Some(fragment) => Iri::parse(address.as_str()[..fragment].to_owned())
            .expect("an address without its fragment is valid"),
        None => address,
    }
}

/// Resolves a reference as RDF does. One that RFC 3987 refuses, such as an address with a space,
/// is read as a browser reads it.
pub(super) fn resolve(base: &Iri<String>, reference: &str) -> Option<NamedNode> {
    let reference = reference.trim_matches([' ', '\t', '\n', '\r', '\u{c}']);
    match IriRef::parse(reference).and_then(|reference| base.resolve(&reference)) {
        Ok(address) => Some(NamedNode::new_unchecked(address.into_inner())),
        Err(_) => url::Url::parse(base.as_str())
            .ok()?
            .join(reference)
            .ok()
            .and_then(|address| NamedNode::new(address.to_string()).ok()),
    }
}
