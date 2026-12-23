use std::sync::Arc;

use serde_json::Value;

use super::{Place, as_graph, expand_value};
use crate::context::{Container, Context, Step};
use crate::error::{Error, ErrorCode, invalid};
use crate::processor::Processor;
use crate::value::{Object, as_slice, into_array, is_graph_object, sorted};

impl Processor<'_> {
    pub(super) fn expand_index(
        &mut self,
        place: Place<'_>,
        key: &str,
        container: Container,
        map: &Object,
    ) -> Result<Value, Error> {
        let by_node = container.has_any(Container::ID.with(Container::TYPE));
        let outer = match &place.active.previous {
            Some(previous) if by_node => previous,
            _ => place.active,
        };
        let mut expanded = Vec::with_capacity(map.len());
        for (index, value) in sorted(map) {
            let scope = outer
                .term(index)
                .and_then(|definition| definition.scope.clone())
                .filter(|_| container.has(Container::TYPE));
            let active = match scope {
                Some(scope) => self.enter_scope(outer, &scope, Step::TYPE)?,
                None => Arc::clone(outer),
            };
            let inner = Place {
                active: &active,
                from_map: true,
                ..place
            };
            for item in self.expand_array(inner, value)? {
                let item = if container.has(Container::GRAPH) && !is_graph_object(&item) {
                    as_graph(item)
                } else {
                    item
                };
                let Value::Object(mut item) = item else {
                    continue;
                };
                if !place.active.means(index, "@none") {
                    label(place.active, key, container, index, &mut item)?;
                }
                expanded.push(Value::Object(item));
            }
        }
        Ok(Value::Array(expanded))
    }
}

fn label(
    active: &Context,
    key: &str,
    container: Container,
    index: &str,
    item: &mut Object,
) -> Result<(), Error> {
    if container.has(Container::INDEX) {
        let name = active
            .term(key)
            .and_then(|definition| definition.index.as_deref())
            .filter(|name| *name != "@index");
        let Some(name) = name else {
            item.entry("@index").or_insert_with(|| Value::from(index));
            return Ok(());
        };
        if let Some(property) = active.expand_vocab(name) {
            prepend(
                item,
                &property,
                expand_value(active, Some(name), &Value::from(index)),
            );
        }
        if item.contains_key("@value") {
            return Err(invalid(
                ErrorCode::InvalidValueObject,
                format!("{key} indexes the value {} by {name}", item["@value"]),
            ));
        }
    } else if container.has(Container::ID) {
        if let Some(id) = active.expand_iri(index, true, false) {
            item.entry("@id").or_insert_with(|| Value::from(id));
        }
    } else if let Some(name) = active.expand_vocab(index) {
        prepend(item, "@type", Value::from(name));
    }
    Ok(())
}

fn prepend(item: &mut Object, key: &str, value: Value) {
    let mut values = vec![value];
    if let Some(existing) = item.remove(key) {
        values.append(&mut into_array(existing));
    }
    item.insert(key.to_owned(), Value::Array(values));
}

pub(super) fn expand_languages(active: &Context, key: &str, map: &Object) -> Result<Value, Error> {
    let direction = active.direction_for(Some(key));
    let mut expanded = Vec::with_capacity(map.len());
    for (language, values) in sorted(map) {
        for item in as_slice(values) {
            let text = match item {
                Value::Null => continue,
                Value::String(text) => text.as_str(),
                _ => {
                    return Err(invalid(
                        ErrorCode::InvalidLanguageMapValue,
                        item.to_string(),
                    ));
                },
            };
            let mut value = Object::new();
            value.insert("@value".to_owned(), Value::from(text));
            if !active.means(language, "@none") {
                value.insert("@language".to_owned(), Value::from(language.as_str()));
            }
            if let Some(direction) = direction {
                value.insert("@direction".to_owned(), Value::from(direction.as_str()));
            }
            expanded.push(Value::Object(value));
        }
    }
    Ok(Value::Array(expanded))
}
