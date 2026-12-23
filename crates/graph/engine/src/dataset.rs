use std::collections::HashMap;
use std::sync::Arc;

use crate::projection::{ProjectionSource, SourceQuads};
use crate::{ProjectionKey, RdfSource};
use muniment::journal::Seq;
use oxrdf::{GraphName, NamedNode, NamedOrBlankNode, Term};
pub use quadstore::View;
use quadstore::{Dictionary, Quad, QuadIndex, QuadMeta, TermId};

mod derived;
mod promotion;
mod refresh;
pub use derived::{
    Derivation, DerivedError, DerivedFact, DerivedKey, DerivedSupport, DerivedView, Routes,
};
#[cfg(feature = "query")]
pub(crate) use derived::{Earlier, Evidence};
pub use promotion::PromotionError;
pub use refresh::Refresh;

const WITHDRAWN: QuadMeta = QuadMeta {
    held: false,
    asserter: None,
    statement: None,
};

pub(crate) type Row = (Quad, bool);

#[derive(Clone, Debug)]
pub struct IndexedDataset {
    pub(crate) terms: Dictionary<Term>,
    pub(crate) index: QuadIndex,
    key: Option<ProjectionKey>,
    bound: Option<derived::BoundRevision>,
    derived: Option<derived::Materialization>,
    parts: Option<Parts>,
    declared_empty: Vec<TermId>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ReadView {
    Asserted(View),
    Combined,
}

impl ReadView {
    fn index_view(self) -> View {
        match self {
            Self::Asserted(view) => view,
            Self::Combined => View::Live,
        }
    }
}

#[derive(Clone, Debug)]
pub struct IndexedRead {
    dataset: Arc<IndexedDataset>,
    view: ReadView,
}

impl IndexedRead {
    pub fn asserted(dataset: impl Into<Arc<IndexedDataset>>, view: View) -> Self {
        Self {
            dataset: dataset.into(),
            view: ReadView::Asserted(view),
        }
    }

    pub fn with_derived(
        dataset: impl Into<Arc<IndexedDataset>>,
        key: &DerivedKey,
    ) -> Result<Self, DerivedError> {
        let dataset = dataset.into();
        dataset.derived_view(key)?;
        Ok(Self {
            dataset,
            view: ReadView::Combined,
        })
    }

    pub fn quads_matching<'a>(
        &'a self,
        subject: Option<&NamedOrBlankNode>,
        predicate: Option<&NamedNode>,
        object: Option<&Term>,
        graph: Option<&GraphName>,
    ) -> impl Iterator<Item = oxrdf::Quad> + use<'a> {
        self.dataset
            .read_matching(self.view, subject, predicate, object, graph)
    }
}

#[derive(Clone, Debug, Default)]
struct Parts {
    sources: HashMap<ProjectionSource, Contribution>,
    shared: HashMap<Row, u32>,
    resources_version: u64,
}

#[derive(Clone, Debug)]
struct Contribution {
    subject: Option<TermId>,
    rows: Box<[Row]>,
}

pub(crate) fn internal_quad(quad: oxrdf::Quad, mut id: impl FnMut(Term) -> TermId) -> Quad {
    let graph = match quad.graph_name {
        GraphName::DefaultGraph => TermId::DEFAULT_GRAPH,
        GraphName::NamedNode(name) => id(name.into()),
        GraphName::BlankNode(name) => id(name.into()),
    };
    Quad {
        subject: id(quad.subject.into()),
        predicate: id(quad.predicate.into()),
        object: id(quad.object),
        graph,
    }
}

pub(crate) fn external_quad(quad: &Quad, term: impl Fn(TermId) -> Term) -> oxrdf::Quad {
    let node = |id| {
        NamedOrBlankNode::try_from(term(id))
            .expect("subjects and graph names are IRIs or blank nodes")
    };
    let graph_name = if quad.graph.is_default_graph() {
        GraphName::DefaultGraph
    } else {
        match node(quad.graph) {
            NamedOrBlankNode::NamedNode(name) => GraphName::NamedNode(name),
            NamedOrBlankNode::BlankNode(name) => GraphName::BlankNode(name),
        }
    };
    oxrdf::Quad::new(
        node(quad.subject),
        NamedNode::try_from(term(quad.predicate)).expect("predicates are IRIs"),
        term(quad.object),
        graph_name,
    )
}

