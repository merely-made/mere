use serde_json::Value;

use super::{Node, Place, check_reversed, reverse_map};
use crate::context::{Context, Direction};
use crate::error::{Error, ErrorCode, invalid};
use crate::keyword::is_framing;
use crate::processor::Processor;
use crate::value::{add_value, into_array, is_node_object, is_only, is_scalar, single};

impl Processor<'_> {
    pub(super) fn expand_keyword(
        &mut self,
        place: Place<'_>,
        node: &mut Node,
        keyword: &str,
        value: &Value,
    ) -> Result<(), Error> {
        let within = |property| Place {
            property,
            from_map: false,
            ..place
        };
        let refused = |code| invalid(code, value.to_string());
        let expanded = match keyword {
            "@id" => accept(place, value, Value::is_string)
                .map(|id| expand_ids(place.active, id))
                .ok_or_else(|| refused(ErrorCode::InvalidIdValue))?,
            "@type" => {
                let types = expand_types(place, &node.type_scoped, value)?;
                match node.result.remove("@type") {
                    Some(existing) => joined(existing, types),
                    None => types,
                }
            },
            "@graph" => Value::Array(self.expand_array(within(Some("@graph")), value)?),
            "@included" if self.is_1_0() => return Ok(()),
            "@included" => {
                let included = self
                    .expand_element(within(None), value)?
                    .filter(|included| match included {
                        Value::Array(nodes) => nodes.iter().all(is_node_object),
                        node => is_node_object(node),
                    })
                    .ok_or_else(|| refused(ErrorCode::InvalidIncludedValue))?;
                let existing = node.result.remove("@included");
                joined(
                    existing.unwrap_or_else(|| Value::Array(Vec::new())),
                    included,
                )
            },
            "@value" if node.json => {
                if self.is_1_0() {
                    return Err(refused(ErrorCode::InvalidValueObjectValue));
                }
                value.clone()
            },
            "@value" if value.is_null() => Value::Null,
            "@value" => accept(place, value, is_scalar)
                .ok_or_else(|| refused(ErrorCode::InvalidValueObjectValue))?,
            "@language" => accept(place, value, Value::is_string)
                .ok_or_else(|| refused(ErrorCode::InvalidLanguageTaggedString))?,
            "@direction" if self.is_1_0() => return Ok(()),
            "@direction" => accept(place, value, |direction| {
                direction.as_str().and_then(Direction::parse).is_some()
            })
            .ok_or_else(|| refused(ErrorCode::InvalidBaseDirection))?,
            "@index" if value.is_string() => value.clone(),
            "@index" => return Err(refused(ErrorCode::InvalidIndexValue)),
            "@list" if place.is_free_floating() => return Ok(()),
            "@list" => Value::Array(self.expand_array(within(place.property), value)?),
            "@set" => self
                .expand_element(within(place.property), value)?
                .unwrap_or(Value::Null),
            "@reverse" => return self.expand_reverse(within(Some("@reverse")), node, value),
            framing if place.frame && is_framing(framing) => {
                Value::Array(self.expand_array(within(Some(framing)), value)?)
            },
            _ => return Ok(()),
        };
        node.result.insert(keyword.to_owned(), expanded);
        Ok(())
    }

    fn expand_reverse(
        &mut self,
        place: Place<'_>,
        node: &mut Node,
        value: &Value,
    ) -> Result<(), Error> {
        if !value.is_object() {
            return Err(invalid(ErrorCode::InvalidReverseValue, value.to_string()));
        }
        let Some(Value::Object(mut expanded)) = self.expand_element(place, value)? else {
            return Ok(());
        };
        if let Some(Value::Object(restored)) = expanded.remove("@reverse") {
            for (property, items) in restored {
                add_value(&mut node.result, &property, items, true);
            }
        }
        if expanded.is_empty() {
            return Ok(());
        }
        let reversed = reverse_map(&mut node.result);
        for (property, items) in expanded {
            for item in into_array(items) {
                check_reversed(&item)?;
                add_value(reversed, &property, item, true);
            }
        }
        Ok(())
    }
}

fn accept(place: Place<'_>, value: &Value, fits: impl Fn(&Value) -> bool) -> Option<Value> {
    if !place.frame {
        return fits(value).then(|| value.clone());
    }
    let accepted = match value {
        Value::Array(items) => items.iter().all(fits),
        Value::Object(wildcard) => wildcard.is_empty(),
        value => fits(value),
    };
    accepted.then(|| Value::Array(into_array(value.clone())))
}

fn expand_ids(active: &Context, value: Value) -> Value {
    match value {
        Value::String(text) => active
            .expand_iri(&text, true, false)
            .map_or(Value::Null, Value::from),
        Value::Array(items) => items
            .into_iter()
            .map(|item| expand_ids(active, item))
            .collect(),
        other => other,
    }
}

fn expand_types(place: Place<'_>, type_scoped: &Context, value: &Value) -> Result<Value, Error> {
    let named = |value: &Value| match value {
        Value::Array(items) => items.iter().all(Value::is_string),
        value => value.is_string(),
    };
    let expand = |value: &Value| match value {
        Value::Array(items) => items
            .iter()
            .filter_map(Value::as_str)
            .map(|name| expand_type(type_scoped, name))
            .collect(),
        value => value
            .as_str()
            .map_or(Value::Null, |name| expand_type(type_scoped, name)),
    };
    match value {
        value if named(value) => Ok(expand(value)),
        Value::Object(map) if place.frame && map.is_empty() => Ok(value.clone()),
        Value::Object(map)
            if place.frame && is_only(map, "@default") && named(&map["@default"]) =>
        {
            Ok(single("@default", expand(&map["@default"])))
        },
        _ => Err(invalid(ErrorCode::InvalidTypeValue, value.to_string())),
    }
}

fn expand_type(type_scoped: &Context, name: &str) -> Value {
    type_scoped
        .expand_iri(name, true, true)
        .map_or(Value::Null, Value::from)
}

fn joined(existing: Value, more: Value) -> Value {
    let mut values = into_array(existing);
    values.append(&mut into_array(more));
    Value::Array(values)
}
