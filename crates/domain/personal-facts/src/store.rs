// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Writing records and edges through a [`SessionGraph`]'s recorded resource
//! writes, and reading what a graph holds in one pass.

use mere::model::{
    AssertionBasis, Author, ClassificationProvenance, ClassificationScheme, ClassificationStatus,
    ClassificationVariant, GraphScope, NodeClassification, NodeProperty, PersistedEdge,
    PersistedResourceFacet, PersistedResourceRecord, PersistedSemanticStatement,
    RESOURCE_CLASSIFICATIONS, RESOURCE_PROPERTIES, ResourceNode,
};
use mere::profile::intern::TermId;
use mere::session::SessionGraph;

use crate::statements::{Field, handle, properties};
use crate::vocab::{self, ids};

/// One resource as the facts read it.
pub struct HeldResource {
    pub iri: String,
    pub facets: Vec<String>,
    pub properties: Vec<NodeProperty>,
    pub classes: Vec<ClassificationVariant>,
}

/// One held statement on a resource edge.
pub struct HeldStatement {
    pub from: String,
    pub to: String,
    pub id: String,
    pub predicate: String,
}

/// Every resource and held resource-edge statement of a graph, read in one
/// pass; a validation reads the complete graph, as it did over facets.
pub struct Held {
    pub resources: Vec<HeldResource>,
    pub statements: Vec<HeldStatement>,
}

impl Held {
    pub fn of<G: SessionGraph>(graph: &G) -> Self {
        let store = graph.resources();
        let resources = store
            .resources_with_facets()
            .into_iter()
            .map(|(resource, facets)| HeldResource {
                iri: resource.canonical_iri().to_owned(),
                facets: facets
                    .into_iter()
                    .flat_map(|facets| facets.iter())
                    .map(|(name, _)| name.as_str().to_owned())
                    .collect(),
                properties: store.resource_properties(resource.id()),
                classes: store.resource_classification_variants(resource.id()),
            })
            .collect();
        let statements = store
            .resource_edges()
            .flat_map(|(from, to, payload)| {
                payload.held_assertions().map(|statement| HeldStatement {
                    from: from.canonical_iri().to_owned(),
                    to: to.canonical_iri().to_owned(),
                    id: statement.statement_id.clone(),
                    predicate: statement.predicate.clone(),
                })
            })
            .collect();
        Self {
            resources,
            statements,
        }
    }

    pub fn resource(&self, iri: &str) -> Option<&HeldResource> {
        self.resources.iter().find(|resource| resource.iri == iri)
    }

    /// The held statements under `predicate` from `from`.
    pub fn outgoing<'a>(
        &'a self,
        from: &'a str,
        predicate: TermId,
    ) -> impl Iterator<Item = &'a HeldStatement> + 'a {
        self.statements
            .iter()
            .filter(move |s| s.from == from && s.predicate == vocab::iri(predicate))
    }
}

/// The class a record resource holds, as the export states `rdf:type`
/// (declared-lens D50 (3)).
pub fn class_variant(record: &str, class: TermId) -> ClassificationVariant {
    ClassificationVariant {
        variant_id: format!("{record}#type"),
        original_variant_id: None,
        classification: NodeClassification {
            scheme: ClassificationScheme::Custom("rdf:type".into()),
            value: vocab::iri(class).to_owned(),
            label: None,
            confidence: 1.0,
            provenance: ClassificationProvenance::UserAuthored,
            status: ClassificationStatus::Accepted,
            primary: true,
        },
        origins: Vec::new(),
    }
}

/// The record a personal record's resource holds: its literals and its class.
pub fn record_of(
    iri: &str,
    class: TermId,
    fields: &[Field],
) -> Result<PersistedResourceRecord, String> {
    Ok(PersistedResourceRecord {
        canonical_iri: iri.to_owned(),
        facets: vec![
            PersistedResourceFacet {
                facet: RESOURCE_CLASSIFICATIONS.into(),
                value_json: json(&vec![class_variant(iri, class)])?,
            },
            PersistedResourceFacet {
                facet: RESOURCE_PROPERTIES.into(),
                value_json: json(&properties(iri, fields))?,
            },
        ],
    })
}

fn json<T: serde::Serialize>(value: &T) -> Result<String, String> {
    serde_json::to_string(value).map_err(|e| e.to_string())
}

