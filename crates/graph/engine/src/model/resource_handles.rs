use std::sync::{Arc, OnceLock};

use petgraph::graph::EdgeIndex;
use petgraph::visit::{EdgeRef, IntoEdgeReferences};
use uuid::Uuid;

use super::resource_graph::properties_in;
use super::{NodeProperty, ResourceStore, SemanticStatement, Shared};

type Holding<T> = rpds::HashTrieMapSync<Arc<str>, Shared<Vec<T>>>;

#[derive(Clone, Debug, Default)]
pub(super) struct ResourceHandles {
    built: OnceLock<Held>,
    dirty: Vec<EdgeIndex>,
}

#[derive(Clone, Debug, Default)]
struct Held {
    relations: Holding<EdgeIndex>,
    literals: Holding<Uuid>,
}

fn add<T: PartialEq + Clone>(map: &mut Holding<T>, id: &str, holder: T) {
    match map.get(id) {
        Some(holders) if holders.contains(&holder) => {},
        Some(_) => {
            if let Some(holders) = map.get_mut(id) {
                holders.push(holder);
            }
        },
        None => map.insert_mut(Arc::from(id), Shared::new(vec![holder])),
    }
}

impl ResourceStore {
    fn held(&self) -> &Held {
        self.handles.built.get_or_init(|| {
            let mut held = Held::default();
            for edge in self.inner().edge_references() {
                for statement in edge.weight().assertions() {
                    add(&mut held.relations, &statement.statement_id, edge.id());
                }
            }
            for (resource, facets) in self.resources_with_facets() {
                for property in properties_in(facets) {
                    add(&mut held.literals, &property.statement_id, resource.id());
                }
            }
            held
        })
    }

    pub fn handle_index_built(&self) -> bool {
        self.handles.built.get().is_some()
    }

    pub fn clear_handle_index(&mut self) {
        self.handles = ResourceHandles::default();
    }

    pub fn note_edge(&mut self, key: EdgeIndex) {
        let mut handles = std::mem::take(&mut self.handles);
        if let Some(held) = handles.built.get_mut() {
            for dirty in handles.dirty.drain(..) {
                if let Some(payload) = self.inner().edge_weight(dirty) {
                    for statement in payload.assertions() {
                        add(&mut held.relations, &statement.statement_id, dirty);
                    }
                }
            }
            handles.dirty.push(key);
        }
        self.handles = handles;
    }

    pub(super) fn note_literals(&mut self, id: Uuid) {
        if self.handles.built.get().is_none() {
            return;
        }
        let held = self.resource_properties(id);
        if let Some(index) = self.handles.built.get_mut() {
            for property in held {
                add(&mut index.literals, &property.statement_id, id);
            }
        }
    }

    fn holds(&self, key: EdgeIndex, statement_id: &str) -> Option<&SemanticStatement> {
        self.inner()
            .edge_weight(key)?
            .assertions()
            .iter()
            .find(|statement| statement.statement_id == statement_id)
    }

    fn candidates(&self, statement_id: &str) -> impl Iterator<Item = EdgeIndex> + '_ {
        self.held()
            .relations
            .get(statement_id)
            .into_iter()
            .flatten()
            .chain(&self.handles.dirty)
            .copied()
    }

    pub fn statement_owner_edges(&self, statement_id: &str) -> Vec<EdgeIndex> {
        let mut keys: Vec<_> = self
            .candidates(statement_id)
            .filter(|key| self.holds(*key, statement_id).is_some())
            .collect();
        keys.sort_by_key(|key| key.index());
        keys.dedup();
        keys
    }

    pub fn find_statement(&self, statement_id: &str) -> Option<(EdgeIndex, &SemanticStatement)> {
        self.candidates(statement_id)
            .filter_map(|key| Some((key, self.holds(key, statement_id)?)))
            .min_by_key(|(key, _)| key.index())
    }

    pub fn edge_holds(&self, statement_id: &str, keep: impl Fn(EdgeIndex) -> bool) -> bool {
        self.candidates(statement_id)
            .any(|key| keep(key) && self.holds(key, statement_id).is_some())
    }

    pub fn literal_holds(&self, statement_id: &str, except: Option<Uuid>) -> bool {
        self.held()
            .literals
            .get(statement_id)
            .into_iter()
            .flatten()
            .filter(|holder| Some(**holder) != except && self.resource(**holder).is_some())
            .any(|holder| {
                self.resource_properties(*holder)
                    .iter()
                    .any(|held| held.statement_id == statement_id)
            })
    }

    pub fn literal_taken(&self, resource: Uuid, property: &NodeProperty) -> bool {
        let id = property.statement_id.as_str();
        self.held()
            .literals
            .get(id)
            .into_iter()
            .flatten()
            .filter(|holder| self.resource(**holder).is_some())
            .any(|holder| {
                self.resource_properties(*holder).iter().any(|held| {
                    held.statement_id == id && (*holder != resource || !held.content_eq(property))
                })
            })
    }
}
