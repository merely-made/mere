mod items;
mod select;

use std::sync::Arc;

use serde_json::Value;

use crate::context::{Container, Context, Direction, Step};
use crate::error::Error;
use crate::processor::Processor;
use crate::value::{Object, add_value, as_slice, is_list_object, is_only, is_scalar, sorted};

impl Processor<'_> {
    pub(crate) fn compact_document(
        &mut self,
        expanded: &Value,
        context: &Value,
        url: Option<&str>,
        keep_graph: bool,
    ) -> Result<Value, Error> {
        let chosen = self.options.base.as_deref();
        let origin: Option<Arc<str>> = url.or(chosen).map(Arc::from);
        let base = chosen.or(url.filter(|_| self.options.compact_to_relative));
        let empty = Context::initial(self.fresh_id(), base.map(Arc::from));
        let local = context.get("@context").unwrap_or(context);
        let active = self.enter(&Arc::new(empty), local, origin.as_ref())?;
        let mut document = match self.compact_element(&active, None, expanded)? {
            Value::Object(map) if !keep_graph => map,
            Value::Array(items) if items.is_empty() => Object::new(),
            other => {
                let nodes = match other {
                    Value::Array(nodes) => nodes,
                    node => vec![node],
                };
                let mut map = Object::new();
                map.insert(self.alias(&active, "@graph")?, Value::Array(nodes));
                map
            },
        };
        let empty = local.is_null() || local.as_object().is_some_and(Object::is_empty);
        if !empty {
            document.insert("@context".to_owned(), local.clone());
        }
        Ok(Value::Object(document))
    }

    fn compact_element(
        &mut self,
        active: &Arc<Context>,
        property: Option<&str>,
        element: &Value,
    ) -> Result<Value, Error> {
        match element {
            Value::Array(items) => self.compact_items(active, property, items),
            Value::Object(map) => {
                self.nested(|processor| processor.compact_map(active, property, element, map))
            },
            scalar => Ok(scalar.clone()),
        }
    }

    fn compact_items(
        &mut self,
        active: &Arc<Context>,
        property: Option<&str>,
        items: &[Value],
    ) -> Result<Value, Error> {
        let mut result = Vec::with_capacity(items.len());
        for item in items {
            let compacted = self.compact_element(active, property, item)?;
            if !compacted.is_null() {
                result.push(compacted);
            }
        }
        let grouped = matches!(property, Some("@graph" | "@set"))
            || active
                .container(property)
                .has_any(Container::LIST.with(Container::SET));
        if self.options.compact_arrays && !grouped && result.len() == 1 {
            return Ok(result.remove(0));
        }
        Ok(Value::Array(result))
    }

    fn compact_map(
        &mut self,
        input: &Arc<Context>,
        property: Option<&str>,
        element: &Value,
        map: &Object,
    ) -> Result<Value, Error> {
        let mut active = match &input.previous {
            Some(previous) if !map.contains_key("@value") && !is_only(map, "@id") => {
                Arc::clone(previous)
            },
            _ => Arc::clone(input),
        };
        let scope = property
            .and_then(|property| input.term(property))
            .and_then(|definition| definition.scope.as_ref());
        if let Some(scope) = scope {
            active = self.enter_scope(&active, scope, Step::PROPERTY)?;
        }
        if let Some(compacted) = self.compact_value(&active, property, map)? {
            return Ok(compacted);
        }
        if is_list_object(element) && active.container(property).has(Container::LIST) {
            return self.compact_element(&active, property, &map["@list"]);
        }
        if let Some(types) = map.get("@type") {
            let mut names = Vec::new();
            for name in as_slice(types).iter().filter_map(Value::as_str) {
                names.push(
                    self.compact_iri(&active, name, None, true, false)?
                        .into_owned(),
                );
            }
            names.sort_unstable();
            for name in names {
                if let Some(scope) = input.term(&name).and_then(|term| term.scope.as_ref()) {
                    active = self.enter_scope(&active, scope, Step::TYPE)?;
                }
            }
        }
        self.compact_entries(input, &active, property, map)
    }

    fn compact_entries(
        &mut self,
        type_scoped: &Arc<Context>,
        active: &Arc<Context>,
        property: Option<&str>,
        map: &Object,
    ) -> Result<Value, Error> {
        let mut result = Object::new();
        for (key, value) in sorted(map) {
            match key.as_str() {
                "@id" => {
                    let id = match value {
                        Value::String(id) => {
                            Value::from(self.compact_iri(active, id, None, false, false)?)
                        },
                        other => other.clone(),
                    };
                    result.insert(self.alias(active, "@id")?, id);
                },
                "@type" => {
                    let alias = self.alias(active, "@type")?;
                    let mut names = Vec::new();
                    for name in as_slice(value) {
                        names.push(match name {
                            Value::String(name) => Value::from(self.compact_iri(
                                type_scoped,
                                name,
                                None,
                                true,
                                false,
                            )?),
                            other => other.clone(),
                        });
                    }
                    let grouped = !map.contains_key("@value")
                        && (!self.options.compact_arrays
                            || !self.is_1_0()
                                && active.container(Some(&alias)).has(Container::SET));
                    add_value(&mut result, &alias, Value::Array(names), grouped);
                },
                "@reverse" => self.compact_reverse(active, &mut result, value)?,
                "@preserve" => {
                    let compacted = self.compact_element(active, property, value)?;
                    if !value.as_array().is_some_and(Vec::is_empty) {
                        result.insert("@preserve".to_owned(), compacted);
                    }
                },
                "@index" if active.container(property).has(Container::INDEX) => {},
                "@direction" | "@index" | "@language" | "@value" => {
                    result.insert(self.alias(active, key)?, value.clone());
                },
                _ => self.compact_property(active, property, &mut result, key, value)?,
            }
        }
        Ok(Value::Object(result))
    }

    fn compact_reverse(
        &mut self,
        active: &Arc<Context>,
        result: &mut Object,
        value: &Value,
    ) -> Result<(), Error> {
        let compacted = self.compact_element(active, Some("@reverse"), value)?;
        let Value::Object(compacted) = compacted else {
            return Ok(());
        };
        let mut rest = Object::new();
        for (property, value) in compacted {
            match active.term(&property) {
                Some(definition) if definition.reverse => {
                    let grouped =
                        definition.container.has(Container::SET) || !self.options.compact_arrays;
                    add_value(result, &property, value, grouped);
                },
                _ => {
                    rest.insert(property, value);
                },
            }
        }
        if !rest.is_empty() {
            result.insert(self.alias(active, "@reverse")?, Value::Object(rest));
        }
        Ok(())
    }

    fn compact_value(
        &self,
        active: &Context,
        property: Option<&str>,
        map: &Object,
    ) -> Result<Option<Value>, Error> {
        if map.contains_key("@index") && !active.container(property).has(Container::INDEX) {
            return Ok(None);
        }
        let coercion = active.coercion(property);
        if let Some(Value::String(id)) = map.get("@id") {
            let alone = map.keys().all(|key| key == "@id" || key == "@index");
            let vocab = coercion == Some("@vocab");
            if !alone || !(vocab || coercion == Some("@id")) {
                return Ok(None);
            }
            let iri = self.compact_iri(active, id, None, vocab, false)?;
            return Ok(Some(Value::from(iri)));
        }
        let Some(held) = map.get("@value") else {
            return Ok(None);
        };
        let text = |key| map.get(key).and_then(Value::as_str);
        let fits = match (map.get("@type"), coercion) {
            (Some(datatype), Some(coercion)) => datatype == coercion,
            (Some(_), None) | (None, Some(_)) => false,
            (None, None) if !held.is_string() => true,
            (None, None) => {
                let language = active.language_for(property);
                let tagged = match (language, text("@language")) {
                    (Some(left), Some(right)) => left.eq_ignore_ascii_case(right),
                    (left, right) => left == right,
                };
                let direction = active.direction_for(property);
                tagged && direction.map(Direction::as_str) == text("@direction")
            },
        };
        let whole = is_scalar(held) || coercion == Some("@json");
        Ok((fits && whole).then(|| held.clone()))
    }
}
