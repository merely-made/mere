mod keywords;
mod maps;

use std::sync::Arc;

use serde_json::Value;

use self::maps::expand_languages;
use crate::Document;
use crate::context::{Container, Context, Scope, Step};
use crate::error::{Error, ErrorCode, invalid};
use crate::iri;
use crate::keyword::is_keyword;
use crate::processor::Processor;
use crate::value::{
    Object, add_value, as_slice, into_array, is_list_object, is_only, is_value_object, single,
    sorted,
};

#[derive(Clone, Copy)]
struct Place<'p> {
    active: &'p Arc<Context>,
    property: Option<&'p str>,
    base: Option<&'p Arc<str>>,
    frame: bool,
    from_map: bool,
}

impl Place<'_> {
    fn is_free_floating(&self) -> bool {
        matches!(self.property, None | Some("@graph"))
    }

    fn scope(&self) -> Option<Scope> {
        self.active.term(self.property?)?.scope.clone()
    }
}

struct Node {
    type_scoped: Arc<Context>,
    json: bool,
    result: Object,
}

impl Processor<'_> {
    pub(crate) fn expand_document(&mut self, document: Document<'_>) -> Result<Value, Error> {
        Ok(contents(self.expand_whole(document, false)?))
    }

    /// Says beside the expanded frame whether it had `@graph` at its top.
    pub(crate) fn expand_frame(&mut self, frame: Document<'_>) -> Result<(Value, bool), Error> {
        let expanded = self.expand_whole(frame, true)?;
        let graph = expanded
            .as_ref()
            .and_then(|expanded| expanded.get("@graph"));
        let has_graph = graph.is_some();
        Ok((contents(expanded), has_graph))
    }

    fn expand_whole(
        &mut self,
        document: Document<'_>,
        frame: bool,
    ) -> Result<Option<Value>, Error> {
        let origin = document.url.or(self.options.base.as_deref());
        let base: Option<Arc<str>> = origin.map(Arc::from);
        let mut active = Context::initial(self.fresh_id(), base.clone());
        if let Some(chosen) = &self.options.base {
            active.base = Some(Arc::from(chosen.as_str()));
        }
        let mut active = Arc::new(active);
        if let Some(context) = &self.options.expand_context {
            let local = context.get("@context").unwrap_or(context);
            active = self.enter(&active, local, base.as_ref())?;
        }
        if let Some(url) = document.context_url {
            active = self.enter(&active, &Value::from(url), Some(&Arc::from(url)))?;
        }
        let place = Place {
            active: &active,
            property: None,
            base: base.as_ref(),
            frame,
            from_map: false,
        };
        self.expand_element(place, document.value)
    }

    fn expand_element(
        &mut self,
        place: Place<'_>,
        element: &Value,
    ) -> Result<Option<Value>, Error> {
        match element {
            Value::Null => Ok(None),
            Value::Array(items) => {
                self.nested(|processor| processor.expand_items(place, items).map(Some))
            },
            Value::Object(map) => self.nested(|processor| processor.expand_map(place, map)),
            _ if place.is_free_floating() => Ok(None),
            scalar => {
                let scoped = match place.scope() {
                    // Unlike before an object, protected terms stay protected
                    Some(scope) => self.enter_scope(place.active, &scope, Step::EMBEDDED)?,
                    None => Arc::clone(place.active),
                };
                Ok(Some(expand_value(&scoped, place.property, scalar)))
            },
        }
    }

    fn expand_items(&mut self, place: Place<'_>, items: &[Value]) -> Result<Value, Error> {
        let lists = place.active.container(place.property).has(Container::LIST);
        let mut result = Vec::with_capacity(items.len());
        for item in items {
            match self.expand_element(place, item)? {
                Some(list @ Value::Array(_)) if lists => result.push(single("@list", list)),
                Some(Value::Array(mut values)) => result.append(&mut values),
                Some(value) => result.push(value),
                None => {},
            }
        }
        Ok(Value::Array(result))
    }

    fn expand_array(&mut self, place: Place<'_>, element: &Value) -> Result<Vec<Value>, Error> {
        Ok(self
            .expand_element(place, element)?
            .map_or_else(Vec::new, into_array))
    }

    fn expand_map(&mut self, place: Place<'_>, element: &Object) -> Result<Option<Value>, Error> {
        let scope = place.scope();
        let mut active = match &place.active.previous {
            Some(previous) if !place.from_map && starts_a_node(place.active, element) => {
                Arc::clone(previous)
            },
            _ => Arc::clone(place.active),
        };
        if let Some(scope) = scope {
            active = self.enter_scope(&active, &scope, Step::PROPERTY)?;
        }
        if let Some(local) = element.get("@context") {
            active = self.enter(&active, local, place.base)?;
        }
        let type_scoped = Arc::clone(&active);
        let entries = sorted(element);
        for (key, value) in &entries {
            if !active.means(key, "@type") {
                continue;
            }
            let mut names: Vec<_> = as_slice(value).iter().filter_map(Value::as_str).collect();
            names.sort_unstable();
            for name in names {
                if let Some(scope) = type_scoped.term(name).and_then(|term| term.scope.as_ref()) {
                    active = self.enter_scope(&active, scope, Step::TYPE)?;
                }
            }
        }
        let json = entries
            .iter()
            .find(|(key, _)| active.means(key, "@type"))
            .and_then(|(_, types)| as_slice(types).last()?.as_str())
            .is_some_and(|name| active.means(name, "@json"));
        let mut node = Node {
            type_scoped,
            json,
            result: Object::new(),
        };
        let place = Place {
            active: &active,
            ..place
        };
        self.expand_entries(place, &mut node, &entries)?;
        finish(place, node.result)
    }

    fn expand_entries(
        &mut self,
        place: Place<'_>,
        node: &mut Node,
        entries: &[(&String, &Value)],
    ) -> Result<(), Error> {
        let mut nests = Vec::new();
        for (key, value) in entries {
            if *key == "@context" {
                continue;
            }
            let Some(property) = place.active.expand_vocab(key) else {
                continue;
            };
            if is_keyword(&property) {
                check_repetition(place, node, &property, self.is_1_0())?;
                if property == "@nest" {
                    nests.push((key.as_str(), *value));
                } else {
                    self.expand_keyword(place, node, &property, value)?;
                }
            } else if property.contains(':') {
                self.expand_property(place, node, key, &property, value)?;
            }
        }
        for (nesting, value) in nests {
            self.expand_nested(place, node, nesting, value)?;
        }
        Ok(())
    }

    fn expand_nested(
        &mut self,
        place: Place<'_>,
        node: &mut Node,
        nesting: &str,
        value: &Value,
    ) -> Result<(), Error> {
        let refused = || invalid(ErrorCode::InvalidNestValue, value.to_string());
        for nested in as_slice(value) {
            let map = nested.as_object().ok_or_else(refused)?;
            if map.keys().any(|key| place.active.means(key, "@value")) {
                return Err(refused());
            }
            let scope = place
                .active
                .term(nesting)
                .and_then(|term| term.scope.clone());
            let active = match scope {
                Some(scope) => self.enter_scope(place.active, &scope, Step::PROPERTY)?,
                None => Arc::clone(place.active),
            };
            let place = Place {
                active: &active,
                property: Some(nesting),
                ..place
            };
            self.nested(|processor| processor.expand_entries(place, node, &sorted(map)))?;
        }
        Ok(())
    }

    fn expand_property(
        &mut self,
        place: Place<'_>,
        node: &mut Node,
        key: &str,
        property: &str,
        value: &Value,
    ) -> Result<(), Error> {
        let definition = place.active.term(key).cloned();
        let container = place.active.container(Some(key));
        let inner = Place {
            property: Some(key),
            from_map: false,
            ..place
        };
        let mapped = Container::INDEX.with(Container::ID).with(Container::TYPE);
        let coercion = place.active.coercion(Some(key));
        let expanded = match value {
            value if coercion == Some("@json") => {
                let mut literal = Object::new();
                literal.insert("@value".to_owned(), value.clone());
                literal.insert("@type".to_owned(), Value::from("@json"));
                Some(Value::Object(literal))
            },
            Value::Object(map) if container.has(Container::LANGUAGE) => {
                Some(expand_languages(place.active, key, map)?)
            },
            Value::Object(map) if container.has_any(mapped) => {
                Some(self.expand_index(inner, key, container, map)?)
            },
            value => self.expand_element(inner, value)?,
        };
        let Some(mut expanded) = expanded else {
            return Ok(());
        };
        if container.has(Container::LIST) && !is_list_object(&expanded) {
            expanded = single("@list", Value::Array(into_array(expanded)));
        }
        if container.has(Container::GRAPH)
            && !container.has_any(Container::ID.with(Container::INDEX))
        {
            let graphs = into_array(expanded).into_iter();
            expanded = graphs.map(as_graph).collect();
        }
        if definition.is_some_and(|definition| definition.reverse) {
            let reversed = reverse_map(&mut node.result);
            for item in into_array(expanded) {
                check_reversed(&item)?;
                add_value(reversed, property, item, true);
            }
        } else {
            add_value(&mut node.result, property, expanded, true);
        }
        Ok(())
    }
}

