use std::collections::HashSet;
use std::convert::Infallible;
use std::hash::BuildHasher;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use mere::dataset::{IndexedRead, Quad, TermId};
use oxrdf::{BlankNode, Graph, GraphName, Literal, NamedNode, NamedOrBlankNode, Term, Triple};
use prefixmap::{PrefixMap, PrefixMapError};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::query::{
    QueryRDF, QueryResultFormat, QuerySolution, QuerySolutions, VarName, add_zero_length_paths,
    prebind_terms,
};
use rudof_rdf::rdf_core::{Any, Matcher, NeighsRDF, RDFError, Rdf};
use spareval::{
    CancellationToken, InternalQuad, QueryEvaluationError, QueryEvaluator, QueryResults,
    QueryableDataset,
};
use spargebra::{Query, SparqlParser};

use crate::watch::{Ticks, Watch};
use crate::{Data, GraphSelector};

/// Register validation-local functions and the run clock. The shared
/// graph adapter does not need a dependency on either validation language.
pub trait QueryScope: std::fmt::Debug + Send + Sync {
    fn configure(&self, graph: &IndexedGraph, evaluator: QueryEvaluator) -> QueryEvaluator;
}

/// What rudof reads for one call. It sees less of the data once the validation is over.
#[derive(Debug)]
pub struct IndexedGraph {
    data: Data,
    graph: Option<GraphName>,
    /// The shapes graph under a name of its own, for the queries of SHACL 1.0.
    shapes: Option<(NamedNode, Arc<Graph>)>,
    watch: Arc<Watch>,
    given: Given,
    scope: Option<Arc<dyn QueryScope>>,
    active_shapes: bool,
}

/// The bytes of what rudof got, as it keeps much of it until the call ends.
#[derive(Debug, Default)]
struct Given {
    noted: AtomicUsize,
    /// Those that the watch does not know about yet.
    new: AtomicUsize,
}

const NOTED_AT_ONCE: usize = 1 << 16;

/// So many places of a table and their texts fit into the cache of a core.
const REGION: usize = 1 << 10;

impl IndexedGraph {
    pub fn new(
        dataset: IndexedRead,
        selector: &GraphSelector,
        shapes: Option<Arc<Graph>>,
        watch: Arc<Watch>,
    ) -> Self {
        let graph = match selector {
            GraphSelector::Default => Some(GraphName::DefaultGraph),
            GraphSelector::Named(name) => Some(name.clone().into()),
            GraphSelector::Union => None,
        };
        Self {
            data: Data::new(dataset, selector),
            graph,
            shapes: shapes.map(|graph| (private_name(), graph)),
            watch,
            given: Given::default(),
            scope: None,
            active_shapes: false,
        }
    }

    #[must_use]
    pub fn with_scope(mut self, scope: Arc<dyn QueryScope>) -> Self {
        self.scope = Some(scope);
        self
    }

    /// Functions read the current default or the one exposed shapes graph.
    /// A named graph never opens another graph of the underlying index.
    pub fn active(&self, name: &GraphName) -> Option<Self> {
        let active_shapes = match name {
            GraphName::DefaultGraph => self.active_shapes,
            GraphName::NamedNode(node) if self.shapes.as_ref().is_some_and(|(n, _)| n == node) => {
                true
            },
            _ => return None,
        };
        Some(Self {
            data: self.data.clone(),
            graph: self.graph.clone(),
            shapes: self.shapes.clone(),
            watch: self.watch.clone(),
            scope: self.scope.clone(),
            active_shapes,
            given: Given::default(),
        })
    }

    /// Whether to go on, after rudof got this much more.
    fn note(&self, bytes: usize) -> bool {
        let new = self.given.new.fetch_add(bytes, Relaxed);
        if new >= NOTED_AT_ONCE {
            let new = self.given.new.swap(0, Relaxed);
            self.given.noted.fetch_add(new, Relaxed);
            self.watch.hold(new);
            self.watch.look();
        }
        !self.watch.over()
    }

