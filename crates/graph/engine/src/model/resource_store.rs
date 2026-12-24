use std::collections::BTreeMap;
use std::ops::Deref;

use petgraph::graph::{EdgeIndex, NodeIndex};
use petgraph::visit::{EdgeRef, IntoEdgeReferences};
use uuid::Uuid;

use super::edge_encode::persisted_edge_for_ids;
use super::{
    EdgePayload, PersistedEdge, PersistedResourceRecord, ResourceDelta, ResourceGraph, ResourceNode,
};

#[derive(Clone, Debug, Default)]
pub struct ResourceStore {
    graph: ResourceGraph,
    pub(super) handles: super::resource_handles::ResourceHandles,
}

impl Deref for ResourceStore {
    type Target = ResourceGraph;

    fn deref(&self) -> &ResourceGraph {
        &self.graph
    }
}

impl ResourceStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn put_record(
        &mut self,
        id: Uuid,
        record: PersistedResourceRecord,
    ) -> Option<ResourceDelta> {
        let mut resource = ResourceNode::from_canonical_iri(&record.canonical_iri);
        let Ok(selection) = super::frozen_rules::selection_from_record(&record) else {
            return None;
        };
        let Ok(link) = super::frozen_rules::validate_frozen_link_record(&record) else {
            return None;
        };
        if let Some(existing) = self
            .graph
            .resource(id)
            .and_then(|resource| resource.nested_selection())
            && selection.as_ref() != Some(existing)
        {
            return None;
        }
        if self
            .graph
            .resource(id)
            .is_some_and(|resource| resource.nested_selection().is_some())
        {
            let stored = self
                .graph
                .facets()
                .get(&id, &periplus::FacetId::new(super::FROZEN_SELECTION));
            let incoming = record
                .facets
                .iter()
                .find(|facet| facet.facet == super::FROZEN_SELECTION)
                .and_then(|facet| {
                    serde_json::from_str::<serde_json::Value>(&facet.value_json).ok()
                });
            if stored != incoming.as_ref() {
                return None;
            }
        }
        if let Some(existing) = self
            .graph
            .resource(id)
            .and_then(|resource| resource.nested_link())
            && link.as_ref() != Some(existing)
        {
            return None;
        }
        if self
            .graph
            .resource(id)
            .is_some_and(|resource| resource.nested_link().is_some())
        {
            let stored = self
                .graph
                .facets()
                .get(&id, &periplus::FacetId::new(super::FROZEN_LINK));
            let incoming = record
                .facets
                .iter()
                .find(|facet| facet.facet == super::FROZEN_LINK)
                .and_then(|facet| {
                    serde_json::from_str::<serde_json::Value>(&facet.value_json).ok()
                });
            if stored != incoming.as_ref() {
                return None;
            }
        }
        resource = resource.with_frozen(selection, link);
        if resource.id() != id {
            return None;
        }
        if super::predicate_declarations::predicate_declarations_from_record(&record).is_err() {
            return None;
        }
        if super::resource_rules::validate_content_record(&record).is_err() {
            return None;
        }
        let mut facets = std::collections::BTreeMap::new();
        for facet in record.facets {
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&facet.value_json) else {
                return None;
            };
            if facets
                .insert(periplus::FacetId::new(facet.facet), value)
                .is_some()
            {
                return None;
            }
        }
        self.write(resource, facets)
    }

    fn write(
        &mut self,
        resource: ResourceNode,
        facets: BTreeMap<periplus::FacetId, serde_json::Value>,
    ) -> Option<ResourceDelta> {
        let id = resource.id();
        let held: BTreeMap<_, _> = self
            .graph
            .facets()
            .facets_of(&id)
            .into_iter()
            .flat_map(|values| values.iter())
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        if self.graph.resource(id) == Some(&resource) && held == facets {
            return None;
        }
        self.graph.changing([id]).insert(resource.into());
        self.write_facets(id, facets);
        self.note_literals(id);
        Some(self.record_delta(id))
    }

    pub fn remove_record(&mut self, id: Uuid) -> Option<ResourceDelta> {
        let key = self.graph.key_of(&id)?;
        if self
            .graph
            .inner()
            .edge_references()
            .any(|edge| edge.source() == key || edge.target() == key)
        {
            return None;
        }
        self.graph.changing([id]).remove(key);
        self.graph.changing_facets(id).remove_node(&id);
        Some(self.record_delta(id))
    }

    pub fn replace_edges(
        &mut self,
        from: Uuid,
        to: Uuid,
        payloads: Vec<EdgePayload>,
    ) -> Option<ResourceDelta> {
        let (source, target) = (self.graph.key_of(&from)?, self.graph.key_of(&to)?);
        let current: Vec<_> = self.pair_keys(source, target);
        if current.len() == payloads.len()
            && current.iter().zip(&payloads).all(|(key, new)| {
                self.graph
                    .inner()
                    .edge_weight(*key)
                    .is_some_and(|old| **old == *new)
            })
        {
            return None;
        }
        let graph = self.graph.changing([from, to]);
        for key in current {
            graph.disconnect(key);
        }
        let added = payloads.into_iter().rev();
        let added: Vec<_> = added
            .map(|payload| graph.connect(source, target, payload.into()))
            .collect();
        for key in added {
            self.note_edge(key);
        }
        Some(self.pair_delta(from, to))
    }

    pub fn connect(&mut self, from: NodeIndex, to: NodeIndex, payload: EdgePayload) -> EdgeIndex {
        let ends = [from, to].into_iter();
        let ends: Vec<_> = ends
            .filter_map(|key| Some(self.graph.node(key)?.id()))
            .collect();
        let key = self.graph.changing(ends).connect(from, to, payload.into());
        self.note_edge(key);
        key
    }

    pub fn edge_mut(&mut self, key: EdgeIndex) -> Option<&mut EdgePayload> {
        self.note_edge(key);
        let graph = self.graph.changing_edge(key);
        graph.edge_mut(key).map(|edge| &mut **edge)
    }

    pub fn disconnect(&mut self, key: EdgeIndex) {
        self.graph.changing_edge(key).disconnect(key);
    }

    pub fn record_delta(&self, id: Uuid) -> ResourceDelta {
        ResourceDelta::ReplaySetResourceRecordById {
            resource_id: id.to_string(),
            record: self.graph.resource_record(id),
        }
    }

    pub fn pair_delta(&self, from: Uuid, to: Uuid) -> ResourceDelta {
        ResourceDelta::ReplaySetResourceEdgesByIds {
            from_resource_id: from.to_string(),
            to_resource_id: to.to_string(),
            edges: self.persisted_edges_between(from, to),
        }
    }

    pub fn persisted_edges_between(&self, from: Uuid, to: Uuid) -> Vec<PersistedEdge> {
        let (Some(source), Some(target)) = (self.graph.key_of(&from), self.graph.key_of(&to))
        else {
            return Vec::new();
        };
        self.graph
            .inner()
            .edges_connecting(source, target)
            .map(|edge| persisted_edge_for_ids(from, to, edge.weight()))
            .collect()
    }

    fn pair_keys(&self, source: NodeIndex, target: NodeIndex) -> Vec<EdgeIndex> {
        self.graph
            .inner()
            .edges_connecting(source, target)
            .map(|edge| edge.id())
            .collect()
    }

    fn write_facets(&mut self, id: Uuid, facets: BTreeMap<periplus::FacetId, serde_json::Value>) {
        let dropped: Vec<periplus::FacetId> = self
            .graph
            .facets()
            .facets_of(&id)
            .into_iter()
            .flat_map(|held| held.iter().map(|(facet, _)| facet))
            .filter(|facet| !facets.contains_key(*facet))
            .cloned()
            .collect();
        let store = self.graph.changing_facets(id);
        if facets.is_empty() {
            store.remove_node(&id);
        }
        for facet in &dropped {
            store.remove(&id, facet);
        }
        for (facet, value) in facets {
            store
                .set(id, facet, value, &periplus::AcceptAll)
                .expect("permissive facet validator");
        }
    }
}

#[cfg(test)]
#[path = "resource_store_tests.rs"]
mod tests;
