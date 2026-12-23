//! RDFa 1.1 by its [processing sequence](https://www.w3.org/TR/rdfa-core/#s_sequence), whose steps
//! the comments count, with the [rules for HTML](https://www.w3.org/TR/html-rdfa/).

mod attributes;
mod copy;
mod names;
mod processor;
mod vocabulary;

use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use oxiri::Iri;
use oxrdf::vocab::rdf;
use oxrdf::{BlankNode, Literal, NamedNode, NamedNodeRef, NamedOrBlankNode, Term};

pub use processor::processor_graph;
pub use vocabulary::vocabulary_expansion;

use super::literal::{html, plain, time_datatype, xml};
use super::statements::Statements;
use super::tree::{Page, without_fragment};
use super::{HostLanguage, Markup, ReadOptions};
use crate::acquire::page_claims::{ClaimIssue, text_of_term};
use attributes::Attributes;
use names::{Name, Names, prefix_pairs};

const USES_VOCABULARY: NamedNodeRef<'_> =
    NamedNodeRef::new_unchecked("http://www.w3.org/ns/rdfa#usesVocabulary");
const ROLE: NamedNodeRef<'_> =
    NamedNodeRef::new_unchecked("http://www.w3.org/1999/xhtml/vocab#role");

type Node = Rc<NamedOrBlankNode>;

/// The element that a set of lists began with, and whether the lists are about what its children are
/// about instead of its own subject.
type Owner = (usize, bool);

pub(super) fn read<M: Markup>(page: &Page<'_, M>, options: &ReadOptions, out: &mut Statements) {
    let base = Rc::new(page.base.clone());
    let link_types = options.host_language == HostLanguage::Xhtml1;
    let work = out.work.clone();
    let mut reader = Reader {
        page,
        language: options.host_language,
        roles: options.roles,
        out,
        named: HashMap::new(),
        lists: HashMap::new(),
    };
    let mut open = vec![Context {
        place: 0,
        end: page.len(),
        parent_subject: address(&base),
        parent_object: address(&base),
        links: Rc::from([]),
        lists: (0, false),
        names: Names::new(base, page.address.clone(), link_types, work),
        language: page.language.clone(),
    }];
    for place in 1..page.len() {
        if reader.out.too_much() {
            return;
        }
        while let Some(context) = open.pop_if(|context| context.end <= place) {
            reader.close(&context);
        }
        if page.is_element(place) {
            let context = open.last().expect("the document is open");
            open.extend(reader.element(place, context));
        }
    }
    while let Some(context) = open.pop() {
        reader.close(&context);
    }
    copy::patterns(reader.out);
}

struct Reader<'p, 'a, M: Markup> {
    page: &'p Page<'a, M>,
    language: HostLanguage,
    roles: bool,
    out: &'p mut Statements,
    /// The blank nodes that the page names, such as `_:me`.
    named: HashMap<String, Node>,
    /// The unfinished lists.
    lists: HashMap<Owner, BTreeMap<NamedNode, List>>,
}

/// What an element passes on to its children.
struct Context {
    place: usize,
    end: usize,
    parent_subject: Node,
    parent_object: Node,
    /// The links that still need their other end.
    links: Rc<[Link]>,
    /// The lists that are in scope.
    lists: Owner,
    names: Names,
    language: Option<Rc<str>>,
}

enum Link {
    To(NamedNode),
    From(NamedNode),
    List(Owner, NamedNode),
}

struct List {
    place: usize,
    items: Vec<(usize, Term)>,
}

/// An element whose attributes say something.
struct Element<'a> {
    place: usize,
    found: Attributes<'a>,
    names: Names,
    language: Option<Rc<str>>,
    /// Whether it has `rel` or `rev`.
    linked: bool,
}

/// What an element's statements are about.
struct Resources {
    subject: Node,
    /// The other end of its links, and what its children are about.
    object: Option<Node>,
    typed: Option<Node>,
    /// What `property` has for its value.
    value: Option<Node>,
    /// Whether the element says nothing about its subject.
    skip: bool,
}

