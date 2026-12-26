use std::collections::{HashMap, HashSet};
use std::fmt;
use std::iter::Zip;
use std::sync::Arc;
use std::vec::IntoIter;

use oxiri::Iri;
use oxrdf::{BlankNode, GraphName, NamedNode, NamedOrBlankNode, Quad, Term, Triple};
use spareval::{CancellationToken, DeleteInsertQuad, QueryEvaluationError, QueryEvaluator};
use spargebra::algebra::{GraphPattern, GraphTarget, QueryDataset};
use spargebra::term::{self, GroundQuadPattern, QuadPattern};
use spargebra::{GraphUpdateOperation, SparqlParser};

use super::working::{WorkingCopy, WorkingRead};
use crate::dataset::IndexedDataset;
use crate::session::ChangeSet;

#[derive(Clone, Default)]
pub struct UpdateOptions {
    pub base_iri: Option<String>,
    pub max_changes: Option<usize>,
    pub cancellation: Option<CancellationToken>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadRequest {
    pub source: NamedNode,
    pub destination: GraphName,
    pub silent: bool,
}

#[derive(Debug)]
pub enum UpdateStep {
    Ready(ChangeSet),
    Needs(Box<PausedUpdate>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateError {
    Base(String),
    Syntax(String),
    Evaluation(String),
    GraphExists(NamedNode),
    GraphMissing(NamedNode),
    Load { source: NamedNode, reason: String },
    TooManyChanges(usize),
    Cancelled,
}

impl fmt::Display for UpdateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Base(reason) => write!(f, "invalid base IRI: {reason}"),
            Self::Syntax(reason) => write!(f, "invalid update: {reason}"),
            Self::Evaluation(reason) => write!(f, "update failed: {reason}"),
            Self::GraphExists(graph) => write!(f, "graph {graph} already exists"),
            Self::GraphMissing(graph) => write!(f, "graph {graph} does not exist"),
            Self::Load { source, reason } => write!(f, "could not load {source}: {reason}"),
            Self::TooManyChanges(limit) => write!(f, "more than {limit} changes"),
            Self::Cancelled => f.write_str("the update was cancelled"),
        }
    }
}

impl std::error::Error for UpdateError {}

impl From<QueryEvaluationError> for UpdateError {
    fn from(error: QueryEvaluationError) -> Self {
        match error {
            QueryEvaluationError::Cancelled => Self::Cancelled,
            error => Self::Evaluation(error.to_string()),
        }
    }
}

pub fn sparql_update_on(
    dataset: impl Into<Arc<IndexedDataset>>,
    update: &str,
    options: UpdateOptions,
) -> Result<UpdateStep, UpdateError> {
    let mut parser = SparqlParser::new();
    if let Some(base) = &options.base_iri {
        parser = parser
            .with_base_iri(base.as_str())
            .map_err(|error| UpdateError::Base(error.to_string()))?;
    }
    let update = parser
        .parse_update(update)
        .map_err(|error| UpdateError::Syntax(error.to_string()))?;
    let mut evaluator = QueryEvaluator::new();
    if let Some(token) = &options.cancellation {
        evaluator = evaluator.with_cancellation_token(token.clone());
    }
    // A BASE can stand before each operation
    let bases = (0..update.operations.len()).map(|i| update.operation_base_iri(i).cloned());
    let bases: Vec<_> = bases.collect();
    Run {
        working: WorkingCopy::new(dataset.into()),
        operations: update.operations.into_iter().zip(bases),
        evaluator,
        options,
    }
    .advance()
}

pub struct PausedUpdate {
    run: Run,
    request: LoadRequest,
}

impl fmt::Debug for PausedUpdate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PausedUpdate")
            .field("request", &self.request)
            .finish_non_exhaustive()
    }
}

impl PausedUpdate {
    pub fn request(&self) -> &LoadRequest {
        &self.request
    }

