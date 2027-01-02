use std::collections::{HashMap, HashSet};
use std::convert::Infallible;
use std::sync::Arc;

use oxrdf::{GraphName, NamedNode, NamedOrBlankNode, Term};
use quadstore::{Graphs, Quad, QuadIndex, QuadMeta, TermId, View};
use spareval::{ExpressionTerm, InternalQuad, Precision, QueryableDataset};

use super::indexed::{ExtraTerms, Statistics, graphs, internal};
use crate::dataset::{self, IndexedDataset, ReadView, external_quad, internal_quad};
use crate::session::ChangeSet;

const LIVE: ReadView = ReadView::Asserted(dataset::View::Live);

#[derive(Clone, Debug)]
pub(super) struct WorkingCopy {
    base: Arc<IndexedDataset>,
    terms: ExtraTerms,
    added: QuadIndex,
    removed: HashSet<Quad>,
    graphs: HashMap<TermId, bool>,
}

impl WorkingCopy {
    pub(super) fn new(base: Arc<IndexedDataset>) -> Self {
        Self {
            base,
            terms: ExtraTerms::default(),
            added: QuadIndex::default(),
            removed: HashSet::new(),
            graphs: HashMap::new(),
        }
    }

    pub(super) fn id(&self, term: impl Into<Term>) -> TermId {
        self.terms.id(&self.base, term)
    }

    pub(super) fn row(&self, quad: &oxrdf::Quad) -> Quad {
        internal_quad(quad, |term| Some(self.id(term))).expect("every term gets a number")
    }

    fn rows(
        &self,
        subject: Option<TermId>,
        predicate: Option<TermId>,
        object: Option<TermId>,
        graphs: Graphs,
    ) -> impl Iterator<Item = Quad> {
        self.base
            .pattern(subject, predicate, object, graphs, LIVE)
            .filter(|quad| !self.removed.contains(quad))
            .chain(
                self.added
                    .pattern(subject, predicate, object, graphs, View::Live)
                    .map(|(quad, _)| quad),
            )
    }

    fn in_base(&self, quad: &Quad) -> bool {
        self.base.contains_row(quad, LIVE)
    }

    pub(super) fn contains(&self, quad: &Quad) -> bool {
        self.added.contains(quad, &QuadMeta::HELD)
            || (self.in_base(quad) && !self.removed.contains(quad))
    }

    pub(super) fn changed(&self) -> usize {
        self.added.len() + self.removed.len()
    }

    pub(super) fn insert(&mut self, quads: impl IntoIterator<Item = Quad>) {
        let mut fresh = Vec::new();
        for quad in quads {
            if !quad.graph.is_default_graph() && !self.has_graph(quad.graph) {
                self.graphs.insert(quad.graph, true);
            }
            if !self.removed.remove(&quad) && !self.in_base(&quad) {
                fresh.push((quad, QuadMeta::HELD));
            }
        }
        self.added.apply(fresh, [], []);
    }

    pub(super) fn remove(&mut self, quads: impl IntoIterator<Item = Quad>) {
        let mut gone = Vec::new();
        for quad in quads {
            if self.in_base(&quad) {
                self.removed.insert(quad);
            } else {
                gone.push((quad, QuadMeta::HELD));
            }
        }
        self.added.apply([], [], gone);
    }

    pub(super) fn graph_rows(&self, graph: Option<TermId>) -> impl Iterator<Item = Quad> {
        self.rows(
            None,
            None,
            None,
            Graphs::One(graph.unwrap_or(TermId::DEFAULT_GRAPH)),
        )
    }

    pub(super) fn clear(&mut self, graph: Option<TermId>) {
        let graph = Graphs::One(graph.unwrap_or(TermId::DEFAULT_GRAPH));
        let rows: Vec<Quad> = self.rows(None, None, None, graph).collect();
        self.remove(rows);
    }

    pub(super) fn has_graph(&self, graph: TermId) -> bool {
        self.graphs
            .get(&graph)
            .copied()
            .unwrap_or_else(|| self.base.contains_graph(graph, LIVE))
    }

    pub(super) fn create_graph(&mut self, graph: TermId) {
        self.graphs.insert(graph, true);
    }

    pub(super) fn drop_graph(&mut self, graph: TermId) {
        self.clear(Some(graph));
        self.graphs.insert(graph, false);
    }

    pub(super) fn graph_names(&self) -> impl Iterator<Item = TermId> {
        self.base
            .graph_names(LIVE)
            .filter(|graph| self.graphs.get(graph) != Some(&false))
            .chain(self.changed_graphs(true))
    }

