use std::collections::{BTreeSet, HashMap};

use crate::RdfSource;
use crate::dataset::DerivedView;
use crate::model::CoverageNote;
use oxrdf::Term;

#[path = "query/answer.rs"]
mod answer;
#[path = "query/indexed.rs"]
mod indexed;
#[path = "query/update.rs"]
mod update;
#[path = "query/working.rs"]
mod working;
#[path = "query/write.rs"]
mod write;

pub use crate::dataset::{IndexedDataset, View};
pub use answer::{
    Answer, Answered, Answering, Ended, Items, Limit, QueryError, QueryLimits, QueryOptions, Row,
    Rows, plain_text,
};
pub use indexed::IndexedRead;
pub use sparesults::QueryResultsFormat;
pub use spareval::CancellationToken;
pub use update::{
    LoadRequest, PausedUpdate, UpdateError, UpdateOptions, UpdateStep, sparql_update_on,
};
pub use write::{AnswerFormat, WriteError, write_answer};

pub fn sparql<S: RdfSource + ?Sized>(graph: &S, query: &str) -> Result<Answered, QueryError> {
    let dataset = IndexedDataset::for_graph(graph);
    sparql_on(&dataset, query, View::Live, graph.coverage_note().into())
}

pub fn sparql_with_history<S: RdfSource + ?Sized>(
    graph: &S,
    query: &str,
) -> Result<Answered, QueryError> {
    let dataset = IndexedDataset::for_graph(graph);
    sparql_on(&dataset, query, View::History, graph.coverage_note().into())
}

/// The whole answer. [`IndexedRead::query`] gives the same one a row at a time.
pub fn sparql_on(
    dataset: &IndexedDataset,
    query: &str,
    view: View,
    options: QueryOptions,
) -> Result<Answered, QueryError> {
    dataset.read(view).query(query, options)?.finish()
}

pub fn sparql_derived_on(
    view: DerivedView<'_>,
    query: &str,
    options: QueryOptions,
) -> Result<Answered, QueryError> {
    view.read().query(query, options)?.finish()
}

/// Answers from a plain RDF dataset, which the tests compare with the index.
pub fn sparql_materialized<S: RdfSource + ?Sized>(
    graph: &S,
    query: &str,
) -> Result<Answered, QueryError> {
    let dataset: oxrdf::Dataset = crate::dataset_quads(graph).into_iter().collect();
    answer::start(&dataset, query, graph.coverage_note().into())?.finish()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceQueryMembers {
    pub members: Vec<uuid::Uuid>,
    pub missing_resources: Vec<uuid::Uuid>,
    pub coverage: CoverageNote,
    pub ended: Ended,
}

pub fn sparql_resource_members<S: RdfSource + ?Sized>(
    graph: &S,
    query: &str,
    member_variable: &str,
) -> Result<ResourceQueryMembers, QueryError> {
    let dataset = IndexedDataset::for_graph(graph);
    sparql_resource_members_on(
        &dataset,
        graph,
        query,
        member_variable,
        QueryOptions::default(),
    )
}

pub fn sparql_resource_members_on<S: RdfSource + ?Sized>(
    dataset: &IndexedDataset,
    graph: &S,
    query: &str,
    member_variable: &str,
    options: QueryOptions,
) -> Result<ResourceQueryMembers, QueryError> {
    let answering = dataset.read(View::Live).query(query, options)?;
    let Answer::Rows(Rows {
        variables,
        mut rows,
    }) = answering.answer
    else {
        let reason = "saved-query membership requires SELECT";
        return Err(QueryError::Unsuitable(reason.to_owned()));
    };
    let column = variables
        .iter()
        .position(|variable| variable.as_str() == member_variable)
        .ok_or_else(|| {
            QueryError::Unsuitable(format!("SELECT has no member variable ?{member_variable}"))
        })?;
    let identities: HashMap<_, _> = graph
        .resource_graph()
        .resource_nodes()
        .map(|r| (r.canonical_iri(), r.id()))
        .collect();
    let mut members = BTreeSet::new();
    let mut missing = BTreeSet::new();
    for row in rows.by_ref() {
        let iri = match &row?[column] {
            None => continue,
            Some(Term::NamedNode(iri)) => iri.as_str().to_owned(),
            Some(_) => {
                return Err(QueryError::Unsuitable(format!(
                    "?{member_variable} must contain Resource IRIs, not literals or blank nodes"
                )));
            },
        };
        if let Some(id) = identities.get(iri.as_str()) {
            members.insert(*id);
        } else {
            missing.insert(crate::model::ResourceNode::for_term(&iri).id());
        }
    }
    let missing_resources: Vec<_> = missing.into_iter().collect();
    let mut coverage = answering.coverage;
    for limit in graph.coverage_for_resource_refs(&missing_resources).limits {
        coverage.push(limit);
    }
    Ok(ResourceQueryMembers {
        members: members.into_iter().collect(),
        coverage,
        missing_resources,
        ended: rows.outcome(),
    })
}
