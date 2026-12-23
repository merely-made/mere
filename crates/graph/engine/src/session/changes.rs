use std::collections::{BTreeMap, BTreeSet, HashSet};

use oxrdf::{GraphName, Literal, NamedOrBlankNode, Quad, Term};
use uuid::Uuid;

use crate::acquire::ingest::{scope_from_graph_name, subject_iri};
use crate::model::edge_encode::persisted_edge_for_ids;
use crate::model::{
    AssertionWithdrawal, Author, ClassificationScheme, ClassificationVariant, EdgePayload,
    GraphScope, NodeProperty, PersistedResourceFacet, PersistedResourceRecord,
    RESOURCE_CLASSIFICATIONS, RESOURCE_PROPERTIES, ResourceDelta, ResourceGraph,
    SemanticStatementSpec, Vocabulary,
};
use crate::projection::{SKOS_CONCEPT, SKOS_PREF_LABEL};
use crate::reifier::statement_id_from_reifier;
use crate::{
    ASSERTION_HISTORY_GRAPH_IRI, PROV_WAS_ATTRIBUTED_TO, RDF_TYPE, XSD_STRING, property_literal,
};

const CHANGE_NAMESPACE: &str = "change";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChangeSet {
    pub asserted: Vec<Quad>,
    pub withdrawn: Vec<Quad>,
    pub graphs_created: Vec<NamedOrBlankNode>,
    pub graphs_dropped: Vec<NamedOrBlankNode>,
}

impl ChangeSet {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LeftReason {
    AssertedByOthers(Vec<String>),
    DescribesStatement,
    DefinesTag,
    NotInResources,
    NoRecordForm,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Left {
    pub quad: Quad,
    pub reason: LeftReason,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChangeEdits {
    pub edits: Vec<ResourceDelta>,
    pub asserted: usize,
    pub withdrawn: usize,
    pub left: Vec<Left>,
    pub empty_graphs: Vec<NamedOrBlankNode>,
}

impl ChangeSet {
    pub fn edits(
        &self,
        resources: &ResourceGraph,
        author: &Author,
        at_ms: Option<u64>,
    ) -> ChangeEdits {
        let mut editor = Editor::new(resources, author.asserter_iri(), at_ms);
        for quad in &self.withdrawn {
            editor.withdraw(quad);
        }
        for quad in &self.asserted {
            editor.assert(quad);
        }
        editor.finish(self)
    }
}

struct Edited<T> {
    rows: Vec<T>,
    changed: bool,
}

struct Editor<'a> {
    resources: &'a ResourceGraph,
    asserter: String,
    at_ms: Option<u64>,
    created: BTreeMap<Uuid, String>,
    properties: BTreeMap<Uuid, Edited<NodeProperty>>,
    types: BTreeMap<Uuid, Edited<ClassificationVariant>>,
    pairs: BTreeMap<(Uuid, Uuid), Vec<EdgePayload>>,
    changed_pairs: BTreeSet<(Uuid, Uuid)>,
    withdrawn_ids: HashSet<String>,
    descriptions: Vec<(String, Quad)>,
    outcome: ChangeEdits,
}

impl<'a> Editor<'a> {
    fn new(resources: &'a ResourceGraph, asserter: String, at_ms: Option<u64>) -> Self {
        Self {
            resources,
            asserter,
            at_ms,
            created: BTreeMap::new(),
            properties: BTreeMap::new(),
            types: BTreeMap::new(),
            pairs: BTreeMap::new(),
            changed_pairs: BTreeSet::new(),
            withdrawn_ids: HashSet::new(),
            descriptions: Vec::new(),
            outcome: ChangeEdits::default(),
        }
    }

    fn leave(&mut self, quad: &Quad, reason: LeftReason) {
        self.outcome.left.push(Left {
            quad: quad.clone(),
            reason,
        });
    }

    fn pair(&mut self, from: Uuid, to: Uuid) -> &mut Vec<EdgePayload> {
        self.pairs.entry((from, to)).or_insert_with(|| {
            let ends = self.resources.key_of(&from).zip(self.resources.key_of(&to));
            ends.into_iter()
                .flat_map(|(from, to)| self.resources.inner().edges_connecting(from, to))
                .map(|edge| (**edge.weight()).clone())
                .collect()
        })
    }

    fn properties_of(&mut self, id: Uuid) -> &mut Edited<NodeProperty> {
        self.properties.entry(id).or_insert_with(|| Edited {
            rows: self.resources.resource_properties(id),
            changed: false,
        })
    }