    fn changed_graphs(&self, exists: bool) -> impl Iterator<Item = TermId> {
        self.graphs
            .iter()
            .filter(move |&(&graph, &now)| {
                now == exists && self.base.contains_graph(graph, LIVE) != exists
            })
            .map(|(&graph, _)| graph)
    }

    pub(super) fn changes(&self) -> ChangeSet {
        let external = |quad: &Quad| external_quad(quad, |id| self.terms.term(&self.base, id));
        let names = |exists| {
            let mut graphs: Vec<NamedOrBlankNode> = self
                .changed_graphs(exists)
                .map(|id| {
                    NamedOrBlankNode::try_from(self.terms.term(&self.base, id))
                        .expect("graph names are IRIs or blank nodes")
                })
                .collect();
            graphs.sort_by_cached_key(ToString::to_string);
            graphs
        };
        let mut withdrawn: Vec<&Quad> = self.removed.iter().collect();
        withdrawn.sort_unstable();
        ChangeSet {
            asserted: self
                .added
                .pattern(None, None, None, Graphs::All, View::Live)
                .map(|(quad, _)| external(&quad))
                .collect(),
            withdrawn: withdrawn.into_iter().map(external).collect(),
            graphs_created: names(true),
            graphs_dropped: names(false),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct WorkingRead<'a>(pub(super) &'a WorkingCopy);

impl WorkingRead<'_> {
    fn statistics(&self) -> Statistics<'_> {
        Statistics {
            base: &self.0.base,
            overlay: Some((&self.0.terms, &self.0.added)),
        }
    }
}

impl<'a> QueryableDataset<'a> for WorkingRead<'a> {
    type InternalTerm = TermId;
    type Error = Infallible;

    fn internal_quads_for_pattern(
        &self,
        subject: Option<&TermId>,
        predicate: Option<&TermId>,
        object: Option<&TermId>,
        graph_name: Option<Option<&TermId>>,
    ) -> impl Iterator<Item = Result<InternalQuad<TermId>, Infallible>> + use<'a> {
        let copy: &'a WorkingCopy = self.0;
        copy.rows(
            subject.copied(),
            predicate.copied(),
            object.copied(),
            graphs(graph_name),
        )
        .map(|quad| Ok(internal(&quad)))
    }

    /// It still counts what the update has removed.
    fn quad_count(
        &self,
        subject: Option<&Term>,
        predicate: Option<&NamedNode>,
        object: Option<&Term>,
        graph_name: Option<&GraphName>,
    ) -> Precision<u64> {
        self.statistics()
            .estimate(subject, predicate, object, graph_name, |e| e.rows)
    }
    fn distinct_subject_count(
        &self,
        predicate: Option<&NamedNode>,
        graph_name: Option<&GraphName>,
    ) -> Precision<u64> {
        self.statistics()
            .estimate(None, predicate, None, graph_name, |e| e.subjects.different)
    }
    fn distinct_object_count(
        &self,
        predicate: Option<&NamedNode>,
        graph_name: Option<&GraphName>,
    ) -> Precision<u64> {
        self.statistics()
            .estimate(None, predicate, None, graph_name, |e| e.objects.different)
    }
    fn named_graph_count(&self) -> Precision<u64> {
        self.statistics().named_graph_count()
    }

    fn distinct_predicate_count(&self, graph_name: Option<&GraphName>) -> Precision<u64> {
        self.statistics()
            .estimate(None, None, None, graph_name, |e| e.predicates.different)
    }

    fn internal_named_graphs(&self) -> impl Iterator<Item = Result<TermId, Infallible>> + use<'a> {
        let copy: &'a WorkingCopy = self.0;
        copy.graph_names().map(Ok)
    }

    fn contains_internal_graph_name(&self, graph_name: &TermId) -> Result<bool, Infallible> {
        Ok(self.0.has_graph(*graph_name))
    }

    fn internalize_term(&self, term: Term) -> Result<TermId, Infallible> {
        Ok(self.0.id(term.clone()))
    }

    fn externalize_term(&self, term: TermId) -> Result<Term, Infallible> {
        Ok(self.0.terms.term(&self.0.base, term))
    }

    fn externalize_expression_term(&self, term: TermId) -> Result<ExpressionTerm, Infallible> {
        Ok(self.0.terms.value(&self.0.base, term))
    }
}