fn intern(terms: &mut Dictionary<Term>, quad: oxrdf::Quad) -> Quad {
    internal_quad(quad, |term| terms.intern(term))
}

fn meta(held: bool) -> QuadMeta {
    if held { QuadMeta::HELD } else { WITHDRAWN }
}

fn subject_term(subject: &str) -> Option<Term> {
    NamedNode::new(subject).ok().map(Term::from)
}

impl Contribution {
    fn new(terms: &mut Dictionary<Term>, quads: SourceQuads) -> Self {
        let subject = quads
            .subject
            .as_deref()
            .and_then(subject_term)
            .map(|term| terms.intern(term));
        let mut rows: Vec<Row> = Vec::with_capacity(quads.held.len() + quads.withdrawn.len());
        for quad in quads.held {
            rows.push((intern(terms, quad), true));
        }
        for quad in quads.withdrawn {
            rows.push((intern(terms, quad), false));
        }
        rows.sort_unstable();
        rows.dedup();
        Self {
            subject,
            rows: rows.into_boxed_slice(),
        }
    }
}

impl IndexedDataset {
    pub fn from_quads(quads: impl IntoIterator<Item = (oxrdf::Quad, bool)>) -> Self {
        let mut terms = Dictionary::new();
        let rows: Vec<(Quad, QuadMeta)> = quads
            .into_iter()
            .map(|(quad, held)| (intern(&mut terms, quad), meta(held)))
            .collect();
        Self {
            terms,
            index: QuadIndex::build(rows),
            key: None,
            bound: None,
            derived: None,
            parts: None,
            declared_empty: Vec::new(),
        }
    }

    pub fn from_quads_at(
        quads: impl IntoIterator<Item = (oxrdf::Quad, bool)>,
        cursor: Seq,
    ) -> Self {
        Self {
            bound: Some(derived::BoundRevision::new(cursor)),
            ..Self::from_quads(quads)
        }
    }

    pub fn for_graph<S: RdfSource + ?Sized>(graph: &S) -> Self {
        let key = Some(graph.projection_key());
        let Some(sources) = graph.sources() else {
            let held = graph.held_quads().map(|quad| (quad, true));
            let withdrawn = graph
                .withdrawn_reifier_quads()
                .into_iter()
                .map(|quad| (quad, false));
            return Self {
                key,
                ..Self::from_quads(held.chain(withdrawn))
            };
        };
        let mut terms = Dictionary::new();
        let mut parts = Parts {
            sources: HashMap::with_capacity(sources.len()),
            shared: HashMap::new(),
            resources_version: graph.resource_graph().version(),
        };
        let mut all: Vec<Row> = Vec::new();
        for source in sources {
            if let Some(quads) = graph.source_quads(source) {
                let contribution = Contribution::new(&mut terms, quads);
                all.extend_from_slice(&contribution.rows);
                parts.sources.insert(source, contribution);
            }
        }
        all.sort_unstable();
        for run in all.chunk_by(|a, b| a == b).filter(|run| run.len() > 1) {
            let count = u32::try_from(run.len()).expect("sources fit u32");
            parts.shared.insert(run[0], count);
        }
        Self::from_parts(terms, all, key, parts)
    }

    pub fn for_graph_at<S: RdfSource + ?Sized>(graph: &S, cursor: Seq) -> Self {
        Self {
            bound: Some(derived::BoundRevision::new(cursor)),
            ..Self::for_graph(graph)
        }
    }

    fn from_parts(
        terms: Dictionary<Term>,
        rows: Vec<Row>,
        key: Option<ProjectionKey>,
        parts: Parts,
    ) -> Self {
        let index = QuadIndex::build(rows.into_iter().map(|(quad, held)| (quad, meta(held))));
        Self {
            terms,
            index,
            key,
            bound: None,
            derived: None,
            parts: Some(parts),
            declared_empty: Vec::new(),
        }
    }

    pub fn is_current<S: RdfSource + ?Sized>(&self, graph: &S) -> bool {
        self.key == Some(graph.projection_key())
    }