fn contents(expanded: Option<Value>) -> Value {
    Value::Array(match expanded {
        None => Vec::new(),
        Some(Value::Object(mut map)) if is_only(&map, "@graph") => into_array(map["@graph"].take()),
        Some(expanded) => into_array(expanded),
    })
}

fn as_graph(value: Value) -> Value {
    single("@graph", Value::Array(into_array(value)))
}

fn reverse_map(result: &mut Object) -> &mut Object {
    result
        .entry("@reverse")
        .or_insert_with(|| Value::Object(Object::new()))
        .as_object_mut()
        .expect("the reverse map is always built as a map")
}

fn check_reversed(item: &Value) -> Result<(), Error> {
    if is_value_object(item) || is_list_object(item) {
        return Err(invalid(
            ErrorCode::InvalidReversePropertyValue,
            item.to_string(),
        ));
    }
    Ok(())
}

fn check_repetition(
    place: Place<'_>,
    node: &Node,
    keyword: &str,
    is_1_0: bool,
) -> Result<(), Error> {
    if place.property == Some("@reverse") {
        return Err(invalid(ErrorCode::InvalidReversePropertyMap, keyword));
    }
    let repeatable = matches!(keyword, "@included" | "@type") && !is_1_0;
    if node.result.contains_key(keyword) && !repeatable {
        return Err(invalid(ErrorCode::CollidingKeywords, keyword));
    }
    Ok(())
}