    pub fn resume(
        mut self,
        document: Result<Vec<Quad>, String>,
    ) -> Result<UpdateStep, UpdateError> {
        let LoadRequest {
            source,
            destination,
            silent,
        } = self.request;
        match document.and_then(|quads| into_graph(quads, &destination)) {
            Ok(quads) => {
                if let Some(name) = graph_term(&destination) {
                    let graph = self.run.working.id(&name);
                    self.run.working.create_graph(graph);
                }
                self.run.insert(quads);
            },
            Err(_) if silent => {},
            Err(reason) => return Err(UpdateError::Load { source, reason }),
        }
        self.run.advance()
    }
}

struct Run {
    working: WorkingCopy,
    operations: Zip<IntoIter<GraphUpdateOperation>, IntoIter<Option<Iri<String>>>>,
    evaluator: QueryEvaluator,
    options: UpdateOptions,
}

impl Run {
    fn advance(mut self) -> Result<UpdateStep, UpdateError> {
        self.check(self.working.changed())?;
        while let Some((operation, base_iri)) = self.operations.next() {
            if let Some(request) = self.perform(operation, base_iri)? {
                let paused = PausedUpdate { run: self, request };
                return Ok(UpdateStep::Needs(Box::new(paused)));
            }
            self.check(self.working.changed())?;
        }
        Ok(UpdateStep::Ready(self.working.changes()))
    }

    fn check(&self, changes: usize) -> Result<(), UpdateError> {
        if self
            .options
            .cancellation
            .as_ref()
            .is_some_and(CancellationToken::is_cancelled)
        {
            return Err(UpdateError::Cancelled);
        }
        match self.options.max_changes {
            Some(limit) if changes > limit => Err(UpdateError::TooManyChanges(limit)),
            _ => Ok(()),
        }
    }

    fn perform(
        &mut self,
        operation: GraphUpdateOperation,
        base_iri: Option<Iri<String>>,
    ) -> Result<Option<LoadRequest>, UpdateError> {
        match operation {
            GraphUpdateOperation::InsertData { data } => {
                let mut labels = HashMap::new();
                self.insert(data.into_iter().map(|quad| Quad {
                    subject: relabel_node(quad.subject, &mut labels),
                    predicate: quad.predicate,
                    object: relabel(quad.object, &mut labels),
                    graph_name: graph_name(quad.graph_name),
                }));
            },
            GraphUpdateOperation::DeleteData { data } => {
                let rows: Vec<_> = data
                    .into_iter()
                    .map(|quad| {
                        self.working.row(&Quad {
                            subject: quad.subject.into(),
                            predicate: quad.predicate,
                            object: quad.object.into(),
                            graph_name: graph_name(quad.graph_name),
                        })
                    })
                    .collect();
                self.working.remove(rows);
            },
            GraphUpdateOperation::DeleteInsert {
                delete,
                insert,
                using,
                pattern,
            } => self.modify(delete, insert, base_iri, using, &pattern)?,
            GraphUpdateOperation::Load {
                silent,
                source,
                destination,
            } => {
                return Ok(Some(LoadRequest {
                    source,
                    destination: graph_name(destination),
                    silent,
                }));
            },
            GraphUpdateOperation::Clear { silent, graph } => self.clear(graph, silent, false)?,
            GraphUpdateOperation::Drop { silent, graph } => self.clear(graph, silent, true)?,
            GraphUpdateOperation::Create { silent, graph } => {
                let id = self.working.id(&graph);
                if !self.working.has_graph(id) {
                    self.working.create_graph(id);
                } else if !silent {
                    return Err(UpdateError::GraphExists(graph));
                }
            },
        }
        Ok(None)
    }

    fn insert(&mut self, quads: impl IntoIterator<Item = Quad>) {
        let rows: Vec<_> = quads
            .into_iter()
            .map(|quad| self.working.row(&quad))
            .collect();
        self.working.insert(rows);
    }