    fn data_triples<'a>(
        &'a self,
        subject: Option<&NamedOrBlankNode>,
        predicate: Option<&NamedNode>,
        object: Option<&Term>,
    ) -> impl Iterator<Item = Triple> + use<'a> {
        if self.active_shapes {
            return self.shape_triples(subject, predicate, object);
        }
        let union = self.graph.is_none();
        let mut seen = HashSet::new();
        self.watch.look();
        Box::new(
            self.data
                .read
                .quads_matching(subject, predicate, object, self.graph.as_ref())
                .map(Triple::from)
                .take_while(|triple| self.note(size(triple)))
                .filter(move |triple| !union || seen.insert(triple.clone())),
        )
    }

    fn shape_triples<'a>(
        &'a self,
        s: Option<&NamedOrBlankNode>,
        p: Option<&NamedNode>,
        o: Option<&Term>,
    ) -> Box<dyn Iterator<Item = Triple> + 'a> {
        let Some((_, shapes)) = &self.shapes else {
            return Box::new(std::iter::empty());
        };
        let (s, p, o) = (s.cloned(), p.cloned(), o.cloned());
        let triples: Box<dyn Iterator<Item = _> + 'a> = if let Some(s) = &s {
            Box::new(shapes.triples_for_subject(s))
        } else if let Some(p) = &p {
            Box::new(shapes.triples_for_predicate(p))
        } else if let Some(o) = &o {
            Box::new(shapes.triples_for_object(o))
        } else {
            Box::new(shapes.iter())
        };
        Box::new(
            triples
                .take_while(|triple| self.note(size(triple)))
                .filter(move |t| {
                    s.as_ref().is_none_or(|s| s == &t.subject)
                        && p.as_ref().is_none_or(|p| p == &t.predicate)
                        && o.as_ref().is_none_or(|o| o == &t.object)
                }),
        )
    }

    /// The terms in one place of the rows. The set has its size first: one that grows moves all it has, and does not
    /// ask whether to go on.
    fn terms(
        &self,
        [subject, predicate, object]: [Option<TermId>; 3],
        place: fn(&Quad) -> TermId,
    ) -> HashSet<Term> {
        let most = self.data.rows_at_most(subject, predicate, object);
        let memory = self.watch.memory().unwrap_or(usize::MAX);
        let mut found = HashSet::with_capacity(most.min(memory / size_of::<Term>()));
        self.watch.look();
        let rows = self.data.rows(subject, predicate, object);
        let nodes = rows.map(|row| place(&row));
        let places = found.capacity().next_power_of_two();
        if places <= REGION {
            self.give(nodes, &mut found);
            return found;
        }
        // Whoever goes through the set or drops it goes through its table. If the texts lie in memory in the same
        // order, that takes a fraction of the time.
        let mut regions = vec![Vec::new(); places / REGION];
        let mut ticks = Ticks::new(&self.watch);
        for node in nodes.take_while(|_| ticks.tick()) {
            let hash = found.hasher().hash_one(self.term(node)) as usize;
            regions[(hash & (places - 1)) / REGION].push(node);
        }
        self.give(regions.into_iter().flatten(), &mut found);
        found
    }

    fn give(&self, nodes: impl Iterator<Item = TermId>, found: &mut HashSet<Term>) {
        for node in nodes {
            let term = self.term(node);
            if !self.note(size_of::<Term>() + text(&term)) {
                break;
            }
            found.insert(term);
        }
    }

    fn term(&self, node: TermId) -> Term {
        let term = self.data.read.term(node);
        term.expect("a row has the numbers of terms")
    }

    fn evaluate(
        &self,
        query: &Query,
        functions: &[(NamedNode, Term)],
    ) -> Result<QueryResults<'_>, String> {
        let watch = self.watch.clone();
        let over = CancellationToken::with_check(move || watch.look());
        let mut evaluator = QueryEvaluator::new().with_cancellation_token(over);
        if let Some(memory) = self.watch.memory() {
            evaluator = evaluator.with_memory_limit(memory);
        }
        if let Some(scope) = &self.scope {
            evaluator = scope.configure(self, evaluator);
        }
        for (name, term) in functions {
            let value = term.clone();
            evaluator = evaluator.with_custom_function(name.clone(), move |args| {
                args.is_empty().then(|| value.clone().into())
            });
        }
        evaluator
            .prepare(query)
            .execute(self)
            .map_err(|error| self.failure(&error))
    }

    fn failure(&self, error: &QueryEvaluationError) -> String {
        if matches!(error, QueryEvaluationError::MemoryLimit) {
            self.watch.out_of_memory();
        }
        error.to_string()
    }

    fn select(
        &self,
        query: &Query,
        functions: &[(NamedNode, Term)],
    ) -> Result<QuerySolutions<Self>, String> {
        let QueryResults::Solutions(solutions) = self.evaluate(query, functions)? else {
            return Err("Expected a SPARQL SELECT result".into());
        };
        let names: Vec<VarName> = solutions
            .variables()
            .iter()
            .map(|var| var.as_str().to_owned().into())
            .collect();
        let mut rows = Vec::new();
        for solution in solutions {
            let solution = solution.map_err(|error| self.failure(&error))?;
            let values = solution.values().to_vec();
            rows.push(QuerySolution::new(names.clone(), values));
        }
        Ok(QuerySolutions::new(rows, PrefixMap::new()))
    }

    fn ask(&self, query: &Query, functions: &[(NamedNode, Term)]) -> Result<bool, String> {
        match self.evaluate(query, functions)? {
            QueryResults::Boolean(answer) => Ok(answer),
            _ => Err("Expected a SPARQL ASK result".into()),
        }
    }
}

