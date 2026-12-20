use std::collections::HashSet;
use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicU64, Ordering};

use petgraph::visit::{EdgeRef, IntoEdgeReferences};
use serde::de::DeserializeOwned;
use uuid::Uuid;

use super::{
    ClassificationVariant, EdgePayload, NodeProperty, PersistedResourceFacet,
    PersistedResourceRecord, RESOURCE_CLASSIFICATIONS, RESOURCE_PROPERTIES, ResourceNode,
    TAG_CONCEPT, TAGGED_WITH_IRI, TagConcept,
};

fn fresh_version() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone)]
pub struct ResourceGraph {
    graph: periplus::Graph<super::Shared<ResourceNode>, super::Shared<EdgePayload>>,
    facets: periplus::FacetStore<Uuid>,
    version: u64,
}

impl std::fmt::Debug for ResourceGraph {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResourceGraph")
            .field("resources", &self.graph.node_count())
            .field("edges", &self.graph.edge_count())
            .field("version", &self.version)
            .finish()
    }
}

impl Default for ResourceGraph {
    fn default() -> Self {
        Self::new()
    }
}

impl Deref for ResourceGraph {
    type Target = periplus::Graph<super::Shared<ResourceNode>, super::Shared<EdgePayload>>;

    fn deref(&self) -> &Self::Target {
        &self.graph
    }
}

impl DerefMut for ResourceGraph {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.version = fresh_version();
        &mut self.graph
    }
}

impl ResourceGraph {
    pub fn new() -> Self {
        Self {
            graph: periplus::Graph::new(),
            facets: periplus::FacetStore::new(),
            version: fresh_version(),
        }
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn facets(&self) -> &periplus::FacetStore<Uuid> {
        &self.facets
    }

    pub fn facets_mut(&mut self) -> &mut periplus::FacetStore<Uuid> {
        self.version = fresh_version();
        &mut self.facets
    }

    pub fn resource(&self, id: Uuid) -> Option<&ResourceNode> {
        self.graph.get(&id).map(|r| &**r)
    }

    pub fn resource_nodes(&self) -> impl Iterator<Item = &ResourceNode> {
        self.graph.nodes().map(|(_, resource)| &**resource)
    }

    pub fn resource_edges(
        &self,
    ) -> impl Iterator<Item = (&ResourceNode, &ResourceNode, &EdgePayload)> {
        self.graph.inner().edge_references().map(|edge| {
            (
                &**self.graph
                    .node(edge.source())
                    .expect("resource endpoint exists"),
                &**self.graph
                    .node(edge.target())
                    .expect("resource endpoint exists"),
                &**edge.weight(),
            )
        })
    }

    pub fn resource_record(&self, id: Uuid) -> Option<PersistedResourceRecord> {
        let resource = self.resource(id)?;
        Some(record_of(resource, self.facets.facets_of(&id)))
    }

    pub fn resource_records(&self) -> Vec<PersistedResourceRecord> {
        self.resources_with_facets()
            .into_iter()
            .map(|(resource, facets)| record_of(resource, facets))
            .collect()
    }

    pub fn resources_with_facets(&self) -> Vec<(&ResourceNode, Option<&periplus::NodeFacets>)> {
        let resources: Vec<&ResourceNode> = self.resource_nodes().collect();
        let ids: Vec<Uuid> = resources.iter().map(|resource| resource.id()).collect();
        let facets = facets_of_each(&self.facets, &ids);
        resources.into_iter().zip(facets).collect()
    }

    pub fn resource_content<T: DeserializeOwned>(&self, id: Uuid, facet: &str) -> Option<T> {
        let value = self.facets.get(&id, &periplus::FacetId::new(facet))?;
        T::deserialize(value).ok()
    }

    pub fn resource_properties(&self, id: Uuid) -> Vec<NodeProperty> {
        self.resource_content(id, RESOURCE_PROPERTIES)
            .unwrap_or_default()
    }

    pub fn resource_classification_variants(&self, id: Uuid) -> Vec<ClassificationVariant> {
        self.resource_content(id, RESOURCE_CLASSIFICATIONS)
            .unwrap_or_default()
    }

    pub fn resource_tag_concept(&self, id: Uuid) -> Option<TagConcept> {
        self.resource_content(id, TAG_CONCEPT)
    }

    pub fn resource_tag_labels(&self, id: Uuid) -> HashSet<String> {
        self.resource_edges()
            .filter(|(from, _, payload)| {
                from.id() == id
                    && payload
                        .held_semantic_statements()
                        .any(|statement| statement.predicate == TAGGED_WITH_IRI)
            })
            .filter_map(|(_, to, _)| {
                self.resource_tag_concept(to.id())
                    .map(|concept| concept.label)
            })
            .collect()
    }
}

pub fn facets_of_each<'a>(
    store: &'a periplus::FacetStore<Uuid>,
    ids: &[Uuid],
) -> Vec<Option<&'a periplus::NodeFacets>> {
    ids.iter().map(|id| store.facets_of(id)).collect()
}

pub fn properties_in(facets: Option<&periplus::NodeFacets>) -> Vec<NodeProperty> {
    facets
        .and_then(|facets| facets.get(&periplus::FacetId::new(RESOURCE_PROPERTIES)))
        .and_then(|value| <Vec<NodeProperty> as serde::Deserialize>::deserialize(value).ok())
        .unwrap_or_default()
}

fn record_of(
    resource: &ResourceNode,
    facets: Option<&periplus::NodeFacets>,
) -> PersistedResourceRecord {
    let facets = facets
        .into_iter()
        .flat_map(|facets| facets.iter())
        .map(|(facet, value)| PersistedResourceFacet {
            facet: facet.as_str().to_string(),
            value_json: serde_json::to_string(value).expect("JSON value serializes"),
        })
        .collect();
    PersistedResourceRecord {
        canonical_iri: resource.canonical_iri().to_string(),
        facets,
    }
}