    fn withdraw(&mut self, quad: &Quad) {
        let subject = subject_iri(&quad.subject, CHANGE_NAMESPACE);
        if let Ok(Some(statement)) = statement_id_from_reifier(&subject) {
            self.descriptions.push((statement, quad.clone()));
            return;
        }
        let from = periplus::resource_id_from_canonical_iri(&subject);
        let scope = scope_from_graph_name(&quad.graph_name, CHANGE_NAMESPACE);
        let found = match &quad.object {
            Term::Literal(value) => self.withdraw_property(from, quad, value, &scope),
            Term::NamedNode(object) => self.withdraw_relation(from, quad, object.as_str(), &scope),
            Term::BlankNode(_) | Term::Triple(_) => Found::default(),
        };
        if !found.others.is_empty() {
            let others = found.others.into_iter().collect();
            self.leave(quad, LeftReason::AssertedByOthers(others));
        } else if self.defines_tag(from, quad) {
            self.leave(quad, LeftReason::DefinesTag);
        } else if found.withdrawn {
            self.outcome.withdrawn += 1;
        } else {
            self.leave(quad, LeftReason::NotInResources);
        }
    }

    fn defines_tag(&self, id: Uuid, quad: &Quad) -> bool {
        quad.graph_name == GraphName::DefaultGraph
            && self.resources.resource_tag_concept(id).is_some_and(|tag| {
                match (quad.predicate.as_str(), &quad.object) {
                    (RDF_TYPE, Term::NamedNode(class)) => class.as_str() == SKOS_CONCEPT,
                    (PROV_WAS_ATTRIBUTED_TO, Term::NamedNode(owner)) => {
                        owner.as_str() == tag.owner_iri
                    },
                    (SKOS_PREF_LABEL, Term::Literal(label)) => {
                        *label == Literal::new_simple_literal(tag.label)
                    },
                    _ => false,
                }
            })
    }

    fn withdraw_property(
        &mut self,
        id: Uuid,
        quad: &Quad,
        value: &Literal,
        scope: &GraphScope,
    ) -> Found {
        let asserter = self.asserter.clone();
        let edited = self.properties_of(id);
        let mut found = Found::default();
        let mut ids = Vec::new();
        edited.rows.retain(|property| {
            if property.predicate != quad.predicate.as_str()
                || property.graph_scope != *scope
                || property_literal(property) != *value
            {
                return true;
            }
            let keep = found.meet(property.provenance_iri.as_deref(), &asserter);
            if !keep {
                ids.push(property.statement_id.clone());
            }
            keep
        });
        edited.changed |= !ids.is_empty();
        self.withdrawn_ids.extend(ids);
        found
    }

    fn withdraw_relation(
        &mut self,
        from: Uuid,
        quad: &Quad,
        object: &str,
        scope: &GraphScope,
    ) -> Found {
        let mut found = Found::default();
        if quad.predicate.as_str() == RDF_TYPE && *scope == GraphScope::Default {
            self.withdraw_type(from, object, &mut found);
        }
        let to = periplus::resource_id_from_canonical_iri(object);
        let withdrawal = AssertionWithdrawal {
            at_ms: self.at_ms,
            by: Some(self.asserter.clone()),
        };
        let asserter = self.asserter.clone();
        let mut ids = Vec::new();
        for payload in self.pair(from, to) {
            let mine: Vec<String> = payload
                .held_assertions()
                .filter(|statement| {
                    statement.predicate == quad.predicate.as_str()
                        && statement.graph_scope == *scope
                        && !found.meet(statement.provenance_iri.as_deref(), &asserter)
                })
                .map(|statement| statement.statement_id.clone())
                .collect();
            for id in mine {
                payload.withdraw_semantic_statement(&id, withdrawal.clone());
                ids.push(id);
            }
        }
        if !ids.is_empty() {
            self.changed_pairs.insert((from, to));
            self.withdrawn_ids.extend(ids);
        }
        found
    }

    fn withdraw_type(&mut self, id: Uuid, class: &str, found: &mut Found) {
        let edited = self.types.entry(id).or_insert_with(|| Edited {
            rows: self.resources.resource_classification_variants(id),
            changed: false,
        });
        let mut withdrawn = false;
        edited.rows.retain_mut(|variant| {
            let kind = &variant.classification;
            if kind.value != class
                || !kind.status.is_affirmative()
                || !matches!(&kind.scheme, ClassificationScheme::Custom(name) if name == "rdf:type")
            {
                return true;
            }
            let origins = variant.origins.len();
            variant.origins.retain(|origin| {
                let holder = origin.author.as_ref().map(Author::asserter_iri);
                found.meet(holder.as_deref(), &self.asserter)
            });
            withdrawn |= variant.origins.is_empty() || variant.origins.len() < origins;
            !variant.origins.is_empty()
        });
        found.withdrawn |= withdrawn;
        edited.changed |= withdrawn;
    }

