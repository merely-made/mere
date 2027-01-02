use std::collections::BTreeSet;

use crate::RdfSource;
use crate::dataset::DerivedView;
use crate::model::CoverageNote;
use oxrdf::Term;

#[path = "query/answer.rs"]
mod answer;
pub mod cells;
#[cfg(all(feature = "disk-index", not(target_arch = "wasm32")))]
pub mod disk;
mod federated;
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
    Answer, Answered, Answering, Bounds, Ended, Items, Limit, QueryError, QueryLimits,
    QueryOptions, Row, Rows, plain_text,
};
pub use federated::{
    Call, Endpoint, Federated, FederatedError, FederatedOptions, FederatedStep, PausedQuery,
    Service, ServiceLimits, services, sparql_federated_on,
};
pub use indexed::IndexedRead;
pub use sparesults::QueryResultsFormat;
pub use spareval::CancellationToken;
pub(crate) use update::relabel;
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
    resource_members_from_answer(answering, graph, member_variable)
}

/// Check a saved definition without asking its remote servers or evaluating it.
///
/// # Errors
/// Rejects invalid syntax and queries that do not project the requested SELECT column.
pub fn check_member_query(text: &str, member_variable: &str) -> Result<(), QueryError> {
    let spargebra::Query::Select(spargebra::query::SelectQuery {
        expression: pattern,
        ..
    }) = answer::parse(text, None)?
    else {
        return Err(QueryError::Unsuitable(
            "saved-query membership requires SELECT".into(),
        ));
    };
    let mut present = false;
    pattern.on_in_scope_variable(|v| present |= v.as_str() == member_variable);
    if !present {
        return Err(QueryError::Unsuitable(format!(
            "SELECT has no member variable ?{member_variable}"
        )));
    }
    Ok(())
}

/// A host can resume a granted query and project the same SELECT column as a local query.
///
/// # Errors
/// Returns evaluation errors and rejects missing columns or non-IRI members.
pub fn resource_members_from_answer<S: RdfSource + ?Sized>(
    answering: Answering<'_>,
    graph: &S,
    member_variable: &str,
) -> Result<ResourceQueryMembers, QueryError> {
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
        let id = crate::model::ResourceNode::for_term(&iri).id();
        if graph.resource_graph().resource(id).is_some() {
            members.insert(id);
        } else {
            missing.insert(id);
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
