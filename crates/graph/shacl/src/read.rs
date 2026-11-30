// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use std::collections::HashSet;
use std::convert::Infallible;
use std::sync::Arc;

use mere::dataset::{IndexedDataset, View};
use oxrdf::{BlankNode, Graph, GraphName, Literal, NamedNode, NamedOrBlankNode, Term, Triple};
use prefixmap::{PrefixMap, PrefixMapError};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::query::{
    QueryRDF, QueryResultFormat, QuerySolution, QuerySolutions, VarName,
};
use rudof_rdf::rdf_core::{Any, Matcher, NeighsRDF, Rdf};
use spareval::{InternalQuad, QueryEvaluator, QueryResults, QueryableDataset};
use spargebra::{Query, SparqlParser};

use crate::GraphSelector;

#[derive(Debug)]
pub(crate) struct IndexedGraph {
    dataset: Arc<IndexedDataset>,
    view: View,
    graph: Option<GraphName>,
    shapes: Arc<Graph>,
    shapes_name: NamedNode,
    term_function: NamedNode,
}

impl IndexedGraph {
    pub(crate) fn new(
        dataset: Arc<IndexedDataset>,
        view: View,
        selector: GraphSelector,
        shapes: Arc<Graph>,
    ) -> Self {
        let graph = match selector {
            GraphSelector::Default => Some(GraphName::DefaultGraph),
            GraphSelector::Named(name) => Some(name.into()),
            GraphSelector::Union => None,
        };
        Self {
            dataset,
            view,
            graph,
            shapes,
            shapes_name: private_name(),
            term_function: private_name(),
        }
    }

    fn data_triples<'a>(
        &'a self,
        subject: Option<&NamedOrBlankNode>,
        predicate: Option<&NamedNode>,
        object: Option<&Term>,
    ) -> impl Iterator<Item = Triple> + use<'a> {
        let union = self.graph.is_none();
        let mut seen = HashSet::new();
        self.dataset
            .quads_matching(self.view, subject, predicate, object, self.graph.as_ref())
            .map(Triple::from)
            .filter(move |triple| !union || seen.insert(triple.clone()))
    }

    fn evaluate(&self, query: &Query) -> Result<QueryResults<'_>, String> {
        let evaluator =
            QueryEvaluator::new().with_custom_function(self.term_function.clone(), |args| {
                let [Term::Literal(value)] = args else {
                    return None;
                };
                value.value().parse::<Term>().ok()
            });
        // The adapter exposes the selected default and the supplied shapes graph.
        // The query's own FROM and FROM NAMED clauses further restrict that view.
        evaluator
            .prepare(query)
            .execute(self)
            .map_err(|error| error.to_string())
    }
}

fn private_name() -> NamedNode {
    NamedNode::new_unchecked(format!(
        "urn:mere:validation:{}",
        BlankNode::default().as_str()
    ))
}

impl<'a> QueryableDataset<'a> for &'a IndexedGraph {
    type InternalTerm = Term;
    type Error = Infallible;

    fn internal_quads_for_pattern(
        &self,
        subject: Option<&Term>,
        predicate: Option<&Term>,
        object: Option<&Term>,
        graph_name: Option<Option<&Term>>,
    ) -> impl Iterator<Item = Result<InternalQuad<Term>, Infallible>> + use<'a> {
        let read: &'a IndexedGraph = self;
        let empty = || -> Box<dyn Iterator<Item = _> + 'a> { Box::new(std::iter::empty()) };
        let s = subject.cloned().map(NamedOrBlankNode::try_from).transpose();
        let p = predicate.cloned().map(NamedNode::try_from).transpose();
        let (Ok(s), Ok(p)) = (s, p) else {
            return empty();
        };
        if graph_name == Some(None) {
            return Box::new(
                read.data_triples(s.as_ref(), p.as_ref(), object)
                    .map(|triple| {
                        Ok(InternalQuad {
                            subject: triple.subject.into(),
                            predicate: triple.predicate.into(),
                            object: triple.object,
                            graph_name: None,
                        })
                    }),
            ) as Box<dyn Iterator<Item = _> + 'a>;
        }
        let name = Term::from(read.shapes_name.clone());
        if graph_name.flatten().is_some_and(|g| g != &name) {
            return empty();
        }
        let object = object.cloned();
        let shapes = &read.shapes;
        let triples: Box<dyn Iterator<Item = _> + 'a> = if let Some(s) = &s {
            Box::new(shapes.triples_for_subject(s))
        } else if let Some(p) = &p {
            Box::new(shapes.triples_for_predicate(p))
        } else if let Some(o) = &object {
            Box::new(shapes.triples_for_object(o))
        } else {
            Box::new(shapes.iter())
        };
        Box::new(
            triples
                .filter(move |t| {
                    s.as_ref().is_none_or(|s| s.as_ref() == t.subject)
                        && p.as_ref().is_none_or(|p| p.as_ref() == t.predicate)
                        && object.as_ref().is_none_or(|o| o.as_ref() == t.object)
                })
                .map(move |t| {
                    Ok(InternalQuad {
                        subject: t.subject.into_owned().into(),
                        predicate: t.predicate.into_owned().into(),
                        object: t.object.into_owned(),
                        graph_name: Some(name.clone()),
                    })
                }),
        )
    }

    fn internal_named_graphs(&self) -> impl Iterator<Item = Result<Term, Infallible>> + use<'a> {
        std::iter::once(Ok(self.shapes_name.clone().into()))
    }
    fn contains_internal_graph_name(&self, graph_name: &Term) -> Result<bool, Infallible> {
        Ok(graph_name == &Term::from(self.shapes_name.clone()))
    }
    fn internalize_term(&self, term: Term) -> Result<Term, Infallible> {
        Ok(term)
    }
    fn externalize_term(&self, term: Term) -> Result<Term, Infallible> {
        Ok(term)
    }
}