    fn assert(&mut self, quad: &Quad) {
        let scope = scope_from_graph_name(&quad.graph_name, CHANGE_NAMESPACE);
        let history =
            matches!(&scope, GraphScope::Custom(name) if name == ASSERTION_HISTORY_GRAPH_IRI);
        let object = match &quad.object {
            _ if history => None,
            Term::NamedNode(object) => Some(Ok(object.as_str().to_string())),
            Term::BlankNode(object) => {
                Some(Ok(subject_iri(&object.clone().into(), CHANGE_NAMESPACE)))
            },
            Term::Literal(value) if value.direction().is_none() => Some(Err(value)),
            Term::Literal(_) | Term::Triple(_) => None,
        };
        let session_only = Vocabulary::core().is_session_only(quad.predicate.as_str());
        let object = object.filter(|object| object.is_err() || !session_only);
        let Some(object) = object else {
            self.leave(quad, LeftReason::NoRecordForm);
            return;
        };
        let from = self.resource(subject_iri(&quad.subject, CHANGE_NAMESPACE));
        let predicate = quad.predicate.as_str().to_string();
        let asserter = Some(self.asserter.clone());
        let asserted_at_ms = self.at_ms;
        match object {
            Ok(object) => {
                let to = self.resource(object);
                let payloads = self.pair(from, to);
                if payloads.is_empty() {
                    payloads.push(EdgePayload::new());
                }
                payloads[0].assert_semantic_statement(SemanticStatementSpec {
                    predicate,
                    graph_scope: scope,
                    provenance_iri: asserter,
                    asserted_at_ms,
                    ..SemanticStatementSpec::default()
                });
                self.changed_pairs.insert((from, to));
            },
            Err(value) => {
                let mut property = NodeProperty::new(predicate, value.value().to_string())
                    .with_graph_scope(scope)
                    .with_metadata(asserter, asserted_at_ms);
                property.lang = value.language().map(str::to_string);
                let datatype = value.datatype().as_str();
                property.datatype = (property.lang.is_none() && datatype != XSD_STRING)
                    .then(|| datatype.to_string());
                let edited = self.properties_of(from);
                edited.rows.push(property);
                edited.changed = true;
            },
        }
        self.outcome.asserted += 1;
    }

    fn resource(&mut self, iri: String) -> Uuid {
        let id = periplus::resource_id_from_canonical_iri(&iri);
        if self.resources.resource(id).is_none() {
            self.created.entry(id).or_insert(iri);
        }
        id
    }

    fn finish(mut self, changes: &ChangeSet) -> ChangeEdits {
        for (statement, quad) in std::mem::take(&mut self.descriptions) {
            if !self.withdrawn_ids.contains(&statement) {
                self.leave(&quad, LeftReason::DescribesStatement);
            }
        }
        let named: HashSet<&GraphName> = changes.asserted.iter().map(|q| &q.graph_name).collect();
        self.outcome.empty_graphs = changes
            .graphs_created
            .iter()
            .filter(|name| !named.contains(&GraphName::from((*name).clone())))
            .cloned()
            .collect();

        let mut touched: BTreeSet<Uuid> = self.created.keys().copied().collect();
        touched.extend(changed_ids(&self.properties));
        touched.extend(changed_ids(&self.types));
        let records = touched
            .into_iter()
            .map(|id| ResourceDelta::ReplaySetResourceRecordById {
                resource_id: id.to_string(),
                record: Some(self.record(id)),
            });
        let edges = self.changed_pairs.iter().map(|&(from, to)| {
            let payloads = self.pairs[&(from, to)].iter();
            ResourceDelta::ReplaySetResourceEdgesByIds {
                from_resource_id: from.to_string(),
                to_resource_id: to.to_string(),
                edges: payloads
                    .map(|payload| persisted_edge_for_ids(from, to, payload))
                    .collect(),
            }
        });
        let edits = records.chain(edges).collect();
        ChangeEdits {
            edits,
            ..self.outcome
        }
    }

    fn record(&self, id: Uuid) -> PersistedResourceRecord {
        let mut record =
            self.resources
                .resource_record(id)
                .unwrap_or_else(|| PersistedResourceRecord {
                    canonical_iri: self.created[&id].clone(),
                    facets: Vec::new(),
                });
        replace_facet(&mut record, RESOURCE_PROPERTIES, self.properties.get(&id));
        replace_facet(&mut record, RESOURCE_CLASSIFICATIONS, self.types.get(&id));
        record
    }
}

#[derive(Default)]
struct Found {
    withdrawn: bool,
    others: BTreeSet<String>,
}

impl Found {
    fn meet(&mut self, holder: Option<&str>, asserter: &str) -> bool {
        match holder {
            Some(other) if other != asserter => {
                self.others.insert(other.to_string());
                true
            },
            _ => {
                self.withdrawn = true;
                false
            },
        }
    }
}

fn changed_ids<T>(edited: &BTreeMap<Uuid, Edited<T>>) -> impl Iterator<Item = Uuid> {
    edited
        .iter()
        .filter(|(_, edited)| edited.changed)
        .map(|(id, _)| *id)
}

fn replace_facet<T: serde::Serialize>(
    record: &mut PersistedResourceRecord,
    facet: &str,
    edited: Option<&Edited<T>>,
) {
    let Some(edited) = edited.filter(|edited| edited.changed) else {
        return;
    };
    record.facets.retain(|held| held.facet != facet);
    if !edited.rows.is_empty() {
        record.facets.push(PersistedResourceFacet {
            facet: facet.to_string(),
            value_json: serde_json::to_string(&edited.rows).expect("records serialize"),
        });
    }
}
