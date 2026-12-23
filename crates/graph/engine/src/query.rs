use crate::RdfSource;
use crate::dataset::DerivedView;
use crate::model::CoverageNote;
use oxrdf::Term;
use spareval::{QueryEvaluator, QueryResults, QueryableDataset};
use spargebra::SparqlParser;

#[path = "query/indexed.rs"]
mod indexed;
#[path = "query/update.rs"]
mod update;
#[path = "query/working.rs"]
mod working;

pub use crate::dataset::{IndexedDataset, View};
pub use indexed::IndexedRead;
pub use spareval::CancellationToken;
pub use update::{
    LoadRequest, PausedUpdate, UpdateError, UpdateOptions, UpdateStep, sparql_update_on,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueryRows {
    pub variables: Vec<String>,
    pub rows: Vec<Vec<Option<String>>>,
    pub coverage: CoverageNote,
}

pub fn sparql<S: RdfSource + ?Sized>(graph: &S, query: &str) -> Result<QueryRows, String> {
    let dataset = IndexedDataset::for_graph(graph);
    sparql_on(&dataset, query, View::Live, graph.coverage_note())
}

pub fn sparql_with_history<S: RdfSource + ?Sized>(
    graph: &S,
    query: &str,
) -> Result<QueryRows, String> {
    let dataset = IndexedDataset::for_graph(graph);
    sparql_on(&dataset, query, View::History, graph.coverage_note())
}

pub fn sparql_on(
    dataset: &IndexedDataset,
    query: &str,
    view: View,
    coverage: CoverageNote,
) -> Result<QueryRows, String> {
    query_rows(evaluate(dataset.read(view), query)?, coverage)
}

pub fn sparql_derived_on(
    view: DerivedView<'_>,
    query: &str,
    coverage: CoverageNote,
) -> Result<QueryRows, String> {
    query_rows(evaluate(view.read(), query)?, coverage)
}

fn evaluate<'a>(
    dataset: impl QueryableDataset<'a>,
    query: &str,
) -> Result<QueryResults<'a>, String> {
    let query = SparqlParser::new()
        .parse_query(query)
        .map_err(|e| e.to_string())?;
    QueryEvaluator::new()
        .prepare(&query)
        .execute(dataset)
        .map_err(|e| e.to_string())
}

fn query_rows(results: QueryResults<'_>, coverage: CoverageNote) -> Result<QueryRows, String> {
    match results {
        QueryResults::Solutions(solutions) => {
            let variables: Vec<String> = solutions
                .variables()
                .iter()
                .map(|v| v.as_str().to_string())
                .collect();
            let mut rows = Vec::new();
            for solution in solutions {
                let solution = solution.map_err(|e| e.to_string())?;
                let row = variables
                    .iter()
                    .map(|var| solution.get(var.as_str()).map(term_to_string))
                    .collect();
                rows.push(row);
            }
            Ok(QueryRows {
                variables,
                rows,
                coverage,
            })
        },
        QueryResults::Boolean(value) => Ok(QueryRows {
            variables: vec!["result".to_string()],
            rows: vec![vec![Some(value.to_string())]],
            coverage,
        }),
        QueryResults::Graph(_) => {
            Err("CONSTRUCT / DESCRIBE results are not supported in this cut".to_string())
        },
    }
}

pub fn sparql_materialized<S: RdfSource + ?Sized>(
    graph: &S,
    query: &str,
) -> Result<QueryRows, String> {
    let dataset: oxrdf::Dataset = crate::dataset_quads(graph).into_iter().collect();
    query_rows(evaluate(&dataset, query)?, graph.coverage_note())
}

fn term_to_string(term: &Term) -> String {
    match term {
        Term::NamedNode(n) => n.as_str().to_string(),
        Term::Literal(l) => l.value().to_string(),
        Term::BlankNode(b) => format!("_:{}", b.as_str()),
        Term::Triple(triple) => triple.to_string(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceQueryMembers {
    pub members: Vec<uuid::Uuid>,
    pub missing_resources: Vec<uuid::Uuid>,
    pub coverage: CoverageNote,
}

pub fn sparql_resource_members<S: RdfSource + ?Sized>(
    graph: &S,
    query: &str,
    member_variable: &str,
) -> Result<ResourceQueryMembers, String> {
    let dataset = IndexedDataset::for_graph(graph);
    sparql_resource_members_on(&dataset, graph, query, member_variable)
}

pub fn sparql_resource_members_on<S: RdfSource + ?Sized>(
    dataset: &IndexedDataset,
    graph: &S,
    query: &str,
    member_variable: &str,
) -> Result<ResourceQueryMembers, String> {
    let results = evaluate(dataset.read(View::Live), query)?;
    let QueryResults::Solutions(solutions) = results else {
        return Err("saved-query membership requires SELECT".into());
    };
    if !solutions
        .variables()
        .iter()
        .any(|v| v.as_str() == member_variable)
    {
        return Err(format!("SELECT has no member variable ?{member_variable}"));
    }
    let identities: std::collections::HashMap<_, _> = graph
        .resource_graph()
        .resource_nodes()
        .map(|r| (r.canonical_iri(), r.id()))
        .collect();
    let mut members = std::collections::BTreeSet::new();
    let mut missing = std::collections::BTreeSet::new();
    for solution in solutions {
        let solution = solution.map_err(|e| e.to_string())?;
        let Some(term) = solution.get(member_variable) else {
            continue;
        };
        let Term::NamedNode(iri) = term else {
            return Err(format!(
                "?{member_variable} must contain Resource IRIs, not literals or blank nodes"
            ));
        };
        if let Some(id) = identities.get(iri.as_str()) {
            members.insert(*id);
        } else {
            missing.insert(crate::model::ResourceNode::for_term(iri.as_str()).id());
        }
    }
    let missing_resources: Vec<_> = missing.into_iter().collect();
    Ok(ResourceQueryMembers {
        members: members.into_iter().collect(),
        coverage: graph.coverage_for_resource_refs(&missing_resources),
        missing_resources,
    })
}
