use std::hash::{DefaultHasher, Hash, Hasher};

use serde_json::{Map, Value};

pub(crate) type Object = Map<String, Value>;

pub(crate) fn add_value(object: &mut Object, key: &str, value: Value, as_array: bool) {
    let mut values = Vec::new();
    flatten_into(value, &mut values);
    match object.get_mut(key) {
        Some(Value::Array(existing)) => existing.append(&mut values),
        Some(existing) => {
            if as_array || !values.is_empty() {
                values.insert(0, existing.take());
                *existing = Value::Array(values);
            }
        },
        None if as_array || values.len() > 1 => {
            object.insert(key.to_owned(), Value::Array(values));
        },
        None => {
            if let Some(value) = values.pop() {
                object.insert(key.to_owned(), value);
            }
        },
    }
}

fn flatten_into(value: Value, into: &mut Vec<Value>) {
    match value {
        Value::Array(values) => {
            for value in values {
                flatten_into(value, into);
            }
        },
        value => into.push(value),
    }
}

pub(crate) fn into_array(value: Value) -> Vec<Value> {
    match value {
        Value::Array(values) => values,
        value => vec![value],
    }
}

pub(crate) fn as_slice(value: &Value) -> &[Value] {
    match value {
        Value::Array(values) => values,
        value => std::slice::from_ref(value),
    }
}

pub(crate) fn single(key: &str, value: Value) -> Value {
    let mut object = Object::new();
    object.insert(key.to_owned(), value);
    Value::Object(object)
}

pub(crate) fn is_scalar(value: &Value) -> bool {
    matches!(value, Value::Bool(_) | Value::Number(_) | Value::String(_))
}

fn has(value: &Value, key: &str) -> bool {
    value
        .as_object()
        .is_some_and(|object| object.contains_key(key))
}

pub(crate) fn is_value_object(value: &Value) -> bool {
    has(value, "@value")
}

pub(crate) fn is_list_object(value: &Value) -> bool {
    has(value, "@list")
}

pub(crate) fn is_node_object(value: &Value) -> bool {
    value.as_object().is_some_and(|object| {
        !["@value", "@list", "@set"]
            .iter()
            .any(|key| object.contains_key(*key))
    })
}

pub(crate) fn is_graph_object(value: &Value) -> bool {
    value.as_object().is_some_and(|object| {
        object.contains_key("@graph")
            && object
                .keys()
                .all(|key| matches!(key.as_str(), "@graph" | "@id" | "@index" | "@context"))
    })
}

pub(crate) fn is_only(object: &Object, key: &str) -> bool {
    object.len() == 1 && object.contains_key(key)
}

pub(crate) fn sorted(object: &Object) -> Vec<(&String, &Value)> {
    let mut entries: Vec<_> = object.iter().collect();
    if !entries.is_sorted_by_key(|(key, _)| *key) {
        entries.sort_by_key(|(key, _)| *key);
    }
    entries
}

pub(crate) fn fits(value: &Value, levels: usize) -> bool {
    match value {
        Value::Array(items) => levels > 0 && items.iter().all(|item| fits(item, levels - 1)),
        Value::Object(map) => levels > 0 && map.values().all(|item| fits(item, levels - 1)),
        _ => true,
    }
}

pub(crate) fn weight(value: &Value) -> usize {
    match value {
        Value::Null | Value::Bool(_) | Value::Number(_) => 1,
        Value::String(text) => 1 + text.len() / 64,
        Value::Array(items) => 1 + items.iter().map(weight).sum::<usize>(),
        Value::Object(map) => 1 + map.values().map(weight).sum::<usize>(),
    }
}

pub(crate) fn digest(value: &Value) -> u64 {
    let mut hasher = DefaultHasher::new();
    match value {
        Value::Null => 0_u8.hash(&mut hasher),
        Value::Bool(flag) => (1_u8, flag).hash(&mut hasher),
        Value::Number(number) => (2_u8, number).hash(&mut hasher),
        Value::String(text) => (3_u8, text).hash(&mut hasher),
        Value::Array(values) => {
            (4_u8, values.len()).hash(&mut hasher);
            for value in values {
                digest(value).hash(&mut hasher);
            }
        },
        Value::Object(object) => {
            let mixed = object.iter().fold(0_u64, |mixed, (key, value)| {
                let mut entry = DefaultHasher::new();
                (key, digest(value)).hash(&mut entry);
                mixed.wrapping_add(entry.finish())
            });
            (5_u8, object.len(), mixed).hash(&mut hasher);
        },
    }
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn object(value: Value) -> Object {
        match value {
            Value::Object(object) => object,
            _ => panic!("an object was expected"),
        }
    }

    #[test]
    fn values_are_added_one_at_a_time() {
        let mut target = object(json!({}));
        add_value(&mut target, "a", json!([]), false);
        assert_eq!(target, object(json!({})));
        add_value(&mut target, "a", json!([]), true);
        assert_eq!(target, object(json!({ "a": [] })));
        add_value(&mut target, "a", json!([1, [2, 3]]), false);
        assert_eq!(target, object(json!({ "a": [1, 2, 3] })));
        add_value(&mut target, "b", json!(1), false);
        add_value(&mut target, "b", json!(2), false);
        add_value(&mut target, "c", json!(1), true);
        assert_eq!(target["b"], json!([1, 2]));
        assert_eq!(target["c"], json!([1]));
    }

    #[test]
    fn a_digest_ignores_the_order_of_entries() {
        let left: Value = serde_json::from_str(r#"{"a":1,"b":[true,null]}"#).unwrap();
        let right: Value = serde_json::from_str(r#"{"b":[true,null],"a":1}"#).unwrap();
        assert_eq!(digest(&left), digest(&right));
        assert_ne!(digest(&left), digest(&json!({ "a": 1, "b": [null, true] })));
    }
}