impl Rdf for IndexedGraph {
    type Subject = NamedOrBlankNode;
    type IRI = NamedNode;
    type Term = Term;
    type BNode = BlankNode;
    type Literal = Literal;
    type Triple = Triple;
    type Err = String;

    fn qualify_iri(&self, iri: &NamedNode) -> String {
        iri.to_string()
    }

    fn qualify_subject(&self, subject: &NamedOrBlankNode) -> String {
        subject.to_string()
    }

    fn qualify_term(&self, term: &Term) -> String {
        term.to_string()
    }

    fn prefixmap(&self) -> Option<PrefixMap> {
        None
    }

    fn resolve_prefix_local(&self, prefix: &str, local: &str) -> Result<IriS, PrefixMapError> {
        PrefixMap::new().resolve_prefix_local(prefix, local)
    }
}

impl NeighsRDF for IndexedGraph {
    fn triples(&self) -> Result<impl Iterator<Item = Triple>, String> {
        self.triples_matching(&Any, &Any, &Any)
    }

    fn triples_matching<S, P, O>(
        &self,
        subject: &S,
        predicate: &P,
        object: &O,
    ) -> Result<impl Iterator<Item = Triple> + '_, String>
    where
        S: Matcher<NamedOrBlankNode>,
        P: Matcher<NamedNode>,
        O: Matcher<Term>,
    {
        Ok(self.data_triples(subject.value(), predicate.value(), object.value()))
    }
}

impl QueryRDF for IndexedGraph {
    fn query_shapes_graph(&self) -> Option<NamedNode> {
        Some(self.shapes_name.clone())
    }

    fn query_term_function(&self) -> Option<NamedNode> {
        Some(self.term_function.clone())
    }

    fn query_select(&self, query: &str) -> Result<QuerySolutions<Self>, String> {
        let query = SparqlParser::new()
            .parse_query(query)
            .map_err(|e| e.to_string())?;
        self.query_select_algebra(&query)
    }

    fn query_select_algebra(&self, query: &Query) -> Result<QuerySolutions<Self>, String> {
        let QueryResults::Solutions(solutions) = self.evaluate(query)? else {
            return Err("Expected a SPARQL SELECT result".into());
        };
        let names: Vec<VarName> = solutions
            .variables()
            .iter()
            .map(|var| var.as_str().to_owned().into())
            .collect();
        let mut rows = Vec::new();
        for solution in solutions {
            let solution = solution.map_err(|error| error.to_string())?;
            let values = solution.values().to_vec();
            rows.push(QuerySolution::new(names.clone(), values));
        }
        Ok(QuerySolutions::new(rows, PrefixMap::new()))
    }

    fn query_ask(&self, query: &str) -> Result<bool, String> {
        let query = SparqlParser::new()
            .parse_query(query)
            .map_err(|e| e.to_string())?;
        self.query_ask_algebra(&query)
    }

    fn query_ask_algebra(&self, query: &Query) -> Result<bool, String> {
        let QueryResults::Boolean(answer) = self.evaluate(query)? else {
            return Err("Expected a SPARQL ASK result".into());
        };
        Ok(answer)
    }

    fn query_construct(&self, _: &str, _: &QueryResultFormat) -> Result<String, String> {
        Err("SHACL validation does not evaluate SPARQL CONSTRUCT".into())
    }
}
