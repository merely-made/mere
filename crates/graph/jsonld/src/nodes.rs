use std::collections::HashMap;

use serde_json::Value;

use crate::error::Error;
use crate::processor::Processor;
use crate::value::{Object, as_slice, digest, is_only};

const SCANNED: usize = 16;

#[derive(Default)]
pub(crate) struct Node {
    pub(crate) entries: Object,
    seen: HashMap<String, HashMap<u64, Vec<usize>>>,
}

impl Node {
    fn new(id: &str) -> Self {
        let mut entries = Object::new();
        entries.insert("@id".to_owned(), Value::from(id));
        Self {
            entries,
            seen: HashMap::new(),
        }
    }

    pub(crate) fn id(&self) -> &str {
        self.entries
            .get("@id")
            .and_then(Value::as_str)
            .unwrap_or_default()
    }

    pub(crate) fn values(&mut self, property: &str) -> &mut Vec<Value> {
        if !self.entries.contains_key(property) {
            self.entries
                .insert(property.to_owned(), Value::Array(Vec::new()));
        }
        self.entries
            .get_mut(property)
            .and_then(Value::as_array_mut)
            .expect("a node keeps every property as an array")
    }

    pub(crate) fn include(&mut self, property: &str, value: Value) -> (usize, bool) {
        let values = self.values(property);
        let count = values.len();
        if count < SCANNED {
            if let Some(at) = values.iter().position(|held| *held == value) {
                return (at, false);
            }
            values.push(value);
            return (count, true);
        }
        let held = &self.entries[property];
        let positions = self.seen.entry(property.to_owned()).or_insert_with(|| {
            let mut positions: HashMap<u64, Vec<usize>> = HashMap::new();
            for at in 0..count {
                positions.entry(digest(&held[at])).or_default().push(at);
            }
            positions
        });
        let alike = positions.entry(digest(&value)).or_default();
        if let Some(at) = alike.iter().find(|at| held[**at] == value) {
            return (*at, false);
        }
        alike.push(count);
        self.values(property).push(value);
        (count, true)
    }
}

#[derive(Default)]
pub(crate) struct Graph {
    ids: HashMap<String, usize>,
    pub(crate) nodes: Vec<Node>,
}

impl Graph {
    pub(crate) fn node(&mut self, id: &str) -> usize {
        if let Some(at) = self.ids.get(id) {
            return *at;
        }
        self.ids.insert(id.to_owned(), self.nodes.len());
        self.nodes.push(Node::new(id));
        self.nodes.len() - 1
    }

    pub(crate) fn find(&self, id: &str) -> Option<usize> {
        self.ids.get(id).copied()
    }

    fn into_values(self) -> Vec<Value> {
        let mut nodes = self.nodes;
        nodes.retain(|node| !node.entries.is_empty() && !is_only(&node.entries, "@id"));
        nodes.sort_by(|left, right| left.id().cmp(right.id()));
        nodes
            .into_iter()
            .map(|node| Value::Object(node.entries))
            .collect()
    }
}

pub(crate) struct Graphs {
    pub(crate) names: HashMap<String, usize>,
    pub(crate) graphs: Vec<Graph>,
}

impl Graphs {
    pub(crate) const DEFAULT: usize = 0;

    pub(crate) fn new() -> Self {
        Self {
            names: HashMap::new(),
            graphs: vec![Graph::default()],
        }
    }

    pub(crate) fn named(&mut self, name: &str) -> usize {
        if let Some(at) = self.names.get(name) {
            return *at;
        }
        self.names.insert(name.to_owned(), self.graphs.len());
        self.graphs.push(Graph::default());
        self.graphs.len() - 1
    }

    pub(crate) fn find(&self, name: &str) -> Option<usize> {
        self.names.get(name).copied()
    }

    /// The default graph takes in what the named graphs say, which they keep for themselves too.
    pub(crate) fn merge_into_default(&mut self, processor: &Processor<'_>) -> Result<(), Error> {
        let mut names: Vec<_> = self.names.iter().collect();
        names.sort_unstable();
        let Some((default, named)) = self.graphs.split_first_mut() else {
            return Ok(());
        };
        for (_, at) in names {
            for node in &named[at - 1].nodes {
                processor.check_interrupted()?;
                let holder = default.node(node.id());
                let holder = &mut default.nodes[holder];
                for (property, values) in &node.entries {
                    match property.as_str() {
                        "@id" => {},
                        "@index" => {
                            holder.entries.insert(property.clone(), values.clone());
                        },
                        _ => {
                            for value in as_slice(values) {
                                holder.include(property, value.clone());
                            }
                        },
                    }
                }
            }
        }
        Ok(())
    }

    pub(crate) fn into_document(self) -> Value {
        let mut graphs = self.graphs;
        for (name, at) in self.names {
            let nodes = std::mem::take(&mut graphs[at]).into_values();
            let default = &mut graphs[Self::DEFAULT];
            let holder = default.node(&name);
            default.nodes[holder]
                .entries
                .insert("@graph".to_owned(), Value::Array(nodes));
        }
        Value::Array(std::mem::take(&mut graphs[Self::DEFAULT]).into_values())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_value_is_held_once_however_many_there_are() {
        let mut node = Node::new("_:b0");
        for round in 0..3 {
            for number in 0..100_usize {
                let value = json!({ "@value": number });
                assert_eq!(node.include("p", value), (number, round == 0));
            }
        }
        assert_eq!(node.values("p").len(), 100);
    }

    #[test]
    fn a_named_graph_hangs_from_its_node() {
        let mut graphs = Graphs::new();
        let named = graphs.named("http://a.example/g");
        let subject = graphs.graphs[named].node("http://a.example/s");
        graphs.graphs[named].nodes[subject].include("http://a.example/p", json!({ "@value": 1 }));
        graphs.graphs[named].node("http://a.example/unused");
        assert_eq!(
            graphs.into_document(),
            json!([{
                "@id": "http://a.example/g",
                "@graph": [{
                    "@id": "http://a.example/s",
                    "http://a.example/p": [{ "@value": 1 }]
                }]
            }])
        );
    }
}