impl<'a, M: Markup> Reader<'_, 'a, M> {
    fn element(&mut self, place: usize, outer: &Context) -> Option<Context> {
        let root = self.page.parent(place) == 0;
        let mut found = Attributes::of(self.page, place);
        if !found.any && !root && (outer.links.is_empty() || !self.is_head_or_body(place)) {
            return None;
        }
        if self.language == HostLanguage::Html && found.property.is_some() {
            found.keep_full_link_names();
        }

        // Steps 2 to 4
        let mut names = outer.names.clone();
        self.declare(place, &found, &mut names);
        let element = Element {
            place,
            names,
            language: match found.xml_language.or(found.language) {
                Some(language) => Some(language).filter(|l| !l.is_empty()).map(Rc::from),
                None => outer.language.clone(),
            },
            linked: found.rel.is_some() || found.rev.is_some(),
            found,
        };

        // Steps 5 to 7
        let here = self.resources(&element, root, outer);
        if let (Some(types), Some(typed)) = (element.found.type_of, &here.typed) {
            for kind in types.split_ascii_whitespace() {
                let kind_name = element.names.term(kind);
                if let Some(kind) = self.node(place, kind, kind_name) {
                    self.add(place, typed, rdf::TYPE.into_owned(), term(&kind));
                }
            }
        }

        // Steps 8 to 12
        let lists = if root || here.subject != outer.parent_object {
            (place, false)
        } else {
            outer.lists
        };
        let links = self.links(&element, &here, lists);
        self.properties(&element, &here, lists);
        if self.roles {
            self.roles(&element);
        }
        if !here.skip {
            self.complete(place, &here.subject, outer);
        }

        // Step 13
        let Element {
            names, language, ..
        } = element;
        let end = self.page.end(place);
        Some(if here.skip {
            Context {
                place,
                end,
                parent_subject: Rc::clone(&outer.parent_subject),
                parent_object: Rc::clone(&outer.parent_object),
                links: Rc::clone(&outer.links),
                lists,
                names,
                language,
            }
        } else {
            let parent_object = if !links.is_empty() && here.object.is_none() {
                fresh(place)
            } else {
                here.object.unwrap_or_else(|| Rc::clone(&here.subject))
            };
            Context {
                place,
                end,
                // The specification keeps the lists of the subject, and so would put the children's
                // items there. W3C's test 0226 has them where they belong.
                lists: if parent_object == here.subject {
                    lists
                } else {
                    (place, true)
                },
                parent_subject: here.subject,
                parent_object,
                links: links.into(),
                names,
                language,
            }
        })
    }

    /// Steps 2 and 3, and the base that XML gives.
    fn declare(&mut self, place: usize, found: &Attributes<'a>, names: &mut Names) {
        if self.language == HostLanguage::Xml
            && let Some(base) = found.xml_base.and_then(|base| names.resolve(base))
            && let Ok(base) = Iri::parse(base.into_string())
        {
            names.base = Rc::new(without_fragment(base));
        }
        if let Some(vocabulary) = found.vocabulary {
            names.vocabulary = None;
            if !vocabulary.trim_ascii().is_empty()
                && let Some(vocabulary) = names.resolve(vocabulary)
            {
                names.vocabulary = Some(vocabulary.as_str().into());
                let base = address(&names.base);
                let predicate = USES_VOCABULARY.into_owned();
                self.add(place, &base, predicate, vocabulary.into());
            }
        }
        let prefixes = found.prefixes.map(prefix_pairs).unwrap_or_default();
        for (prefix, address) in found.namespaces().chain(prefixes) {
            if names.declare(prefix, address) {
                self.out.warn(place, ClaimIssue::PrefixRedefinition, || {
                    format!("The prefix {prefix} had another meaning before.")
                });
            }
        }
    }

    /// Steps 5 and 6.
    fn resources(&mut self, element: &Element<'a>, root: bool, outer: &Context) -> Resources {
        let Element {
            place,
            found,
            names,
            linked,
            ..
        } = element;
        let place = *place;
        let typed_here = found.type_of.is_some();
        // W3C's test 0297: an `about` that gives nothing still counts here.
        let has_about = root || found.about.is_some();
        let mut resource = |value: Option<&str>| {
            let value = value?;
            self.node(place, value, names.resource(value))
        };
        let about = resource(found.about);
        let target = resource(found.resource).or_else(|| {
            let reference = found.href.or(found.src)?;
            Some(Rc::new(names.resolve(reference)?.into()))
        });
        let page = || root.then(|| address(&names.base));
        let parent = || Rc::clone(&outer.parent_object);
        let anonymous = || typed_here.then(|| fresh(place));
        if *linked {
            let about = about.or_else(page);
            let object = target.or_else(|| about.is_none().then(anonymous).flatten());
            let typed = about.clone().or_else(|| object.clone());
            let typed = typed.filter(|_| typed_here);
            return Resources {
                value: typed.clone().filter(|_| !has_about),
                typed,
                subject: about.unwrap_or_else(parent),
                object,
                skip: false,
            };
        }
        if found.property.is_some() && found.content.is_none() && found.datatype.is_none() {
            let about = about.or_else(page);
            let typed = about.clone().or_else(|| target.clone()).or_else(anonymous);
            let typed = typed.filter(|_| typed_here);
            let nested = typed.clone().filter(|_| !has_about);
            return Resources {
                subject: about.unwrap_or_else(parent),
                object: typed.clone(),
                typed,
                value: target.or(nested),
                skip: false,
            };
        }
        let inherits = self.is_head_or_body(place);
        let own = about
            .or(target)
            .or_else(page)
            .or_else(|| (!inherits).then(anonymous).flatten());
        let skip = own.is_none() && !inherits && found.property.is_none();
        let subject = own.unwrap_or_else(parent);
        Resources {
            typed: Some(Rc::clone(&subject)),
            subject,
            object: None,
            value: None,
            skip,
        }
    }

    /// HTML's `head` and `body` are about the thing that the page is about.
    fn is_head_or_body(&self, place: usize) -> bool {
        self.language != HostLanguage::Xml
            && (self.page.is_html(place, "head") || self.page.is_html(place, "body"))
    }

    /// Steps 9 and 10. Gives the links that the children complete.
    fn links(&mut self, element: &Element<'a>, here: &Resources, lists: Owner) -> Vec<Link> {
        let place = element.place;
        let in_list = element.found.in_list;
        let to = self.predicates(element, element.found.rel.as_deref());
        let from = self.predicates(element, element.found.rev.as_deref());
        let Some(object) = &here.object else {
            let to = to.into_iter().map(|predicate| {
                if in_list {
                    self.list(lists, predicate.clone(), place);
                    Link::List(lists, predicate)
                } else {
                    Link::To(predicate)
                }
            });
            let mut links: Vec<_> = to.collect();
            links.extend(from.into_iter().map(Link::From));
            return links;
        };
        for predicate in to {
            if in_list {
                self.append(lists, predicate, place, term(object));
            } else {
                self.add(place, &here.subject, predicate, term(object));
            }
        }
        for predicate in from {
            self.add(place, object, predicate, term(&here.subject));
        }
        Vec::new()
    }

    /// Step 11.
    fn properties(&mut self, element: &Element<'a>, here: &Resources, lists: Owner) {
        let place = element.place;
        let properties = self.predicates(element, element.found.property);
        if properties.is_empty() {
            return;
        }
        let value = self.value(element, here.value.as_ref());
        for predicate in properties {
            if element.found.in_list {
                self.append(lists, predicate, place, value.clone());
            } else {
                self.add(place, &here.subject, predicate, value.clone());
            }
        }
    }

    fn value(&self, element: &Element<'a>, resource: Option<&Node>) -> Term {
        let (place, found) = (element.place, &element.found);
        let language = element.language.as_deref();
        let is_html = self.language == HostLanguage::Html;
        let date = || {
            let written = found.date_time.filter(|_| is_html);
            let is_time = is_html && self.page.is_html(place, "time");
            written.or_else(|| is_time.then(|| self.page.text(place)))
        };
        let Some(datatype) = found.datatype else {
            let literal = if let Some(content) = found.content {
                plain(content, language)
            } else if let Some(date) = date() {
                match time_datatype(date) {
                    Some(datatype) => Literal::new_typed_literal(date, datatype),
                    None => plain(date, language),
                }
            } else if let Some(resource) = resource {
                return term(resource);
            } else {
                plain(self.page.text(place), language)
            };
            return literal.into();
        };
        let datatype = match element.names.term(datatype.trim_ascii()) {
            Name::Address(datatype) => Some(datatype),
            _ => None,
        };
        let is = |wanted: NamedNodeRef<'_>| datatype.as_ref().is_some_and(|d| *d == wanted);
        if is(rdf::XML_LITERAL) {
            let mut inner = place + 1..self.page.end(place);
            let prefixes = if inner.any(|inner| self.page.is_element(inner)) {
                element.names.declared()
            } else {
                Vec::new()
            };
            let value = xml(self.page, place, &prefixes, self.out.limits.text);
            return Literal::new_typed_literal(value, rdf::XML_LITERAL).into();
        }
        if is_html && is(rdf::HTML) {
            return Literal::new_typed_literal(html(self.page, place), rdf::HTML).into();
        }
        let text = found.content.or_else(date);
        let text = text.unwrap_or_else(|| self.page.text(place));
        if is(rdf::LANG_STRING) || is(rdf::DIR_LANG_STRING) {
            return plain(text, language).into();
        }
        match datatype {
            Some(datatype) => Literal::new_typed_literal(text, datatype).into(),
            None => plain(text, language).into(),
        }
    }

    /// Step 12: gives the outer links this element for their other end.
    fn complete(&mut self, place: usize, node: &Node, outer: &Context) {
        for link in &*outer.links {
            match link {
                Link::To(predicate) => {
                    self.add(place, &outer.parent_subject, predicate.clone(), term(node));
                },
                Link::From(predicate) => {
                    let object = term(&outer.parent_subject);
                    self.add(place, node, predicate.clone(), object);
                },
                Link::List(owner, predicate) => {
                    self.append(*owner, predicate.clone(), place, term(node));
                },
            }
        }
    }

    /// Step 14: writes the lists that began with this element.
    fn close(&mut self, context: &Context) {
        let owners = [
            (false, &context.parent_subject),
            (true, &context.parent_object),
        ];
        let lists = owners.map(|(inner, subject)| {
            let lists = self.lists.remove(&(context.place, inner));
            let lists = lists.unwrap_or_default().into_iter();
            lists.map(move |(predicate, list)| (subject, predicate, list))
        });
        for (number, (subject, predicate, list)) in lists.into_iter().flatten().enumerate() {
            let count = list.items.len();
            let node = |item: usize| {
                let label = format!("page_rdfa_e{}_l{number}_{item}", context.place);
                Rc::new(NamedOrBlankNode::from(BlankNode::new_unchecked(label)))
            };
            let from = |item: usize| {
                if item == count {
                    Term::from(rdf::NIL)
                } else {
                    term(&node(item))
                }
            };
            self.add(list.place, subject, predicate, from(0));
            for (index, (place, item)) in list.items.into_iter().enumerate() {
                let (node, rest) = (node(index), from(index + 1));
                self.add(place, &node, rdf::FIRST.into_owned(), item);
                self.add(place, &node, rdf::REST.into_owned(), rest);
            }
        }
    }

    fn roles(&mut self, element: &Element<'a>) {
        let (place, names) = (element.place, &element.names);
        let id = element.found.id.map(|id| format!("#{id}"));
        let subject = match id.and_then(|id| names.resolve(&id)) {
            Some(address) => address.into(),
            None => BlankNode::new_unchecked(format!("page_rdfa_r{place}")).into(),
        };
        let subject = Rc::new(subject);
        for role in element
            .found
            .role
            .unwrap_or_default()
            .split_ascii_whitespace()
        {
            if let Name::Address(role) = names.role(role) {
                self.add(place, &subject, ROLE.into_owned(), role.into());
            }
        }
    }

    fn add(&mut self, place: usize, subject: &Node, predicate: NamedNode, object: Term) {
        self.out.add(place, (**subject).clone(), predicate, object);
    }

    fn list(
        &mut self,
        owner: Owner,
        predicate: NamedNode,
        place: usize,
    ) -> &mut Vec<(usize, Term)> {
        let lists = self.lists.entry(owner).or_default();
        let items = Vec::new();
        &mut lists
            .entry(predicate)
            .or_insert(List { place, items })
            .items
    }

    fn append(&mut self, owner: Owner, predicate: NamedNode, place: usize, item: Term) {
        if self.out.work.step() && self.out.work.take(text_of_term(&item)) {
            self.list(owner, predicate, place).push((place, item));
        }
    }

    fn predicates(&mut self, element: &Element<'a>, value: Option<&str>) -> Vec<NamedNode> {
        let mut predicates = Vec::new();
        for value in value.unwrap_or_default().split_ascii_whitespace() {
            match element.names.term(value) {
                Name::Address(predicate) => predicates.push(predicate),
                name => {
                    self.node(element.place, value, name);
                },
            }
        }
        predicates
    }

    fn node(&mut self, place: usize, value: &str, name: Name<'_>) -> Option<Node> {
        match name {
            Name::Address(node) => return Some(Rc::new(node.into())),
            Name::Blank(label) => {
                let next = self.named.len();
                let node = self.named.entry(label.to_owned()).or_insert_with(|| {
                    Rc::new(BlankNode::new_unchecked(format!("page_rdfa_n{next}")).into())
                });
                return Some(Rc::clone(node));
            },
            Name::UnknownTerm => self.out.warn(place, ClaimIssue::UnresolvedTerm, || {
                format!("The word {value} has no meaning here.")
            }),
            Name::UnknownPrefix => self.out.warn(place, ClaimIssue::UnresolvedPrefix, || {
                format!("The prefix of {value} is not declared.")
            }),
        }
        None
    }
}

fn term(node: &Node) -> Term {
    (**node).clone().into()
}

fn address(address: &Iri<String>) -> Node {
    Rc::new(NamedNode::new_unchecked(address.as_str()).into())
}

/// The blank node of an element.
fn fresh(place: usize) -> Node {
    Rc::new(BlankNode::new_unchecked(format!("page_rdfa_e{place}")).into())
}
