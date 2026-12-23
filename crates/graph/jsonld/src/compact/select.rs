use std::borrow::Cow;

use serde_json::Value;

use crate::context::{Container, Context, Direction, Selector, language_key};
use crate::error::{Error, ErrorCode, invalid};
use crate::iri;
use crate::keyword::{is_keyword, resembles_keyword};
use crate::processor::Processor;
use crate::value::{Object, as_slice, is_graph_object};

const GRAPH_ID: Container = Container::GRAPH.with(Container::ID);
const GRAPH_INDEX: Container = Container::GRAPH.with(Container::INDEX);

#[derive(Default)]
struct Preference {
    containers: Vec<Container>,
}

impl Preference {
    fn with_sets(&mut self, containers: &[Container]) {
        for container in containers {
            self.containers.push(*container);
            self.containers.push(container.with(Container::SET));
        }
    }
}

impl Processor<'_> {
    pub(super) fn compact_iri<'v>(
        &self,
        active: &'v Context,
        iri: &'v str,
        value: Option<&Value>,
        vocab: bool,
        reverse: bool,
    ) -> Result<Cow<'v, str>, Error> {
        if vocab {
            if active.inverse().knows(iri)
                && let Some(term) = self.select_term(active, iri, value, reverse)?
            {
                return Ok(Cow::Borrowed(term));
            }
            if let Some(suffix) = active.vocab_suffix(iri) {
                return Ok(Cow::Borrowed(suffix));
            }
        }
        if let Some(compact) = prefixed(active, iri, value.is_none()) {
            return Ok(Cow::Owned(compact));
        }
        if let Some(scheme) = iri::scheme(iri)
            && !iri[scheme.len() + 1..].starts_with("//")
            && active
                .term(scheme)
                .is_some_and(|definition| definition.prefix)
        {
            return Err(invalid(ErrorCode::IriConfusedWithPrefix, iri));
        }
        if vocab || !self.options.compact_to_relative {
            return Ok(Cow::Borrowed(iri));
        }
        let relative = active
            .base
            .as_deref()
            .and_then(|base| iri::relativize(base, iri))
            .map_or(Cow::Borrowed(iri), Cow::Owned);
        let alias = active
            .term(&relative)
            .and_then(|definition| definition.iri.as_deref())
            .is_some_and(is_keyword);
        if alias || resembles_keyword(&relative) {
            return Ok(Cow::Owned(format!("./{relative}")));
        }
        Ok(relative)
    }

    pub(super) fn alias(&self, active: &Context, keyword: &str) -> Result<String, Error> {
        if !active.inverse().knows(keyword) {
            return Ok(keyword.to_owned());
        }
        Ok(self
            .select_term(active, keyword, None, false)?
            .unwrap_or(keyword)
            .to_owned())
    }

    fn select_term<'c>(
        &self,
        active: &'c Context,
        iri: &str,
        value: Option<&Value>,
        reverse: bool,
    ) -> Result<Option<&'c str>, Error> {
        let value = value.map(|value| match value.get("@preserve") {
            Some(preserved) => as_slice(preserved).first().unwrap_or(value),
            None => value,
        });
        let map = value.and_then(Value::as_object);
        let indexed = map.is_some_and(|map| map.contains_key("@index"));
        let graph = value.is_some_and(is_graph_object);
        let mut preference = Preference::default();
        if indexed && !graph {
            preference.with_sets(&[Container::INDEX]);
        }
        let list = map
            .and_then(|map| map.get("@list"))
            .filter(|_| !reverse)
            .map(as_slice);
        let (mut selector, wanted) = if reverse {
            preference.containers.push(Container::SET);
            (Selector::Type, Cow::Borrowed("@reverse"))
        } else if let Some(items) = list {
            if !indexed {
                preference.containers.push(Container::LIST);
            }
            common(items, active)
        } else if graph {
            let named = map.is_some_and(|map| map.contains_key("@id"));
            preference.for_graph(indexed, named);
            (Selector::Type, Cow::Borrowed("@id"))
        } else {
            preference.for_value(map, indexed)
        };
        preference.containers.push(Container::NONE);
        if !self.is_1_0() {
            if !indexed {
                preference.with_sets(&[Container::INDEX]);
            }
            if map.is_some_and(|map| map.len() == 1 && map.contains_key("@value")) {
                preference.with_sets(&[Container::LANGUAGE]);
            }
        }
        let referenced = map
            .and_then(|map| map.get("@id"))
            .and_then(Value::as_str)
            .filter(|_| matches!(&*wanted, "@id" | "@reverse"));
        let mut preferred: Vec<&str> = Vec::with_capacity(6);
        if wanted == "@reverse" {
            preferred.push("@reverse");
        }
        if let Some(id) = referenced {
            let named = active.inverse().knows(id) && {
                let term = self.compact_iri(active, id, None, true, false)?;
                active
                    .term(&term)
                    .is_some_and(|definition| definition.iri.as_deref() == Some(id))
            };
            preferred.extend(if named {
                ["@vocab", "@id", "@none"]
            } else {
                ["@id", "@vocab", "@none"]
            });
        } else {
            preferred.extend([&*wanted, "@none"]);
            if list.is_some_and(<[Value]>::is_empty) {
                selector = Selector::Any;
            }
        }
        preferred.push("@any");
        if selector == Selector::Language
            && let Some(at) = wanted.find('_')
        {
            preferred.push(&wanted[at..]);
        }
        Ok(active
            .inverse()
            .select(iri, &preference.containers, selector, &preferred))
    }
}

