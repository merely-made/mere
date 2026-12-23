//! The [registry of vocabularies](https://www.w3.org/TR/microdata-rdf/#vocabulary-registry).

use std::collections::BTreeMap;

use oxrdf::NamedNode;
use serde::Deserialize;

use super::super::statements::Work;

/// The vocabularies that microdata pages use, by the start of their addresses. The default has the
/// entries of <https://www.w3.org/ns/md>.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vocabularies(BTreeMap<String, BTreeMap<String, Vec<NamedNode>>>);

/// A registry that is not JSON in the form of <https://www.w3.org/ns/md>.
#[derive(Debug)]
pub struct VocabulariesError(serde_json::Error);

impl std::fmt::Display for VocabulariesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "This is not a registry of vocabularies: {}", self.0)
    }
}

impl std::error::Error for VocabulariesError {}

impl Default for Vocabularies {
    fn default() -> Self {
        let more_types = || {
            let kind = oxrdf::vocab::rdf::TYPE.into_owned();
            BTreeMap::from([("additionalType".to_owned(), vec![kind])])
        };
        Self(BTreeMap::from([
            ("http://schema.org/".to_owned(), more_types()),
            ("https://schema.org/".to_owned(), more_types()),
            (
                "http://microformats.org/profile/hcard".to_owned(),
                BTreeMap::new(),
            ),
        ]))
    }
}

impl Vocabularies {
    pub fn from_json(json: &str) -> Result<Self, VocabulariesError> {
        #[derive(Deserialize)]
        struct Entry {
            #[serde(default)]
            properties: BTreeMap<String, Property>,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Property {
            #[serde(default)]
            sub_property_of: OneOrMore,
            #[serde(default)]
            equivalent_property: OneOrMore,
        }
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum OneOrMore {
            One(String),
            More(Vec<String>),
        }
        impl Default for OneOrMore {
            fn default() -> Self {
                Self::More(Vec::new())
            }
        }
        let addresses = |names: OneOrMore| {
            let names = match names {
                OneOrMore::One(name) => vec![name],
                OneOrMore::More(names) => names,
            };
            names.into_iter().filter_map(|n| NamedNode::new(n).ok())
        };
        let entries: BTreeMap<String, serde_json::Value> =
            serde_json::from_str(json).map_err(VocabulariesError)?;
        let mut vocabularies = BTreeMap::new();
        for (address, entry) in entries {
            if address.starts_with('@') {
                continue;
            }
            let entry: Entry = serde_json::from_value(entry).map_err(VocabulariesError)?;
            let mut properties = BTreeMap::new();
            for (name, property) in entry.properties {
                let more = addresses(property.sub_property_of)
                    .chain(addresses(property.equivalent_property));
                properties.insert(name, more.collect());
            }
            vocabularies.insert(address, properties);
        }
        Ok(Self(vocabularies))
    }

    /// The vocabulary that a type belongs to.
    pub(super) fn of(&self, kind: &str) -> Vocabulary<'_> {
        let known = self
            .0
            .iter()
            .rev()
            .find(|(start, _)| kind.starts_with(*start));
        if let Some((address, properties)) = known {
            return Vocabulary {
                address: address.clone(),
                properties: Some(properties),
            };
        }
        let host = kind.find("://").map_or(0, |scheme| scheme + 3);
        let address = match kind[host..].rfind(['/', '#']) {
            Some(end) => &kind[..=host + end],
            None => kind,
        };
        Vocabulary {
            address: address.to_owned(),
            properties: None,
        }
    }
}

pub(super) struct Vocabulary<'v> {
    address: String,
    properties: Option<&'v BTreeMap<String, Vec<NamedNode>>>,
}

impl Vocabulary<'_> {
    pub fn property(&self, name: &str, work: &Work) -> Option<NamedNode> {
        let (address, joint) = (&self.address, self.joint());
        if !work.take(address.len() + name.len()) {
            return None;
        }
        NamedNode::new(format!("{address}{joint}{name}")).ok()
    }

    /// The properties that every value of this one also belongs to.
    pub fn equal(&self, property: &NamedNode) -> &[NamedNode] {
        let name = property.as_str().strip_prefix(self.address.as_str());
        name.and_then(|name| name.strip_prefix(self.joint()))
            .and_then(|name| self.properties?.get(name))
            .map_or(&[], Vec::as_slice)
    }

    fn joint(&self) -> &'static str {
        if self.address.ends_with(['/', '#']) {
            ""
        } else {
            "#"
        }
    }
}
