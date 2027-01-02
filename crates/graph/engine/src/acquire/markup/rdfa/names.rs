//! How RDFa writes names: terms, compact names with a prefix, and addresses.

use std::rc::Rc;

use oxiri::Iri;
use oxrdf::NamedNode;
use rpds::HashTrieMap;

use super::super::statements::Work;
use super::super::tree::resolve;

const XHV: &str = "http://www.w3.org/1999/xhtml/vocab#";

/// The names in scope at an element.
#[derive(Clone)]
pub(super) struct Names {
    pub base: Rc<Iri<String>>,
    /// The page's own address, whatever its base is.
    page: Rc<Iri<String>>,
    /// The page's own prefixes, in lower case. [`PREFIXES`] has the ones it need not declare.
    prefixes: HashTrieMap<Rc<str>, Rc<str>>,
    pub vocabulary: Option<Rc<str>>,
    /// Whether the link types of XHTML 1 are terms.
    link_types: bool,
    work: Work,
}

/// What a page's name stands for.
pub(super) enum Name<'a> {
    Address(NamedNode),
    /// A blank node, by the label that the page gives it.
    Blank(&'a str),
    /// A word without a meaning here.
    UnknownTerm,
    /// A name in brackets whose prefix is not declared.
    UnknownPrefix,
}

impl Names {
    pub fn new(base: Rc<Iri<String>>, page: Rc<Iri<String>>, link_types: bool, work: Work) -> Self {
        Self {
            base,
            page,
            prefixes: HashTrieMap::new(),
            vocabulary: None,
            link_types,
            work,
        }
    }

    pub fn resolve(&self, reference: &str) -> Option<NamedNode> {
        let length = self.base.as_str().len() + reference.len();
        self.work
            .take(length)
            .then(|| resolve(&self.base, reference))?
    }

    fn join(&self, start: &str, end: &str) -> Option<String> {
        let length = start.len() + end.len();
        self.work.take(length).then(|| format!("{start}{end}"))
    }

    /// Declares a prefix. Says whether that changes what the prefix meant before.
    pub fn declare(&mut self, prefix: &str, address: &str) -> bool {
        let prefix = prefix.to_lowercase();
        if prefix == "_" {
            return false;
        }
        let changed = self.prefix(&prefix).is_some_and(|old| old != address);
        self.prefixes.insert_mut(prefix.into(), address.into());
        changed
    }

    fn prefix(&self, prefix: &str) -> Option<&str> {
        self.prefixes
            .get(prefix)
            .map(|address| &**address)
            .or_else(|| {
                PREFIXES
                    .iter()
                    .find_map(|(name, address)| (*name == prefix).then_some(*address))
            })
    }

    /// The prefixes that the page declares, by name.
    pub fn declared(&self) -> Vec<(String, String)> {
        let mut declared: Vec<_> = self
            .prefixes
            .iter()
            .map(|(prefix, address)| (prefix.to_string(), address.to_string()))
            .collect();
        declared.sort_unstable();
        declared
    }

    /// A compact name such as `foaf:name`. An address such as `http://example.org` is not one.
    fn compact<'a>(&self, value: &'a str) -> Option<Name<'a>> {
        let (prefix, rest) = value.split_once(':')?;
        if rest.starts_with("//") {
            return None;
        }
        let address = match prefix {
            "_" => return Some(Name::Blank(rest)),
            "" => XHV,
            prefix => self.prefix(&prefix.to_lowercase())?,
        };
        let address = self.join(address, rest)?;
        // A prefix can stand for a relative address. That is relative to the page, not to its base.
        NamedNode::new(address.as_str().to_owned())
            .ok()
            .or_else(|| resolve(&self.page, &address))
            .map(Name::Address)
    }

    /// The value of `about` or `resource`: a compact name, in brackets or not, or an address.
    pub fn resource<'a>(&self, value: &'a str) -> Name<'a> {
        let value = value.trim_ascii();
        if let Some(inner) = value.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
            return self.compact(inner).unwrap_or(Name::UnknownPrefix);
        }
        self.compact(value)
            .or_else(|| self.resolve(value).map(Name::Address))
            .unwrap_or(Name::UnknownPrefix)
    }

    /// One value of `property`, `rel`, `rev`, `typeof` or `datatype`.
    pub fn term<'a>(&self, value: &'a str) -> Name<'a> {
        if value.contains(':') {
            return self
                .compact(value)
                .or_else(|| NamedNode::new(value.to_owned()).ok().map(Name::Address))
                .unwrap_or(Name::UnknownPrefix);
        }
        let address = if !is_term(value) {
            None
        } else if let Some(vocabulary) = &self.vocabulary {
            self.join(vocabulary, value)
        } else {
            let link_types = if self.link_types {
                &LINK_TYPES[..]
            } else {
                &[]
            };
            TERMS
                .iter()
                .chain(link_types)
                .find(|name| name.eq_ignore_ascii_case(value))
                .map(|name| match *name {
                    "describedby" => "http://www.w3.org/2007/05/powder-s#describedby".to_owned(),
                    name => format!("{XHV}{name}"),
                })
        };
        address
            .and_then(|address| NamedNode::new(address).ok())
            .map_or(Name::UnknownTerm, Name::Address)
    }

    /// One value of `role`, whose words are all in XHTML's vocabulary.
    pub fn role<'a>(&self, value: &'a str) -> Name<'a> {
        let names = Self {
            vocabulary: Some(XHV.into()),
            ..self.clone()
        };
        names.term(value)
    }
}