    fn modify(
        &mut self,
        delete: Vec<GroundQuadPattern>,
        insert: Vec<QuadPattern>,
        base_iri: Option<Iri<String>>,
        using: Option<QueryDataset>,
        pattern: &GraphPattern,
    ) -> Result<(), UpdateError> {
        let (mut gone, mut kept, mut new) = (HashSet::new(), HashSet::new(), HashSet::new());
        let deletes = !delete.is_empty();
        let changes = self
            .evaluator
            .prepare_delete_insert(delete, insert, base_iri, using, pattern)
            .execute(WorkingRead(&self.working))?;
        for change in changes {
            match change? {
                DeleteInsertQuad::Delete(quad) => {
                    let row = self.working.row(&quad);
                    if self.working.contains(&row) {
                        gone.insert(row);
                    }
                },
                DeleteInsertQuad::Insert(quad) => {
                    let row = self.working.row(&quad);
                    if !self.working.contains(&row) {
                        new.insert(row);
                        self.check(new.len())?;
                    } else if deletes {
                        kept.insert(row);
                    }
                },
            }
        }
        gone.retain(|row| !kept.contains(row));
        self.working.remove(gone);
        self.working.insert(new);
        Ok(())
    }

    fn clear(
        &mut self,
        target: GraphTarget,
        silent: bool,
        drop_graph: bool,
    ) -> Result<(), UpdateError> {
        let named = match target {
            GraphTarget::NamedNode(name) => {
                let id = self.working.id(&name);
                if !self.working.has_graph(id) {
                    return if silent {
                        Ok(())
                    } else {
                        Err(UpdateError::GraphMissing(name))
                    };
                }
                vec![id]
            },
            GraphTarget::DefaultGraph => {
                self.working.clear(None);
                Vec::new()
            },
            GraphTarget::NamedGraphs => self.working.graph_names().collect(),
            GraphTarget::AllGraphs => {
                self.working.clear(None);
                self.working.graph_names().collect()
            },
        };
        for graph in named {
            if drop_graph {
                self.working.drop_graph(graph);
            } else {
                self.working.clear(Some(graph));
            }
        }
        Ok(())
    }
}

fn graph_name(name: term::GraphName) -> GraphName {
    match name {
        term::GraphName::NamedNode(name) => name.into(),
        term::GraphName::DefaultGraph => GraphName::DefaultGraph,
    }
}

fn graph_term(name: &GraphName) -> Option<Term> {
    match name {
        GraphName::NamedNode(name) => Some(name.clone().into()),
        GraphName::BlankNode(name) => Some(name.clone().into()),
        GraphName::DefaultGraph => None,
    }
}

fn into_graph(quads: Vec<Quad>, destination: &GraphName) -> Result<Vec<Quad>, String> {
    let mut labels = HashMap::new();
    quads
        .into_iter()
        .map(|quad| {
            if quad.graph_name != GraphName::DefaultGraph {
                return Err(format!(
                    "the document names a graph of its own, {}",
                    quad.graph_name
                ));
            }
            Ok(Quad {
                subject: relabel_node(quad.subject, &mut labels),
                predicate: quad.predicate,
                object: relabel(quad.object, &mut labels),
                graph_name: destination.clone(),
            })
        })
        .collect()
}

fn relabel_node(
    node: NamedOrBlankNode,
    labels: &mut HashMap<BlankNode, BlankNode>,
) -> NamedOrBlankNode {
    match node {
        NamedOrBlankNode::BlankNode(label) => labels.entry(label).or_default().clone().into(),
        named @ NamedOrBlankNode::NamedNode(_) => named,
    }
}

pub(crate) fn relabel(term: Term, labels: &mut HashMap<BlankNode, BlankNode>) -> Term {
    match term {
        Term::BlankNode(label) => labels.entry(label).or_default().clone().into(),
        Term::Triple(triple) => {
            let Triple {
                subject,
                predicate,
                object,
            } = *triple;
            Triple {
                subject: relabel_node(subject, labels),
                predicate,
                object: relabel(object, labels),
            }
            .into()
        },
        term => term,
    }
}

#[cfg(test)]
#[path = "update_tests.rs"]
mod tests;
