//! [Microdata to RDF](https://www.w3.org/TR/microdata-rdf/), whose steps the comments count.

mod vocabularies;

use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

use oxrdf::vocab::{rdf, xsd};
use oxrdf::{BlankNode, Literal, NamedNode, NamedOrBlankNode, Term};

pub use vocabularies::{Vocabularies, VocabulariesError};

use super::literal::{plain, time_datatype};
use super::statements::Statements;
use super::tree::{HTML, Page, resolve};
use super::{Content, Markup, ReadOptions};
use crate::acquire::page_claims::text_of_term;
use vocabularies::Vocabulary;

pub(super) fn read<M: Markup>(page: &Page<'_, M>, options: &ReadOptions, out: &mut Statements) {
    let found = Found::on(page);
    let mut reader = Reader {
        page,
        vocabularies: &options.vocabularies,
        out,
        found: &found,
        waiting: VecDeque::new(),
        met: HashSet::new(),
        parts: HashMap::new(),
    };
    for item in &found.top {
        reader.wait(*item, None);
    }
    while let Some((item, kind)) = reader.waiting.pop_front() {
        reader.item(item, kind);
        if reader.out.too_much() {
            return;
        }
    }
    if let Some(item) = first_in_a_circle(&reader.parts) {
        reader.out.error(item, "This item is a part of itself.");
    }
}

/// The page's microdata. One pass reads it, because `itemref` can lead to an element many times.
struct Found<'a> {
    /// The items without `itemprop` and `itemprop-reverse`.
    top: Vec<usize>,
    items: HashMap<usize, Item<'a>>,
    properties: HashMap<usize, Property<'a>>,
    /// The properties by the innermost item around them. 0 has those outside of all items.
    inside: HashMap<usize, Vec<usize>>,
    /// The first element with each `id`, and the innermost item around it.
    ids: HashMap<&'a str, (usize, usize)>,
}

struct Item<'a> {
    id: Option<&'a str>,
    types: Rc<[NamedNode]>,
    references: &'a str,
}

struct Property<'a> {
    names: &'a str,
    reverse_names: &'a str,
    value: Value<'a>,
    language: Option<Rc<str>>,
}

