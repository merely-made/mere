use oxrdf::{GraphName, NamedNode, Quad};
use petgraph::Direction;
use petgraph::visit::EdgeRef;
use uuid::Uuid;

pub use crate::resource_metadata::{SKOS_CONCEPT, SKOS_PREF_LABEL};

use crate::model::{CoverageNote, EdgePayload, ResourceGraph, ResourceNode};
use crate::{
    ASSERTION_HISTORY_GRAPH_IRI, graph_name_for_scope, push_quad,
    push_semantic_statement_metadata_quads,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ProjectionKey([u64; 8]);

impl ProjectionKey {
    pub const fn new(parts: [u64; 8]) -> Self {
        Self(parts)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ProjectionSource {
    Node(Uuid),
    Resource(Uuid),
    Resources,
}

pub fn resource_source_quads(resources: &ResourceGraph, id: Uuid) -> Option<SourceQuads> {
    let key = resources.key_of(&id)?;
    let resource = resources.node(key)?;
    let mut held = crate::resource_metadata::quads(resources, resource);
    let mut withdrawn = Vec::new();
    let subject = NamedNode::new(resource.canonical_iri().to_owned()).ok();
    for edge in resources.inner().edges_directed(key, Direction::Outgoing) {
        let Some(to) = resources.node(edge.target()) else {
            continue;
        };
        held.extend(resource_edge_quads(resource, to, edge.weight()));
        if let (Some(subject), Ok(target)) =
            (&subject, NamedNode::new(to.canonical_iri().to_owned()))
        {
            push_withdrawn_reifiers(&mut withdrawn, subject, &target, edge.weight());
        }
    }
    Some(SourceQuads {
        subject: Some(resource.canonical_iri().to_string()),
        held,
        withdrawn,
    })
}

pub fn resource_sources(resources: &ResourceGraph) -> impl Iterator<Item = ProjectionSource> + '_ {
    resources
        .resource_nodes()
        .map(|resource| ProjectionSource::Resource(resource.id()))
}

pub fn resource_dependents(resources: &ResourceGraph, id: Uuid) -> Vec<ProjectionSource> {
    let Some(key) = resources.key_of(&id) else {
        return Vec::new();
    };
    let mut sources: Vec<ProjectionSource> = resources
        .inner()
        .edges_directed(key, Direction::Incoming)
        .filter(|edge| edge.source() != key)
        .filter_map(|edge| resources.node(edge.source()))
        .map(|resource| ProjectionSource::Resource(resource.id()))
        .collect();
    sources.sort_unstable();
    sources.dedup();
    sources
}

#[derive(Clone, Debug, Default)]
pub struct SourceQuads {
    pub subject: Option<String>,
    pub held: Vec<Quad>,
    pub withdrawn: Vec<Quad>,
}

pub use crate::session::SessionGraph;

pub trait RdfSource: Sync {
    fn held_quads(&self) -> Box<dyn Iterator<Item = Quad> + '_>;

    fn withdrawn_reifier_quads(&self) -> Vec<Quad>;

    fn listed_subjects(&self) -> Vec<String> {
        Vec::new()
    }

    fn projection_key(&self) -> ProjectionKey;

    fn sources(&self) -> Option<Vec<ProjectionSource>> {
        None
    }

    fn source_quads(&self, _source: ProjectionSource) -> Option<SourceQuads> {
        None
    }

    fn dependents(&self, _source: ProjectionSource) -> Vec<ProjectionSource> {
        Vec::new()
    }

    fn resource_graph(&self) -> &ResourceGraph;

    fn coverage_note(&self) -> CoverageNote {
        CoverageNote::default()
    }

    fn coverage_for_resource_refs(&self, _references: &[Uuid]) -> CoverageNote {
        CoverageNote::default()
    }
}

pub fn resource_quads(resources: &ResourceGraph) -> impl Iterator<Item = Quad> + '_ {
    resources
        .resource_nodes()
        .flat_map(|resource| crate::resource_metadata::quads(resources, resource))
        .chain(
            resources
                .resource_edges()
                .flat_map(|(from, to, payload)| resource_edge_quads(from, to, payload)),
        )
}

fn resource_edge_quads(from: &ResourceNode, to: &ResourceNode, payload: &EdgePayload) -> Vec<Quad> {
    let mut quads = Vec::new();
    let (Ok(subject), Ok(target)) = (
        NamedNode::new(from.canonical_iri().to_owned()),
        NamedNode::new(to.canonical_iri().to_owned()),
    ) else {
        return quads;
    };
    for statement in payload.held_assertions() {
        push_quad(
            &mut quads,
            &subject,
            &statement.predicate,
            target.clone().into(),
            &statement.graph_scope,
        );
        if let Some(graph_name) = graph_name_for_scope(&statement.graph_scope) {
            push_semantic_statement_metadata_quads(
                &mut quads,
                &subject,
                &statement.predicate,
                target.clone().into(),
                statement,
                graph_name,
                false,
            );
        }
    }
    let mut seen = std::collections::HashSet::new();
    quads.retain(|quad| seen.insert(quad.clone()));
    quads
}

pub fn history_graph() -> GraphName {
    GraphName::NamedNode(NamedNode::new_unchecked(ASSERTION_HISTORY_GRAPH_IRI))
}

pub fn push_withdrawn_reifiers(
    quads: &mut Vec<Quad>,
    subject: &NamedNode,
    target: &NamedNode,
    payload: &EdgePayload,
) {
    for statement in payload
        .assertions()
        .iter()
        .filter(|statement| statement.withdrawn.is_some())
    {
        push_semantic_statement_metadata_quads(
            quads,
            subject,
            &statement.predicate,
            target.clone().into(),
            statement,
            history_graph(),
            true,
        );
    }
}

pub fn resource_withdrawn_reifier_quads(resources: &ResourceGraph) -> Vec<Quad> {
    let mut quads = Vec::new();
    for (from, to, payload) in resources.resource_edges() {
        let (Ok(subject), Ok(target)) = (
            NamedNode::new(from.canonical_iri().to_owned()),
            NamedNode::new(to.canonical_iri().to_owned()),
        ) else {
            continue;
        };
        push_withdrawn_reifiers(&mut quads, &subject, &target, payload);
    }
    quads
}

impl RdfSource for ResourceGraph {
    fn held_quads(&self) -> Box<dyn Iterator<Item = Quad> + '_> {
        Box::new(resource_quads(self))
    }

    fn withdrawn_reifier_quads(&self) -> Vec<Quad> {
        resource_withdrawn_reifier_quads(self)
    }

    fn projection_key(&self) -> ProjectionKey {
        ProjectionKey::new([self.version(), 0, 0, 0, 0, 0, 0, 0])
    }

    fn sources(&self) -> Option<Vec<ProjectionSource>> {
        Some(resource_sources(self).collect())
    }

    fn source_quads(&self, source: ProjectionSource) -> Option<SourceQuads> {
        match source {
            ProjectionSource::Resource(id) => resource_source_quads(self, id),
            ProjectionSource::Node(_) | ProjectionSource::Resources => None,
        }
    }

    fn dependents(&self, source: ProjectionSource) -> Vec<ProjectionSource> {
        match source {
            ProjectionSource::Resource(id) => resource_dependents(self, id),
            ProjectionSource::Node(_) | ProjectionSource::Resources => Vec::new(),
        }
    }

    fn resource_graph(&self) -> &ResourceGraph {
        self
    }
}
