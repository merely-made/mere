use std::collections::HashMap;

use serde_json::Value;

use crate::error::{Error, ErrorCode, invalid};
use crate::iri;
use crate::nodes::Graphs;
use crate::processor::Processor;
use crate::value::{Object, into_array, single};

#[derive(Clone, Copy)]
enum Holder<'h> {
    Nothing,
    Property(usize, &'h str),
    Reversed(&'h str, &'h str),
}

struct Flattener<'f> {
    processor: &'f Processor<'f>,
    graphs: Graphs,
    labels: HashMap<String, String>,
    issued: usize,
}

impl Processor<'_> {
    pub(crate) fn flatten_expanded(&self, expanded: Value) -> Result<Value, Error> {
        Ok(self.node_map(expanded)?.into_document())
    }

    pub(crate) fn node_map(&self, expanded: Value) -> Result<Graphs, Error> {
        let mut flattener = Flattener {
            processor: self,
            graphs: Graphs::new(),
            labels: HashMap::new(),
            issued: 0,
        };
        flattener.collect(expanded, Graphs::DEFAULT, Holder::Nothing, &mut None)?;
        Ok(flattener.graphs)
    }
}

impl Flattener<'_> {
    fn issue(&mut self) -> String {
        self.issued += 1;
        format!("_:b{}", self.issued - 1)
    }

    fn relabel(&mut self, name: String) -> String {
        if !iri::is_blank(&name) {
            return name;
        }
        if let Some(label) = self.labels.get(&name) {
            return label.clone();
        }
        let label = self.issue();
        self.labels.insert(name, label.clone());
        label
    }

    fn relabel_type(&mut self, value: Value) -> Value {
        match value {
            Value::String(name) => Value::from(self.relabel(name)),
            other => other,
        }
    }

    fn collect(
        &mut self,
        element: Value,
        graph: usize,
        holder: Holder<'_>,
        list: &mut Option<Vec<Value>>,
    ) -> Result<(), Error> {
        match element {
            Value::Array(items) => {
                for item in items {
                    self.collect(item, graph, holder, list)?;
                }
                Ok(())
            },
            Value::Object(map) if map.contains_key("@value") => {
                self.hold(Value::Object(map), graph, holder, list);
                Ok(())
            },
            Value::Object(mut map) => match map.remove("@list") {
                Some(items) => self.collect_list(items, graph, holder, list),
                None => self.collect_node(map, graph, holder, list),
            },
            _ => Ok(()),
        }
    }

    fn hold(
        &mut self,
        value: Value,
        graph: usize,
        holder: Holder<'_>,
        list: &mut Option<Vec<Value>>,
    ) {
        if let Some(list) = list {
            list.push(value);
        } else if let Holder::Property(node, property) = holder {
            self.graphs.graphs[graph].nodes[node].include(property, value);
        }
    }

    fn collect_list(
        &mut self,
        items: Value,
        graph: usize,
        holder: Holder<'_>,
        list: &mut Option<Vec<Value>>,
    ) -> Result<(), Error> {
        let mut members = Some(Vec::new());
        self.collect(items, graph, holder, &mut members)?;
        let result = single("@list", Value::Array(members.unwrap_or_default()));
        if let Some(list) = list {
            list.push(result);
        } else if let Holder::Property(node, property) = holder {
            self.graphs.graphs[graph].nodes[node]
                .values(property)
                .push(result);
        }
        Ok(())
    }

    fn collect_node(
        &mut self,
        mut map: Object,
        graph: usize,
        holder: Holder<'_>,
        list: &mut Option<Vec<Value>>,
    ) -> Result<(), Error> {
        self.processor.check_interrupted()?;
        let types: Vec<Value> = map
            .remove("@type")
            .map_or_else(Vec::new, into_array)
            .into_iter()
            .map(|name| self.relabel_type(name))
            .collect();
        let id = match map.remove("@id") {
            Some(Value::String(id)) => self.relabel(id),
            _ => self.issue(),
        };
        let node = self.graphs.graphs[graph].node(&id);
        if let Holder::Reversed(subject, property) = holder {
            let reference = single("@id", Value::from(subject));
            self.graphs.graphs[graph].nodes[node].include(property, reference);
        } else {
            self.hold(single("@id", Value::from(id.as_str())), graph, holder, list);
        }
        let held = &mut self.graphs.graphs[graph].nodes[node];
        for name in types {
            held.include("@type", name);
        }
        if let Some(index) = map.remove("@index") {
            match held.entries.get("@index") {
                Some(existing) if *existing != index => {
                    return Err(invalid(
                        ErrorCode::ConflictingIndexes,
                        format!("{id} is indexed by {existing} and by {index}"),
                    ));
                },
                _ => {
                    held.entries.insert("@index".to_owned(), index);
                },
            }
        }
        if let Some(Value::Object(reversed)) = map.remove("@reverse") {
            for (property, values) in reversed {
                let property = self.relabel(property);
                let holder = Holder::Reversed(&id, &property);
                self.collect(values, graph, holder, &mut None)?;
            }
        }
        if let Some(content) = map.remove("@graph") {
            let named = self.graphs.named(&id);
            self.collect(content, named, Holder::Nothing, &mut None)?;
        }
        if let Some(included) = map.remove("@included") {
            self.collect(included, graph, Holder::Nothing, &mut None)?;
        }
        for (property, values) in map {
            let property = self.relabel(property);
            self.graphs.graphs[graph].nodes[node].values(&property);
            let holder = Holder::Property(node, &property);
            self.collect(values, graph, holder, &mut None)?;
        }
        Ok(())
    }
}