fn starts_a_node(active: &Context, element: &Object) -> bool {
    let only_an_id = element.len() == 1 && element.keys().all(|key| active.means(key, "@id"));
    !only_an_id && !element.keys().any(|key| active.means(key, "@value"))
}

fn expand_value(active: &Context, property: Option<&str>, value: &Value) -> Value {
    let coercion = active.coercion(property);
    if let Value::String(text) = value
        && matches!(coercion, Some("@id" | "@vocab"))
    {
        let iri = active.expand_iri(text, true, coercion == Some("@vocab"));
        return single("@id", iri.map_or(Value::Null, Value::from));
    }
    let mut result = Object::new();
    result.insert("@value".to_owned(), value.clone());
    match coercion {
        Some(coercion) if !matches!(coercion, "@id" | "@vocab" | "@none") => {
            result.insert("@type".to_owned(), Value::from(coercion));
        },
        _ if value.is_string() => {
            if let Some(language) = active.language_for(property) {
                result.insert("@language".to_owned(), Value::from(language));
            }
            if let Some(direction) = active.direction_for(property) {
                result.insert("@direction".to_owned(), Value::from(direction.as_str()));
            }
        },
        _ => {},
    }
    Value::Object(result)
}

fn finish(place: Place<'_>, mut result: Object) -> Result<Option<Value>, Error> {
    if result.contains_key("@value") {
        if !check_value_object(&result, place.frame)? {
            return Ok(None);
        }
    } else {
        if let Some(types) = result.get_mut("@type")
            && !types.is_array()
        {
            *types = Value::Array(vec![types.take()]);
        }
        let container = ["@set", "@list"]
            .into_iter()
            .find(|key| result.contains_key(*key));
        if let Some(container) = container {
            if result.keys().any(|key| key != container && key != "@index") {
                return Err(invalid(
                    ErrorCode::InvalidSetOrListObject,
                    Value::Object(result).to_string(),
                ));
            }
            if container == "@set" {
                let members = result["@set"].take();
                return Ok(Some(members).filter(|members| !members.is_null()));
            }
        }
    }
    let dropped = is_only(&result, "@language")
        || place.is_free_floating()
            && (result.contains_key("@value")
                || result.contains_key("@list")
                || !place.frame && (result.is_empty() || is_only(&result, "@id")));
    Ok((!dropped).then_some(Value::Object(result)))
}

fn check_value_object(result: &Object, frame: bool) -> Result<bool, Error> {
    let refused = |code| invalid(code, Value::Object(result.clone()).to_string());
    let known = |key: &str| {
        matches!(
            key,
            "@direction" | "@index" | "@language" | "@type" | "@value"
        )
    };
    let tagged = result.contains_key("@language") || result.contains_key("@direction");
    if !result.keys().all(|key| known(key)) || tagged && result.contains_key("@type") {
        return Err(refused(ErrorCode::InvalidValueObject));
    }
    if result
        .get("@type")
        .is_some_and(|coercion| coercion == "@json")
    {
        return Ok(true);
    }
    let value = &result["@value"];
    if value.is_null() || value.as_array().is_some_and(Vec::is_empty) {
        return Ok(false);
    }
    let wildcard = |item: &Value| frame && item.as_object().is_some_and(Object::is_empty);
    let texts = as_slice(value)
        .iter()
        .all(|item| item.is_string() || wildcard(item));
    if result.contains_key("@language") && !texts {
        return Err(refused(ErrorCode::InvalidLanguageTaggedValue));
    }
    if let Some(types) = result.get("@type") {
        let one = types.is_string() || frame;
        let named = |item: &Value| item.as_str().is_some_and(iri::is_iri) || wildcard(item);
        if !one || !as_slice(types).iter().all(named) {
            return Err(refused(ErrorCode::InvalidTypedValue));
        }
    }
    Ok(true)
}