impl Preference {
    fn for_graph(&mut self, indexed: bool, named: bool) {
        if indexed {
            self.with_sets(&[GRAPH_INDEX]);
        }
        if named {
            self.with_sets(&[GRAPH_ID]);
        }
        self.with_sets(&[Container::GRAPH]);
        self.containers.push(Container::SET);
        if !indexed {
            self.with_sets(&[GRAPH_INDEX]);
        }
        if !named {
            self.with_sets(&[GRAPH_ID]);
        }
        self.with_sets(&[Container::INDEX]);
    }

    fn for_value<'v>(
        &mut self,
        map: Option<&'v Object>,
        indexed: bool,
    ) -> (Selector, Cow<'v, str>) {
        let chosen = match map.filter(|map| map.contains_key("@value")) {
            Some(map) => match item_kind(map) {
                Kind::Tagged(_) if indexed => (Selector::Language, Cow::Borrowed("@null")),
                Kind::Tagged(key) => {
                    self.with_sets(&[Container::LANGUAGE]);
                    (Selector::Language, key)
                },
                Kind::Typed(datatype) => (Selector::Type, Cow::Borrowed(datatype)),
                Kind::Plain => (Selector::Language, Cow::Borrowed("@null")),
            },
            None => {
                self.with_sets(&[Container::ID, Container::TYPE]);
                (Selector::Type, Cow::Borrowed("@id"))
            },
        };
        self.containers.push(Container::SET);
        chosen
    }
}

enum Kind<'v> {
    Tagged(Cow<'v, str>),
    Typed(&'v str),
    Plain,
}

fn item_kind(map: &Object) -> Kind<'_> {
    let language = map.get("@language").and_then(Value::as_str);
    let direction = map
        .get("@direction")
        .and_then(Value::as_str)
        .and_then(Direction::parse);
    match (language, direction, map.get("@type")) {
        (None, None, Some(Value::String(datatype))) => Kind::Typed(datatype),
        (None, None, _) => Kind::Plain,
        (language, direction, _) => Kind::Tagged(language_key(language, direction)),
    }
}

fn common<'v>(items: &'v [Value], active: &'v Context) -> (Selector, Cow<'v, str>) {
    if items.is_empty() {
        return (Selector::Language, active.default_language_key());
    }
    let mut language: Option<Cow<'v, str>> = None;
    let mut coercion: Option<&str> = None;
    for item in items {
        let value = item.as_object().filter(|map| map.contains_key("@value"));
        let (item_language, item_type) = match value.map(item_kind) {
            Some(Kind::Tagged(key)) => (key, "@none"),
            Some(Kind::Typed(datatype)) => (Cow::Borrowed("@none"), datatype),
            Some(Kind::Plain) => (Cow::Borrowed("@null"), "@none"),
            None => (Cow::Borrowed("@none"), "@id"),
        };
        language = Some(match language {
            Some(common) if common != item_language && value.is_some() => Cow::Borrowed("@none"),
            Some(common) => common,
            None => item_language,
        });
        coercion = Some(match coercion {
            Some(common) if common != item_type => "@none",
            _ => item_type,
        });
        if language.as_deref() == Some("@none") && coercion == Some("@none") {
            break;
        }
    }
    match coercion {
        Some(coercion) if coercion != "@none" => (Selector::Type, Cow::Borrowed(coercion)),
        _ => (
            Selector::Language,
            language.unwrap_or(Cow::Borrowed("@none")),
        ),
    }
}

fn prefixed(active: &Context, iri: &str, as_term: bool) -> Option<String> {
    active
        .inverse()
        .prefixes_of(iri)
        .map(|(term, suffix)| format!("{term}:{suffix}"))
        .filter(|candidate| match active.term(candidate) {
            Some(definition) => as_term && definition.iri.as_deref() == Some(iri),
            None => true,
        })
        .min_by(|left, right| {
            let lengths = left.chars().count().cmp(&right.chars().count());
            lengths.then_with(|| left.cmp(right))
        })
}