fn is_term(value: &str) -> bool {
    value
        .chars()
        .enumerate()
        .all(|(index, c)| match (c.is_alphabetic() || c == '_', index) {
            (true, _) => true,
            (false, 0) => false,
            (false, _) => c.is_numeric() || matches!(c, '-' | '.' | '/' | '\u{b7}'),
        })
        && !value.is_empty()
}

/// The pairs of a `prefix` attribute, such as `dc: http://purl.org/dc/terms/`.
pub(super) fn prefix_pairs(value: &str) -> Vec<(&str, &str)> {
    let mut pairs = Vec::new();
    let mut words = value.split_ascii_whitespace();
    while let Some(word) = words.next() {
        let prefix = word
            .strip_suffix(':')
            .filter(|prefix| is_term(prefix) && !prefix.contains('/'));
        if let Some(prefix) = prefix
            && let Some(address) = words.next()
        {
            pairs.push((prefix, address));
        }
    }
    pairs
}

/// The terms of <https://www.w3.org/2011/rdfa-context/rdfa-1.1>.
const TERMS: [&str; 3] = ["describedby", "license", "role"];

/// The terms of <https://www.w3.org/2011/rdfa-context/xhtml-rdfa-1.1>.
const LINK_TYPES: [&str; 25] = [
    "alternate",
    "appendix",
    "bookmark",
    "chapter",
    "cite",
    "contents",
    "copyright",
    "first",
    "glossary",
    "help",
    "icon",
    "index",
    "last",
    "license",
    "meta",
    "next",
    "p3pv1",
    "prev",
    "previous",
    "section",
    "start",
    "stylesheet",
    "subsection",
    "top",
    "up",
];

/// The prefixes of <https://www.w3.org/2011/rdfa-context/rdfa-1.1>.
const PREFIXES: [(&str, &str); 46] = [
    ("as", "https://www.w3.org/ns/activitystreams#"),
    ("cc", "http://creativecommons.org/ns#"),
    ("csvw", "http://www.w3.org/ns/csvw#"),
    ("ctag", "http://commontag.org/ns#"),
    ("dc", "http://purl.org/dc/terms/"),
    ("dc11", "http://purl.org/dc/elements/1.1/"),
    ("dcat", "http://www.w3.org/ns/dcat#"),
    ("dcterms", "http://purl.org/dc/terms/"),
    ("dqv", "http://www.w3.org/ns/dqv#"),
    ("duv", "https://www.w3.org/ns/duv#"),
    ("foaf", "http://xmlns.com/foaf/0.1/"),
    ("gr", "http://purl.org/goodrelations/v1#"),
    ("grddl", "http://www.w3.org/2003/g/data-view#"),
    ("ical", "http://www.w3.org/2002/12/cal/icaltzd#"),
    ("jsonld", "http://www.w3.org/ns/json-ld#"),
    ("ldp", "http://www.w3.org/ns/ldp#"),
    ("ma", "http://www.w3.org/ns/ma-ont#"),
    ("oa", "http://www.w3.org/ns/oa#"),
    ("odrl", "http://www.w3.org/ns/odrl/2/"),
    ("og", "http://ogp.me/ns#"),
    ("org", "http://www.w3.org/ns/org#"),
    ("owl", "http://www.w3.org/2002/07/owl#"),
    ("prov", "http://www.w3.org/ns/prov#"),
    ("qb", "http://purl.org/linked-data/cube#"),
    ("rdf", "http://www.w3.org/1999/02/22-rdf-syntax-ns#"),
    ("rdfa", "http://www.w3.org/ns/rdfa#"),
    ("rdfs", "http://www.w3.org/2000/01/rdf-schema#"),
    ("rev", "http://purl.org/stuff/rev#"),
    ("rif", "http://www.w3.org/2007/rif#"),
    ("rr", "http://www.w3.org/ns/r2rml#"),
    ("schema", "http://schema.org/"),
    ("sd", "http://www.w3.org/ns/sparql-service-description#"),
    ("sioc", "http://rdfs.org/sioc/ns#"),
    ("skos", "http://www.w3.org/2004/02/skos/core#"),
    ("skosxl", "http://www.w3.org/2008/05/skos-xl#"),
    ("sosa", "http://www.w3.org/ns/sosa/"),
    ("ssn", "http://www.w3.org/ns/ssn/"),
    ("time", "http://www.w3.org/2006/time#"),
    ("v", "http://rdf.data-vocabulary.org/#"),
    ("vcard", "http://www.w3.org/2006/vcard/ns#"),
    ("void", "http://rdfs.org/ns/void#"),
    ("wdr", "http://www.w3.org/2007/05/powder#"),
    ("wdrs", "http://www.w3.org/2007/05/powder-s#"),
    ("xhv", XHV),
    ("xml", "http://www.w3.org/XML/1998/namespace"),
    ("xsd", "http://www.w3.org/2001/XMLSchema#"),
];