impl Drop for IndexedGraph {
    fn drop(&mut self) {
        self.watch.give_back(*self.given.noted.get_mut());
    }
}

fn size(triple: &Triple) -> usize {
    let subject = match &triple.subject {
        NamedOrBlankNode::NamedNode(node) => node.as_str().len(),
        NamedOrBlankNode::BlankNode(node) => node.as_str().len(),
    };
    size_of::<Triple>() + subject + triple.predicate.as_str().len() + text(&triple.object)
}

/// The bytes of a term outside of it.
fn text(term: &Term) -> usize {
    match term {
        Term::NamedNode(node) => node.as_str().len(),
        Term::BlankNode(node) => node.as_str().len(),
        Term::Literal(literal) => literal.value().len(),
        Term::Triple(triple) => size(triple),
    }
}

type Prepared = (Query, Vec<(NamedNode, Term)>);

fn parse(query: &str, bindings: &[(&str, &Term)]) -> Result<Prepared, String> {
    let mut query = SparqlParser::new()
        .parse_query(query)
        .map_err(|error| error.to_string())?;
    add_zero_length_paths(&mut query);
    let functions = prebind_terms(&mut query, bindings).map_err(|error| error.to_string())?;
    Ok((query, functions))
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
        let Some((name, _)) = &read.shapes else {
            return empty();
        };
        let name = Term::from(name.clone());
        if graph_name.flatten().is_some_and(|g| g != &name) {
            return empty();
        }
        Box::new(
            read.shape_triples(s.as_ref(), p.as_ref(), object)
                .map(move |t| {
                    Ok(InternalQuad {
                        subject: t.subject.into(),
                        predicate: t.predicate.into(),
                        object: t.object,
                        graph_name: Some(name.clone()),
                    })
                }),
        )
    }

    fn internal_named_graphs(&self) -> impl Iterator<Item = Result<Term, Infallible>> + use<'a> {
        self.shapes.iter().map(|(name, _)| Ok(name.clone().into()))
    }
    fn contains_internal_graph_name(&self, graph_name: &Term) -> Result<bool, Infallible> {
        Ok(self
            .shapes
            .as_ref()
            .is_some_and(|(name, _)| graph_name == &Term::from(name.clone())))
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

    fn objects_for(
        &self,
        subject: &Term,
        predicate: &NamedNode,
    ) -> Result<HashSet<Term>, RDFError> {
        let s = Self::term_as_subject(subject)?;
        if self.active_shapes {
            return Ok(self
                .shape_triples(Some(&s), Some(predicate), None)
                .map(|t| t.object)
                .collect());
        }
        let read = &self.data.read;
        let pattern = [
            read.number(subject.clone()),
            read.number(predicate.clone()),
            None,
        ];
        let known = pattern[0].is_some() && pattern[1].is_some();
        Ok(match known {
            true => self.terms(pattern, |row| row.object),
            false => HashSet::new(),
        })
    }

    fn subjects_for(
        &self,
        predicate: &NamedNode,
        object: &Term,
    ) -> Result<HashSet<Term>, RDFError> {
        let read = &self.data.read;
        if self.active_shapes {
            return Ok(self
                .shape_triples(None, Some(predicate), Some(object))
                .map(|t| t.subject.into())
                .collect());
        }
        let pattern = [
            None,
            read.number(predicate.clone()),
            read.number(object.clone()),
        ];
        let known = pattern[1].is_some() && pattern[2].is_some();
        Ok(match known {
            true => self.terms(pattern, |row| row.subject),
            false => HashSet::new(),
        })
    }
}

impl QueryRDF for IndexedGraph {
    fn query_shapes_graph(&self) -> Option<NamedNode> {
        self.shapes.as_ref().map(|(name, _)| name.clone())
    }

    fn query_select(&self, query: &str) -> Result<QuerySolutions<Self>, String> {
        let (query, functions) = parse(query, &[])?;
        self.select(&query, &functions)
    }

    fn query_select_prebound(
        &self,
        query: &str,
        bindings: &[(&str, &Term)],
    ) -> Option<Result<QuerySolutions<Self>, String>> {
        Some(parse(query, bindings).and_then(|(q, functions)| self.select(&q, &functions)))
    }

    fn query_ask(&self, query: &str) -> Result<bool, String> {
        let (query, functions) = parse(query, &[])?;
        self.ask(&query, &functions)
    }

    fn query_ask_prebound(
        &self,
        query: &str,
        bindings: &[(&str, &Term)],
    ) -> Option<Result<bool, String>> {
        Some(parse(query, bindings).and_then(|(q, functions)| self.ask(&q, &functions)))
    }

    fn query_construct(&self, _: &str, _: &QueryResultFormat) -> Result<String, String> {
        Err("a check of shapes does not evaluate SPARQL CONSTRUCT".into())
    }
}