/// Write `record` at its IRI. A record is immutable: writing the one held is a
/// no-op and writing another is refused.
pub fn put_record<G: SessionGraph>(
    graph: &mut G,
    record: PersistedResourceRecord,
) -> Result<(), String> {
    let resource = ResourceNode::for_term(&record.canonical_iri);
    if let Some(held) = graph.resources().resource_record(resource.id()) {
        return if same_record(&held, &record) {
            Ok(())
        } else {
            Err("immutable personal resource cannot be overwritten".into())
        };
    }
    // A record write carries no attribution of its own: the session that
    // journals it attributes the change.
    let _ = SessionGraph::write_resource_record(
        graph,
        &Author::user(),
        resource.id(),
        Some(record.clone()),
    );
    match graph.resources().resource_record(resource.id()) {
        Some(held) if same_record(&held, &record) => Ok(()),
        _ => Err("personal resource could not be written".into()),
    }
}

/// Facets compared as values, in any order.
fn same_record(a: &PersistedResourceRecord, b: &PersistedResourceRecord) -> bool {
    let facets = |record: &PersistedResourceRecord| {
        let mut facets: Vec<(String, Option<serde_json::Value>)> = record
            .facets
            .iter()
            .map(|f| (f.facet.clone(), serde_json::from_str(&f.value_json).ok()))
            .collect();
        facets.sort_by(|x, y| x.0.cmp(&y.0));
        facets
    };
    a.canonical_iri == b.canonical_iri && facets(a) == facets(b)
}

/// Hold a bare resource at `iri`, a subject or an external target (D50 (2)).
pub fn put_bare<G: SessionGraph>(graph: &mut G, iri: &str) -> Result<(), String> {
    put_record(
        graph,
        PersistedResourceRecord {
            canonical_iri: iri.to_owned(),
            facets: Vec::new(),
        },
    )
}

/// State `predicate` from `from` to `to` with handle `id`, keeping every
/// statement the pair already holds. Restating it is a no-op; a different
/// statement under the same handle is refused. `asserter` is who states it
/// (long-runs D85): a statement with none is an old form the engine refuses.
pub fn put_statement<G: SessionGraph>(
    graph: &mut G,
    asserter: &str,
    from: &str,
    to: &str,
    id: &str,
    predicate: TermId,
) -> Result<(), String> {
    let predicate = vocab::iri(predicate);
    crate::require_asserter(asserter)?;
    let (source, target) = (
        ResourceNode::for_term(from).id(),
        ResourceNode::for_term(to).id(),
    );
    let mut edges = graph.resources().persisted_edges_between(source, target);
    if let Some(held) = edges
        .iter()
        .flat_map(PersistedEdge::retained_assertions)
        .find(|statement| statement.statement_id == id)
    {
        return if held.predicate == predicate && held.withdrawn.is_none() {
            Ok(())
        } else {
            Err("immutable personal statement cannot be overwritten".into())
        };
    }
    let statement = PersistedSemanticStatement {
        statement_id: id.to_owned(),
        predicate: predicate.to_owned(),
        label: None,
        graph_scope: GraphScope::Default,
        provenance_iri: Some(asserter.to_owned()),
        asserted_at_ms: None,
        first_asserted_ms: None,
        withdrawn: None,
        basis: AssertionBasis::default(),
    };
    match edges.first_mut() {
        Some(edge) => {
            let mut rows = edge.retained_assertions().to_vec();
            rows.push(statement);
            *edge = PersistedEdge::of(source.to_string(), target.to_string(), rows);
        },
        None => edges.push(PersistedEdge::of(
            source.to_string(),
            target.to_string(),
            vec![statement],
        )),
    }
    let _ = SessionGraph::write_resource_edges(graph, &Author::user(), source, target, edges);
    let written = graph
        .resources()
        .persisted_edges_between(source, target)
        .iter()
        .flat_map(PersistedEdge::retained_assertions)
        .any(|statement| statement.statement_id == id && statement.predicate == predicate);
    if written {
        Ok(())
    } else {
        Err("personal statement could not be written".into())
    }
}

/// A record's subject edge handle.
pub fn subject_handle(record: &str) -> String {
    handle(record, vocab::iri(ids::SUBJECT))
}