    pub fn quads(&self, view: View) -> impl Iterator<Item = oxrdf::Quad> + '_ {
        self.read_quads(ReadView::Asserted(view))
    }

    pub fn quads_matching<'a>(
        &'a self,
        view: View,
        subject: Option<&NamedOrBlankNode>,
        predicate: Option<&NamedNode>,
        object: Option<&Term>,
        graph: Option<&GraphName>,
    ) -> impl Iterator<Item = oxrdf::Quad> + use<'a> {
        self.read_matching(ReadView::Asserted(view), subject, predicate, object, graph)
    }

    fn read_quads(&self, view: ReadView) -> impl Iterator<Item = oxrdf::Quad> + '_ {
        self.pattern(None, None, None, None, view)
            .map(|quad| self.externalize_quad(quad))
    }

    fn read_matching<'a>(
        &'a self,
        view: ReadView,
        subject: Option<&NamedOrBlankNode>,
        predicate: Option<&NamedNode>,
        object: Option<&Term>,
        graph: Option<&GraphName>,
    ) -> impl Iterator<Item = oxrdf::Quad> + use<'a> {
        let s = subject.map(|v| self.terms.lookup(&Term::from(v.clone())));
        let p = predicate.map(|v| self.terms.lookup(&Term::from(v.clone())));
        let o = object.map(|v| self.terms.lookup(v));
        let g = graph.map(|v| match v {
            GraphName::DefaultGraph => Some(None),
            GraphName::NamedNode(v) => self.terms.lookup(&Term::from(v.clone())).map(Some),
            GraphName::BlankNode(v) => self.terms.lookup(&Term::from(v.clone())).map(Some),
        });
        let missing = s.is_some_and(|v| v.is_none())
            || p.is_some_and(|v| v.is_none())
            || o.is_some_and(|v| v.is_none())
            || g.is_some_and(|v| v.is_none());
        let rows = (!missing)
            .then(|| self.pattern(s.flatten(), p.flatten(), o.flatten(), g.flatten(), view))
            .into_iter()
            .flatten();
        rows.map(|quad| self.externalize_quad(quad))
    }

    pub(crate) fn pattern(
        &self,
        subject: Option<TermId>,
        predicate: Option<TermId>,
        object: Option<TermId>,
        graph: Option<Option<TermId>>,
        view: ReadView,
    ) -> impl Iterator<Item = &Quad> {
        self.index
            .pattern(subject, predicate, object, graph, view.index_view())
            .filter_map(move |(quad, meta)| {
                let visible = match view {
                    ReadView::Combined => true,
                    ReadView::Asserted(view) => {
                        !meta.held
                            || self.derived.as_ref().is_none_or(|layer| {
                                layer.asserted(quad).unwrap_or(true)
                                    || (view == View::History
                                        && self.index.contains(quad, &WITHDRAWN))
                            })
                    },
                };
                visible.then_some(quad)
            })
    }

    pub(crate) fn declare_empty(&mut self, graph: &GraphName) {
        let term = match graph {
            GraphName::DefaultGraph => return,
            GraphName::BlankNode(n) => Term::from(n.clone()),
            GraphName::NamedNode(n) => Term::from(n.clone()),
        };
        self.declared_empty.push(self.terms.intern(term));
    }

    #[cfg(feature = "query")]
    pub(crate) fn graph_names(&self, view: ReadView) -> impl Iterator<Item = TermId> {
        self.index
            .graph_names(view.index_view())
            .filter(move |&graph| self.graph_has_visible_quad(graph, view))
            .chain(self.declared_empty.iter().copied())
    }

    #[cfg(feature = "query")]
    pub(crate) fn contains_graph(&self, graph: TermId, view: ReadView) -> bool {
        self.declared_empty.contains(&graph)
            || self.index.contains_graph(graph, view.index_view())
                && self.graph_has_visible_quad(graph, view)
    }

    #[cfg(feature = "query")]
    fn graph_has_visible_quad(&self, graph: TermId, view: ReadView) -> bool {
        self.derived.is_none()
            || matches!(view, ReadView::Combined)
            || self
                .pattern(None, None, None, Some(Some(graph)), view)
                .next()
                .is_some()
    }

    #[cfg(feature = "query")]
    pub(crate) fn contains_row(&self, quad: &Quad, view: ReadView) -> bool {
        let graph = (!quad.graph.is_default_graph()).then_some(quad.graph);
        self.pattern(
            Some(quad.subject),
            Some(quad.predicate),
            Some(quad.object),
            Some(graph),
            view,
        )
        .next()
        .is_some()
    }

    fn externalize_quad(&self, quad: &Quad) -> oxrdf::Quad {
        external_quad(quad, |id| self.terms.resolve(id).clone())
    }

    pub fn len(&self) -> usize {
        self.index.len()
    }

    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }

    pub fn term_count(&self) -> usize {
        self.terms.len()
    }

    pub fn memory_bytes(&self) -> usize {
        self.index.memory_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxrdf::{BlankNode, Literal};

    fn node(local: &str) -> NamedNode {
        NamedNode::new(format!("http://e/{local}")).unwrap()
    }

    #[test]
    fn quads_round_trip_every_graph_kind_and_honour_the_view() {
        let p = node("p");
        let default = oxrdf::Quad::new(
            node("a"),
            p.clone(),
            Literal::from("x"),
            GraphName::DefaultGraph,
        );
        let named = oxrdf::Quad::new(node("a"), p.clone(), node("b"), node("g"));
        let blank = oxrdf::Quad::new(
            BlankNode::new("n1").unwrap(),
            p.clone(),
            node("b"),
            BlankNode::new("g2").unwrap(),
        );
        let gone = oxrdf::Quad::new(node("z"), p, node("b"), GraphName::DefaultGraph);
        let ds = IndexedDataset::from_quads([
            (default.clone(), true),
            (named.clone(), true),
            (blank.clone(), true),
            (gone.clone(), false),
        ]);

        let live: std::collections::HashSet<_> = ds.quads(View::Live).collect();
        assert_eq!(
            live,
            std::collections::HashSet::from([default.clone(), named.clone(), blank.clone()])
        );
        let history: std::collections::HashSet<_> = ds.quads(View::History).collect();
        assert_eq!(
            history,
            std::collections::HashSet::from([default, named, blank, gone])
        );
        assert_eq!(ds.quads(View::History).count(), ds.len());
    }
    #[test]
    fn indexed_patterns_equal_filtered_quads() {
        use std::collections::HashSet;
        let s = NamedOrBlankNode::from(node("a"));
        let p = node("p");
        let o = Term::from(node("b"));
        let g = GraphName::from(node("g"));
        let ds = IndexedDataset::from_quads([
            (
                oxrdf::Quad::new(s.clone(), p.clone(), o.clone(), g.clone()),
                true,
            ),
            (
                oxrdf::Quad::new(s.clone(), p.clone(), o.clone(), GraphName::DefaultGraph),
                false,
            ),
            (
                oxrdf::Quad::new(node("other"), p.clone(), o.clone(), g.clone()),
                true,
            ),
            (
                oxrdf::Quad::new(s.clone(), node("other-p"), o.clone(), g.clone()),
                true,
            ),
        ]);
        for view in [View::Live, View::History] {
            for mask in 0..16 {
                let subject = (mask & 1 != 0).then_some(&s);
                let predicate = (mask & 2 != 0).then_some(&p);
                let object = (mask & 4 != 0).then_some(&o);
                let graph = (mask & 8 != 0).then_some(&g);
                let expected: HashSet<_> = ds
                    .quads(view)
                    .filter(|q| {
                        subject.is_none_or(|v| &q.subject == v)
                            && predicate.is_none_or(|v| &q.predicate == v)
                            && object.is_none_or(|v| &q.object == v)
                            && graph.is_none_or(|v| &q.graph_name == v)
                    })
                    .collect();
                let actual: HashSet<_> = ds
                    .quads_matching(view, subject, predicate, object, graph)
                    .collect();
                assert_eq!(actual, expected, "pattern {mask}");
            }
            let missing = NamedOrBlankNode::from(node("missing"));
            assert_eq!(
                ds.quads_matching(view, Some(&missing), None, None, None)
                    .count(),
                0
            );
            let missing_p = node("missing");
            let missing_o = Term::from(node("missing"));
            let missing_g = GraphName::from(node("missing"));
            assert_eq!(
                ds.quads_matching(view, None, Some(&missing_p), None, None)
                    .count(),
                0
            );
            assert_eq!(
                ds.quads_matching(view, None, None, Some(&missing_o), None)
                    .count(),
                0
            );
            assert_eq!(
                ds.quads_matching(view, None, None, None, Some(&missing_g))
                    .count(),
                0
            );
            let default = GraphName::DefaultGraph;
            assert_eq!(
                ds.quads_matching(view, None, None, None, Some(&default))
                    .count(),
                ds.quads(view).filter(|q| q.graph_name == default).count()
            );
        }
    }
}
