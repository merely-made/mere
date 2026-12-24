use std::borrow::Cow;
use std::sync::Arc;

use serde_json::Value;

use crate::context::{Container, Context};
use crate::error::{Error, ErrorCode, invalid};
use crate::processor::Processor;
use crate::value::{Object, add_value, as_slice, into_array, is_graph_object, is_only, single};

impl Processor<'_> {
    pub(super) fn compact_property(
        &mut self,
        active: &Arc<Context>,
        inside: Option<&str>,
        result: &mut Object,
        expanded: &str,
        value: &Value,
    ) -> Result<(), Error> {
        let reverse = inside == Some("@reverse");
        if value.as_array().is_some_and(Vec::is_empty) {
            let property = self.compact_iri(active, expanded, Some(value), true, reverse)?;
            let nest = nest(active, result, &property)?;
            add_value(nest, &property, Value::Array(Vec::new()), true);
            return Ok(());
        }
        for item in as_slice(value) {
            let property = self.compact_iri(active, expanded, Some(item), true, reverse)?;
            if let Some(items) = item.get("@list") {
                self.compact_list(active, result, (expanded, property), item, items)?;
            } else if is_graph_object(item) {
                self.compact_graph(active, result, &property, item)?;
            } else {
                self.compact_item(active, result, &property, item)?;
            }
        }
        Ok(())
    }

    fn is_grouped(&self, container: Container, property: &str) -> bool {
        container.has(Container::SET)
            || matches!(property, "@graph" | "@list")
            || !self.options.compact_arrays
    }

    fn compact_list(
        &mut self,
        active: &Arc<Context>,
        result: &mut Object,
        (expanded, chosen): (&str, Cow<'_, str>),
        list: &Value,
        items: &Value,
    ) -> Result<(), Error> {
        let taken = active.container(Some(&chosen)).has(Container::LIST)
            && nest(active, result, &chosen)?.contains_key(&*chosen);
        let property = if taken { expanded } else { &*chosen };
        let container = active.container(Some(property));
        let compacted = into_array(self.compact_element(active, Some(property), items)?);
        if container.has(Container::LIST) {
            let nest = nest(active, result, property)?;
            if nest.contains_key(property) {
                return Err(invalid(
                    ErrorCode::InvalidSetOrListObject,
                    format!("{expanded} has several lists and only list terms to hold them"),
                ));
            }
            nest.insert(property.to_owned(), Value::Array(compacted));
            return Ok(());
        }
        let mut map = Object::new();
        map.insert(self.alias(active, "@list")?, Value::Array(compacted));
        if let Some(index) = list.get("@index") {
            map.insert(self.alias(active, "@index")?, index.clone());
        }
        let grouped = self.is_grouped(container, property);
        let nest = nest(active, result, property)?;
        add_value(nest, property, Value::Object(map), grouped);
        Ok(())
    }

    fn compact_graph(
        &mut self,
        active: &Arc<Context>,
        result: &mut Object,
        property: &str,
        graph: &Value,
    ) -> Result<(), Error> {
        let container = active.container(Some(property));
        let grouped = self.is_grouped(container, property);
        let compacted = self.compact_element(active, Some(property), &graph["@graph"])?;
        let id = match graph.get("@id").and_then(Value::as_str) {
            Some(id) => Some(
                self.compact_iri(active, id, None, false, false)?
                    .into_owned(),
            ),
            None => None,
        };
        let simple = id.is_none();
        if container.has(Container::GRAPH.with(Container::ID)) {
            let key = match id {
                Some(id) => id,
                None => self.alias(active, "@none")?,
            };
            let map = keyed(nest(active, result, property)?, property)?;
            add_value(map, &key, compacted, grouped);
            return Ok(());
        }
        if container.has(Container::GRAPH) && simple {
            let several = compacted.as_array().is_some_and(|nodes| nodes.len() > 1);
            let compacted = if several {
                single(&self.alias(active, "@included")?, compacted)
            } else {
                compacted
            };
            if container.has(Container::INDEX) {
                let key = match graph.get("@index").and_then(Value::as_str) {
                    Some(index) => index.to_owned(),
                    None => self.alias(active, "@none")?,
                };
                let map = keyed(nest(active, result, property)?, property)?;
                add_value(map, &key, compacted, grouped);
            } else {
                add_value(
                    nest(active, result, property)?,
                    property,
                    compacted,
                    grouped,
                );
            }
            return Ok(());
        }
        let mut map = Object::new();
        map.insert(self.alias(active, "@graph")?, compacted);
        if let Some(id) = id {
            map.insert(self.alias(active, "@id")?, Value::from(id));
        }
        if let Some(index) = graph.get("@index") {
            map.insert(self.alias(active, "@index")?, index.clone());
        }
        let nest = nest(active, result, property)?;
        add_value(nest, property, Value::Object(map), grouped);
        Ok(())
    }

    fn compact_item(
        &mut self,
        active: &Arc<Context>,
        result: &mut Object,
        property: &str,
        item: &Value,
    ) -> Result<(), Error> {
        let container = active.container(Some(property));
        let grouped = self.is_grouped(container, property);
        let mut compacted = if item.is_null() && grouped {
            Value::Array(Vec::new())
        } else {
            self.compact_element(active, Some(property), item)?
        };
        let maps = Container::LANGUAGE
            .with(Container::INDEX)
            .with(Container::ID)
            .with(Container::TYPE);
        if !container.has_any(maps) || container.has(Container::GRAPH) {
            let literal = active.coercion(Some(property)) == Some("@json");
            let nest = nest(active, result, property)?;
            if literal && !nest.contains_key(property) {
                nest.insert(property.to_owned(), compacted);
            } else {
                add_value(nest, property, compacted, grouped);
            }
            return Ok(());
        }
        let key = self.map_key(active, property, container, item, &mut compacted)?;
        let key = match key {
            Some(key) => key,
            None => self.alias(active, "@none")?,
        };
        let map = keyed(nest(active, result, property)?, property)?;
        add_value(map, &key, compacted, grouped);
        Ok(())
    }

    fn map_key(
        &mut self,
        active: &Arc<Context>,
        property: &str,
        container: Container,
        item: &Value,
        compacted: &mut Value,
    ) -> Result<Option<String>, Error> {
        let text = |key| item.get(key).and_then(Value::as_str).map(str::to_owned);
        if container.has(Container::LANGUAGE) {
            if let Some(value) = item.get("@value") {
                *compacted = value.clone();
            }
            return Ok(text("@language"));
        }
        if container.has(Container::INDEX) {
            let index = active
                .term(property)
                .and_then(|definition| definition.index.as_deref())
                .filter(|index| *index != "@index");
            let Some(index) = index else {
                return Ok(text("@index"));
            };
            let Some(expanded) = active.expand_vocab(index) else {
                return Ok(None);
            };
            if item.get(&*expanded).is_some() && compacted.get(index).is_some() {
                return Ok(take_key(compacted, index));
            }
            let key = self.compact_iri(active, &expanded, None, true, false)?;
            return Ok(take_key(compacted, &key));
        }
        if container.has(Container::ID) {
            return Ok(take_key(compacted, &self.alias(active, "@id")?));
        }
        let key = take_key(compacted, &self.alias(active, "@type")?);
        let id = self.alias(active, "@id")?;
        if compacted.as_object().is_some_and(|map| is_only(map, &id))
            && let Some(iri) = item.get("@id")
        {
            let reference = single("@id", iri.clone());
            *compacted = self.compact_element(active, Some(property), &reference)?;
        }
        Ok(key)
    }
}

