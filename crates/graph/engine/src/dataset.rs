// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! The held dataset (no SPARQL evaluator needed; `query` reads it through `spareval`): `oxrdf` terms interned into a dense-id dictionary
//! and their quads in a `quadstore::QuadIndex` (indexed dataset brief
//! D1 to D5). Built once per revision and read until the graph's change
//! counters move, or brought forward by [`IndexedDataset::refresh`] (quad index
//! plan P4); who holds it is the consumer's (quad index plan D3).

use std::collections::HashMap;
use std::sync::Arc;

use crate::projection::{ProjectionSource, SourceQuads};
use crate::{ProjectionKey, RdfSource};
use muniment::journal::Seq;
use oxrdf::{GraphName, NamedNode, NamedOrBlankNode, Term};
pub use quadstore::View;
use quadstore::{Dictionary, Quad, QuadIndex, QuadMeta, TermId};

mod derived;
mod refresh;
pub use derived::{Derivation, DerivedError, DerivedFact, DerivedKey, DerivedSupport, DerivedView};
pub use refresh::Refresh;

const WITHDRAWN: QuadMeta = QuadMeta {
    held: false,
    asserter: None,
    statement: None,
};

/// A stored row: the quad's ids and whether it is held.
pub(crate) type Row = (Quad, bool);

/// An indexed, dictionary-encoded RDF dataset with asserted rows and an
/// optional, revision-bound derived materialization.
#[derive(Clone, Debug)]
pub struct IndexedDataset {
    pub(crate) terms: Dictionary<Term>,
    pub(crate) index: QuadIndex,
    /// The graph's counters and input keys at build or last refresh; `None`
    /// for a dataset not built from a graph.
    key: Option<ProjectionKey>,
    bound: Option<derived::BoundRevision>,
    derived: Option<derived::Materialization>,
    /// What each source contributed, when the graph's projection splits.
    parts: Option<Parts>,
    /// Empty graph blocks supplied by declaration-aware dataset readers.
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

/// An immutable indexed read that can be retained by a graph consumer.
/// A combined read checks the requested materialization before sharing the index.
#[derive(Clone, Debug)]
pub struct IndexedRead {
    dataset: Arc<IndexedDataset>,
    view: ReadView,
}

impl IndexedRead {
    /// Read asserted rows in the selected live or history view.
    pub fn asserted(dataset: impl Into<Arc<IndexedDataset>>, view: View) -> Self {
        Self {
            dataset: dataset.into(),
            view: ReadView::Asserted(view),
        }
    }

    /// Read held assertions and inferred facts for this rule digest and journal cursor.
    ///
    /// # Errors
    /// Returns the same refusal as [`IndexedDataset::derived_view`] if that materialization is unavailable.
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

    /// Indexed pattern read. `None` is a wildcard for that position.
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

/// The per-source record a refresh diffs against.
#[derive(Clone, Debug, Default)]
struct Parts {
    sources: HashMap<ProjectionSource, Contribution>,
    /// Rows more than one source emits, with how many; any other stored row
    /// has exactly one.
    shared: HashMap<Row, u32>,
    /// The resource graph's version, which moves on any resource change.
    resources_version: u64,
}

/// One source's rows, sorted and distinct, and the id of the IRI it is named by.
#[derive(Clone, Debug)]
struct Contribution {
    subject: Option<TermId>,
    rows: Box<[Row]>,
}

fn intern(terms: &mut Dictionary<Term>, quad: oxrdf::Quad) -> Quad {
    let graph = match quad.graph_name {
        GraphName::DefaultGraph => TermId::DEFAULT_GRAPH,
        GraphName::NamedNode(name) => terms.intern(name.into()),
        GraphName::BlankNode(name) => terms.intern(name.into()),
    };
    Quad {
        subject: terms.intern(quad.subject.into()),
        predicate: terms.intern(quad.predicate.into()),
        object: terms.intern(quad.object),
        graph,
    }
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
    /// Index any quads; the flag is whether the row is held (`false` rows are
    /// read only by [`View::History`]).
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

    /// Index the supplied projection at its caller-verified journal cursor.
    /// Each independently constructed index has its own derivation identity.
    pub fn from_quads_at(
        quads: impl IntoIterator<Item = (oxrdf::Quad, bool)>,
        cursor: Seq,
    ) -> Self {
        Self {
            bound: Some(derived::BoundRevision::new(cursor)),
            ..Self::from_quads(quads)
        }
    }

    /// Index the graph's projection: the held quads, and the withdrawn
    /// assertions' reifiers in the reserved history graph as withdrawn rows.
    /// A graph whose projection splits by source is indexed source by
    /// source, so [`refresh`](Self::refresh) can re-project one alone.
    ///
    /// # Panics
    ///
    /// If more than `u32::MAX` sources emit one row.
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

    /// Index a graph projection at the caller's journal cursor. The cursor
    /// binds any derived materialization to that revision of this graph.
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

    /// Whether `graph` is the graph, at the counters and input keys, this
    /// dataset was built or last refreshed at.
    /// Always `false` for a dataset built by [`IndexedDataset::from_quads`].
    pub fn is_current<S: RdfSource + ?Sized>(&self, graph: &S) -> bool {
        self.key == Some(graph.projection_key())
    }

    /// Every quad `view` admits, as `oxrdf` quads: the default graph's rows
    /// and the named graphs', each once, in no promised order. The read needs
    /// no SPARQL evaluator; `query`'s [`IndexedRead`](crate::query::IndexedRead)
    /// reads the same rows by pattern.
    ///
    /// # Panics
    ///
    /// Never for a dataset built here: every row was interned from an
    /// `oxrdf::Quad`, so its subject, predicate and graph are well-formed.
    pub fn quads(&self, view: View) -> impl Iterator<Item = oxrdf::Quad> + '_ {
        self.read_quads(ReadView::Asserted(view))
    }

    /// Read quads matching the supplied terms through the index. `None` is a
    /// wildcard; `Some(GraphName::DefaultGraph)` selects the default graph.
    /// Terms absent from the dictionary match nothing. Results have no promised order.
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

    fn externalize_quad(&self, quad: &Quad) -> oxrdf::Quad {
        let term = |id| self.terms.resolve(id).clone();
        let graph_name = if quad.graph.is_default_graph() {
            GraphName::DefaultGraph
        } else {
            match NamedOrBlankNode::try_from(term(quad.graph))
                .expect("graph names are IRIs or blank nodes")
            {
                NamedOrBlankNode::NamedNode(name) => GraphName::NamedNode(name),
                NamedOrBlankNode::BlankNode(name) => GraphName::BlankNode(name),
            }
        };
        oxrdf::Quad::new(
            NamedOrBlankNode::try_from(term(quad.subject))
                .expect("subjects are IRIs or blank nodes"),
            NamedNode::try_from(term(quad.predicate)).expect("predicates are IRIs"),
            term(quad.object),
            graph_name,
        )
    }

    /// Stored rows (distinct quad and held flag), including derived-only rows.
    pub fn len(&self) -> usize {
        self.index.len()
    }

    /// Whether the dataset holds no rows.
    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }

    /// The number of distinct terms interned. A refresh only adds terms, so
    /// this can count terms no row uses any more until the next rebuild.
    pub fn term_count(&self) -> usize {
        self.terms.len()
    }

    /// Bytes held by the quad index (the dictionary's terms are not counted).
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
