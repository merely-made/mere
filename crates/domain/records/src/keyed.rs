use crate::changes::ByRecord;
use crate::{Held, HeldResource, class_variant, put_record, record_of};
use mere::model::{Author, GraphScope, NodeProperty, ResourceNode};
use mere::session::SessionGraph;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_RECORD_BYTES: usize = 4 * 1024 * 1024;

const RDF_JSON: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#JSON";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Records(pub BTreeMap<String, Value>);

impl Records {
    pub fn put(&mut self, key: String, body: Value) -> Result<(), String> {
        if self.0.contains_key(&key) {
            return Err(format!("two records are called {key}"));
        }
        self.0.insert(key, body);
        Ok(())
    }

    pub fn get<T: DeserializeOwned>(&self, key: &str) -> Result<T, String> {
        let body = self.0.get(key).ok_or_else(|| format!("{key} is absent"))?;
        serde_json::from_value(body.clone()).map_err(|e| format!("{key}: {e}"))
    }

    pub fn of<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = (&'a str, &'a Value)> + 'a {
        self.0.iter().filter_map(move |(key, body)| {
            let id = key.strip_prefix(kind)?.strip_prefix('/')?;
            Some((id, body))
        })
    }

    pub fn canonical(&self) -> String {
        canonical(&self.0.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Vocabulary {
    pub prefix: &'static str,
    pub class: &'static str,
    pub body: &'static str,
}

impl Vocabulary {
    pub fn read<G: SessionGraph>(&self, graph: &G) -> Result<Records, String> {
        self.read_held(&Held::of(graph))
    }

    pub(crate) fn read_held(&self, held: &Held) -> Result<Records, String> {
        let mut records = Records::default();
        for resource in &held.resources {
            match resource.iri.strip_prefix(self.prefix) {
                Some(key) => records.put(key.into(), self.body_of(key, resource)?)?,
                None if self.speaks_of(resource) => {
                    return Err(format!("{} is not one of these records", resource.iri));
                },
                None => {},
            }
        }
        let mut statements = held.statements.iter();
        if statements.any(|s| s.from.starts_with(self.prefix)) {
            return Err("a record holds an unknown link".into());
        }
        Ok(records)
    }

    pub fn write<G: SessionGraph>(&self, graph: &mut G, wanted: &Records) -> Result<(), String> {
        let held = self.read(graph)?;
        self.write_over(graph, &held, wanted)
    }

    /// Writes where `held` is what the graph already holds.
    pub fn write_over<G: SessionGraph>(
        &self,
        graph: &mut G,
        held: &Records,
        wanted: &Records,
    ) -> Result<(), String> {
        for (key, body) in &held.0 {
            if wanted.0.get(key) != Some(body) {
                let id = ResourceNode::for_term(&self.iri(key)).id();
                SessionGraph::write_resource_record(graph, &Author::user(), id, None)?;
                if graph.resources().resource_record(id).is_some() {
                    return Err(format!("{key} could not be removed"));
                }
            }
        }
        for (key, body) in &wanted.0 {
            if held.0.get(key) != Some(body) {
                let text = canonical(body);
                if text.len() > MAX_RECORD_BYTES {
                    return Err(format!("{key} is too large to keep"));
                }
                let iri = self.iri(key);
                let property = self.property(&iri, text);
                put_record(graph, record_of(&iri, self.class, &[property])?)?;
            }
        }
        Ok(())
    }

    pub(crate) fn iri(&self, key: &str) -> String {
        format!("{}{key}", self.prefix)
    }

    fn speaks_of(&self, resource: &HeldResource) -> bool {
        let mut properties = resource.properties.iter();
        properties.any(|property| property.predicate == self.body)
            && resource.classes == [class_variant(&resource.iri, self.class)]
    }

    fn body_of(&self, key: &str, resource: &HeldResource) -> Result<Value, String> {
        let [held] = resource.properties.as_slice() else {
            return Err(format!("{key} holds more or less than one body"));
        };
        let class = class_variant(&resource.iri, self.class);
        if resource.classes != [class] || resource.facets.len() != 2 {
            return Err(format!("{key} holds other facts"));
        }
        if held.value.len() > MAX_RECORD_BYTES {
            return Err(format!("{key} is too large"));
        }
        let body: Value = serde_json::from_str(&held.value).map_err(|e| format!("{key}: {e}"))?;
        if *held != self.property(&resource.iri, canonical(&body)) {
            return Err(format!("{key} is not in its canonical form"));
        }
        Ok(body)
    }

    pub(crate) fn property(&self, iri: &str, value: String) -> NodeProperty {
        NodeProperty {
            statement_id: format!("{iri}#record"),
            predicate: self.body.into(),
            value,
            datatype: Some(RDF_JSON.into()),
            lang: None,
            graph_scope: GraphScope::Default,
            provenance_iri: None,
            asserted_at_ms: None,
        }
    }
}

pub fn canonical(value: &Value) -> String {
    match value {
        Value::Object(map) => {
            let sorted: BTreeMap<_, _> = map.iter().collect();
            let fields = sorted.into_iter();
            let fields: Vec<String> = fields
                .map(|(name, value)| format!("{}:{}", Value::from(name.as_str()), canonical(value)))
                .collect();
            format!("{{{}}}", fields.join(","))
        },
        Value::Array(items) => {
            let items: Vec<String> = items.iter().map(canonical).collect();
            format!("[{}]", items.join(","))
        },
        other => other.to_string(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Conflict {
    Records(BTreeSet<String>),
    Together(String),
}

#[derive(Clone, Debug)]
pub struct Sides<'a> {
    pub shared: Vec<Option<&'a Value>>,
    pub ours: Option<&'a Value>,
    pub theirs: Option<&'a Value>,
}

impl Sides<'_> {
    pub fn latest(&self, rank: impl Fn(&Value) -> Option<u64>) -> Option<Value> {
        let mut sides: Vec<_> = [self.ours, self.theirs].into_iter().flatten().collect();
        sides.sort_by_cached_key(|side| (rank(side), canonical(side)));
        sides.pop().cloned()
    }

    pub fn list(&self) -> Vec<Value> {
        let items = |side: Option<&Value>| -> Vec<Value> {
            side.and_then(Value::as_array).cloned().unwrap_or_default()
        };
        let mut sides = [items(self.ours), items(self.theirs)];
        sides.sort_by_cached_key(|side| canonical(&Value::Array(side.clone())));
        let [first, second] = sides;
        let known: Vec<_> = self.shared.iter().map(|side| items(*side)).collect();
        let known = |item: &Value| known.iter().any(|side| side.contains(item));
        let mut joined: Vec<Value> = Vec::new();
        let kept = first
            .iter()
            .filter(|item| second.contains(item) || !known(item));
        let added = second
            .iter()
            .filter(|item| !first.contains(item) && !known(item));
        for item in kept.chain(added) {
            if !joined.contains(item) {
                joined.push(item.clone());
            }
        }
        joined
    }
}

pub trait Merging {
    fn validate(&self, records: &Records) -> Result<(), String>;

    /// The same rules, going by record, for a check that sees only what a save
    /// changes. Without them the whole domain is read for each save.
    fn by_record(&self) -> Option<&dyn ByRecord> {
        None
    }

    fn both_changed(&self, _key: &str, _sides: Sides<'_>) -> Option<Option<Value>> {
        None
    }

    fn is_grouped(&self, _key: &str) -> bool {
        false
    }

    fn merge_group(
        &self,
        _shared: &[Records],
        _ours: &Records,
        _theirs: &Records,
    ) -> Result<Records, String> {
        Ok(Records::default())
    }

    fn complete(&self, _merged: &mut Records) {}

    fn merge(
        &self,
        shared: &[Records],
        ours: &Records,
        theirs: &Records,
    ) -> Result<Records, Conflict> {
        let keys = ours.0.keys().chain(theirs.0.keys());
        let keys: BTreeSet<&String> = keys.collect();
        let (grouped, single): (Vec<_>, Vec<_>) =
            keys.into_iter().partition(|key| self.is_grouped(key));
        let mut merged = Records::default();
        let mut both = BTreeSet::new();
        for key in single {
            let (here, there) = (ours.0.get(key), theirs.0.get(key));
            let was = |side| match shared {
                [] => side == None,
                _ => shared.iter().all(|records| records.0.get(key) == side),
            };
            let kept = if here == there || was(there) {
                here.cloned()
            } else if was(here) {
                there.cloned()
            } else {
                let shared = shared.iter().map(|records| records.0.get(key)).collect();
                let sides = Sides {
                    shared,
                    ours: here,
                    theirs: there,
                };
                self.both_changed(key, sides).unwrap_or_else(|| {
                    both.insert(key.clone());
                    None
                })
            };
            if let Some(body) = kept {
                merged.0.insert(key.clone(), body);
            }
        }
        match self.merge_group(shared, ours, theirs) {
            Ok(group) => merged.0.extend(group.0),
            Err(_) => {
                let differ = |key: &&String| ours.0.get(*key) != theirs.0.get(*key);
                both.extend(grouped.into_iter().filter(differ).cloned());
            },
        }
        if !both.is_empty() {
            return Err(Conflict::Records(both));
        }
        self.complete(&mut merged);
        self.validate(&merged).map_err(Conflict::Together)?;
        Ok(merged)
    }

    fn prefer(&self, shared: &[Records], chosen: &Records, other: &Records) -> Records {
        let mut other = other.clone();
        if let Err(Conflict::Records(keys)) = self.merge(shared, chosen, &other) {
            for key in keys {
                match chosen.0.get(&key) {
                    Some(body) => other.0.insert(key, body.clone()),
                    None => other.0.remove(&key),
                };
            }
        }
        let merged = self.merge(shared, chosen, &other);
        merged.unwrap_or_else(|_| chosen.clone())
    }
}

#[cfg(test)]
mod tests;