/// Where a property has its value.
enum Value<'a> {
    Item,
    Address(&'a str),
    Content(&'a str),
    Number(&'a str),
    Time(Option<&'a str>),
    Text,
    Nothing,
}

impl<'a> Found<'a> {
    fn on<M: Markup>(page: &Page<'a, M>) -> Self {
        let mut found = Self {
            top: Vec::new(),
            items: HashMap::new(),
            properties: HashMap::new(),
            inside: HashMap::new(),
            ids: HashMap::new(),
        };
        let mut around = vec![(usize::MAX, 0)];
        let mut language = vec![(usize::MAX, page.language.clone())];
        for place in 1..page.len() {
            while around.pop_if(|(end, _)| *end <= place).is_some() {}
            while language.pop_if(|(end, _)| *end <= place).is_some() {}
            let Content::Element {
                namespace: HTML,
                name: element,
            } = page.content(place)
            else {
                continue;
            };
            let owner = around.last().map_or(0, |(_, item)| *item);
            let (mut is_item, mut id, mut types, mut references) = (false, None, "", "");
            let (mut names, mut reverse_names) = (None, None);
            let (mut lang, mut xml_lang) = (None, None);
            for (name, value) in page.attributes(place) {
                match &*name {
                    "itemscope" => is_item = true,
                    "itemid" => id = Some(value),
                    "itemtype" => types = value,
                    "itemref" => references = value,
                    "itemprop" => names = Some(value),
                    "itemprop-reverse" => reverse_names = Some(value),
                    "id" if !value.is_empty() => {
                        found.ids.entry(value).or_insert((place, owner));
                    },
                    "lang" => lang = Some(value),
                    "xml:lang" => xml_lang = Some(value),
                    _ => {},
                }
            }
            if let Some(tag) = lang.or(xml_lang) {
                let tag = Some(tag).filter(|tag| !tag.is_empty()).map(Rc::from);
                language.push((page.end(place), tag));
            }
            let is_part = names.is_some() || reverse_names.is_some();
            let property = Property {
                names: names.unwrap_or_default().trim_ascii(),
                reverse_names: reverse_names.unwrap_or_default().trim_ascii(),
                value: Value::of(page, place, element),
                language: language.last().and_then(|(_, tag)| tag.clone()),
            };
            if !property.names.is_empty() || !property.reverse_names.is_empty() {
                found.properties.insert(place, property);
                found.inside.entry(owner).or_default().push(place);
            }
            if is_item {
                if !is_part {
                    found.top.push(place);
                }
                let types = types.split_ascii_whitespace();
                let types = types.filter_map(|address| NamedNode::new(address.to_owned()).ok());
                let item = Item {
                    id,
                    types: types.collect(),
                    references,
                };
                found.items.insert(place, item);
                around.push((page.end(place), place));
            }
        }
        found
    }
}

impl<'a> Value<'a> {
    /// By section 5.
    fn of<M: Markup>(page: &Page<'a, M>, place: usize, element: &str) -> Self {
        let attribute = |name| page.attribute(place, name);
        if attribute("itemscope").is_some() {
            return Self::Item;
        }
        if let Some(content) = attribute("content") {
            return Self::Content(content);
        }
        let address = match element {
            "audio" | "embed" | "iframe" | "img" | "source" | "track" | "video" => "src",
            "a" | "area" | "link" => "href",
            "object" => "data",
            "data" | "meter" => return Self::Number(attribute("value").unwrap_or_default()),
            "time" => return Self::Time(attribute("datetime")),
            "meta" => return Self::Content(""),
            _ => return Self::Text,
        };
        attribute(address).map_or(Self::Nothing, Self::Address)
    }
}

struct Reader<'p, 'a, M: Markup> {
    page: &'p Page<'a, M>,
    vocabularies: &'p Vocabularies,
    out: &'p mut Statements,
    found: &'p Found<'a>,
    /// Items to read, each with the type of the item around it, if it has none itself.
    waiting: VecDeque<(usize, Option<Rc<str>>)>,
    met: HashSet<(usize, Option<Rc<str>>)>,
    /// The items that each item has for its properties.
    parts: HashMap<usize, Vec<usize>>,
}

impl<M: Markup> Reader<'_, '_, M> {
    fn wait(&mut self, item: usize, outer: Option<&Rc<str>>) {
        let typed = !self.found.items[&item].types.is_empty();
        let kind = outer.filter(|_| !typed).cloned();
        let length = kind.as_ref().map_or(0, |kind| kind.len());
        if self.out.work.take(length) && self.met.insert((item, kind.clone())) {
            self.waiting.push_back((item, kind));
        }
    }

    /// Generates the triples of an item, by section 6.3.
    fn item(&mut self, item: usize, outer: Option<Rc<str>>) {
        let found = self.found;
        let subject = self.subject(item);
        // Steps 3 to 5
        let types = &found.items[&item].types;
        for kind in &**types {
            let (predicate, kind) = (rdf::TYPE, kind.clone().into());
            self.out.add(item, subject.clone(), predicate, kind);
        }
        let kind = types.first().map(|kind| Rc::from(kind.as_str())).or(outer);
        // Steps 6 to 8
        let vocabulary = kind.as_deref().map(|kind| self.vocabularies.of(kind));
        // Step 9
        for place in self.properties(item) {
            if self.out.too_much() || !self.out.work.step() {
                return;
            }
            let property = &found.properties[&place];
            let predicates = self.predicates(property.names, vocabulary.as_ref());
            let reverse = self.predicates(property.reverse_names, vocabulary.as_ref());
            if predicates.is_empty() && reverse.is_empty() {
                continue;
            }
            let Some(value) = self.value(place, property) else {
                continue;
            };
            self.out.work.take(text_of_term(&value));
            if matches!(property.value, Value::Item) {
                self.wait(place, kind.as_ref());
                self.parts.entry(item).or_default().push(place);
            }
            for predicate in predicates {
                let equal = vocabulary.as_ref().map(|v| v.equal(&predicate));
                let equal = equal.unwrap_or_default().iter().cloned();
                for predicate in std::iter::once(predicate).chain(equal) {
                    self.out
                        .add(place, subject.clone(), predicate, value.clone());
                }
            }
            if let Ok(value) = NamedOrBlankNode::try_from(value) {
                for predicate in reverse {
                    let object = subject.clone().into();
                    self.out.add(place, value.clone(), predicate, object);
                }
            }
        }
    }

    fn resolve(&self, reference: &str) -> Option<NamedNode> {
        let base = &self.page.base;
        let length = base.as_str().len() + reference.len();
        self.out
            .work
            .take(length)
            .then(|| resolve(base, reference))?
    }

    fn subject(&self, item: usize) -> NamedOrBlankNode {
        let address = self.found.items[&item].id.and_then(|id| self.resolve(id));
        address.map_or_else(
            || BlankNode::new_unchecked(format!("page_microdata_e{item}")).into(),
            NamedOrBlankNode::from,
        )
    }

    /// The properties of an item in document order, those that `itemref` adds too.
    fn properties(&self, item: usize) -> Vec<usize> {
        let found = self.found;
        let mut properties = found.inside.get(&item).cloned().unwrap_or_default();
        for id in found.items[&item].references.split_ascii_whitespace() {
            let near = found.ids.get(id).and_then(|(place, owner)| {
                let all = found.inside.get(owner)?;
                let start = all.partition_point(|property| property < place);
                let end = all.partition_point(|property| *property < self.page.end(*place));
                Some(&all[start..end])
            });
            let near = near.unwrap_or_default();
            if !self.out.work.step() || !self.out.work.take(size_of_val(near)) {
                break;
            }
            properties.extend(near);
        }
        properties.sort_unstable();
        properties.dedup();
        properties.retain(|property| *property != item);
        properties
    }

    /// The properties that names stand for. Names that give no address are left out.
    fn predicates(&self, names: &str, vocabulary: Option<&Vocabulary<'_>>) -> Vec<NamedNode> {
        let predicate = |name: &str| {
            NamedNode::new(name.to_owned())
                .ok()
                .or_else(|| match vocabulary {
                    Some(vocabulary) => vocabulary.property(name, &self.out.work),
                    None => self.resolve(&format!("#{name}")),
                })
        };
        names
            .split_ascii_whitespace()
            .filter_map(predicate)
            .collect()
    }

    fn value(&self, place: usize, property: &Property<'_>) -> Option<Term> {
        let language = property.language.as_deref();
        let literal = match property.value {
            Value::Item => return Some(self.subject(place).into()),
            Value::Nothing => return None,
            Value::Address(reference) => return self.resolve(reference).map(Term::from),
            Value::Content(content) => plain(content, language),
            Value::Number(value) => number(value),
            Value::Text => plain(self.page.text(place), language),
            Value::Time(written) => {
                let value = written.unwrap_or_else(|| self.page.text(place));
                match time_datatype(value) {
                    Some(datatype) => Literal::new_typed_unchecked(value.to_owned(), datatype),
                    None => plain(value, language),
                }
            },
        };
        Some(literal.into())
    }
}

/// The value of `data` or `meter`.
fn number(value: &str) -> Literal {
    let digits = |text: &str| text.bytes().all(|b| b.is_ascii_digit());
    let unsigned = |text| str::strip_prefix(text, ['+', '-']).unwrap_or(text);
    let written = unsigned(value);
    if !written.is_empty() && digits(written) {
        return Literal::new_typed_unchecked(value.to_owned(), xsd::INTEGER);
    }
    let (mantissa, exponent) = match written.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (mantissa, unsigned(exponent)),
        None => (written, "0"),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let is_double = [whole, fraction, exponent].into_iter().all(digits)
        && !(whole.is_empty() && fraction.is_empty())
        && !exponent.is_empty();
    if is_double || written == "INF" || value == "NaN" {
        Literal::new_typed_unchecked(value.to_owned(), xsd::DOUBLE)
    } else {
        Literal::from(value.to_owned())
    }
}

/// The first item found that is a part of a part of itself.
fn first_in_a_circle(parts: &HashMap<usize, Vec<usize>>) -> Option<usize> {
    let mut wholes: Vec<_> = parts.keys().copied().collect();
    wholes.sort_unstable();
    let mut done = HashSet::new();
    for whole in wholes {
        let mut around = HashSet::from([whole]);
        // The items around this place, each with the number of its parts that were followed
        let mut open = vec![(whole, 0)];
        while let Some((item, followed)) = open.last_mut() {
            let next = parts.get(item).and_then(|parts| parts.get(*followed));
            let Some(part) = next.filter(|_| !done.contains(item)) else {
                around.remove(item);
                done.insert(*item);
                open.pop();
                continue;
            };
            *followed += 1;
            if !around.insert(*part) {
                return Some(*part);
            }
            open.push((*part, 0));
        }
    }
    None
}