fn take_key(compacted: &mut Value, key: &str) -> Option<String> {
    let map = compacted.as_object_mut()?;
    if !as_slice(map.get(key)?).first()?.is_string() {
        return None;
    }
    let mut values = into_array(map.remove(key)?).into_iter();
    let first = values.next()?;
    let rest: Vec<Value> = values.collect();
    if !rest.is_empty() {
        add_value(map, key, Value::Array(rest), false);
    }
    first.as_str().map(str::to_owned)
}

fn nest<'r>(
    active: &Context,
    result: &'r mut Object,
    property: &str,
) -> Result<&'r mut Object, Error> {
    let nest = active
        .term(property)
        .and_then(|definition| definition.nest.as_deref());
    let Some(nest) = nest else {
        return Ok(result);
    };
    if !active.means(nest, "@nest") {
        return Err(invalid(ErrorCode::InvalidNestValue, nest));
    }
    keyed(result, nest)
}

fn keyed<'r>(result: &'r mut Object, key: &str) -> Result<&'r mut Object, Error> {
    result
        .entry(key)
        .or_insert_with(|| Value::Object(Object::new()))
        .as_object_mut()
        .ok_or_else(|| {
            invalid(
                ErrorCode::InvalidTermDefinition,
                format!("{key} would have to be both a map and a value"),
            )
        })
}
