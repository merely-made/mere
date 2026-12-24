use std::collections::{HashMap, HashSet};

use serde_json::Value;

use crate::iri;
use crate::value::as_slice;

/// Takes away the labels of blank nodes that are named only once: nothing refers to them.
pub(super) fn drop_lone_labels(results: &mut [Value]) {
    let mut uses = HashMap::new();
    for result in &*results {
        count(result, &mut uses);
    }
    let lone: HashSet<String> = uses
        .into_iter()
        .filter(|(_, count)| *count == 1)
        .map(|(label, _)| label.to_owned())
        .collect();
    for result in results {
        strip(result, &lone);
    }
}

fn count<'v>(value: &'v Value, uses: &mut HashMap<&'v str, usize>) {
    match value {
        Value::Array(items) => items.iter().for_each(|item| count(item, uses)),
        Value::Object(map) if !map.contains_key("@value") => {
            for (key, value) in map {
                let named = match key.as_str() {
                    "@id" | "@type" => as_slice(value),
                    _ => &[],
                };
                let names = named.iter().filter_map(Value::as_str).chain([key.as_str()]);
                for label in names.filter(|name| iri::is_blank(name)) {
                    *uses.entry(label).or_default() += 1;
                }
                count(value, uses);
            }
        },
        _ => {},
    }
}

fn strip(value: &mut Value, lone: &HashSet<String>) {
    match value {
        Value::Array(items) => items.iter_mut().for_each(|item| strip(item, lone)),
        Value::Object(map) if !map.contains_key("@value") => {
            let label = map.get("@id").and_then(Value::as_str);
            if label.is_some_and(|label| lone.contains(label)) {
                map.remove("@id");
            }
            map.values_mut().for_each(|value| strip(value, lone));
        },
        _ => {},
    }
}
