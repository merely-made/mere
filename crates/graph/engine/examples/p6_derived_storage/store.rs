// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::convert::Infallible;

use oxrdf::Term;
use quadstore::{Dictionary, Quad, QuadIndex, QuadMeta, TermId, View};
use spareval::{InternalQuad, QueryableDataset};

pub const ASSERTED: u8 = 1;
pub const HISTORY: u8 = 2;
pub const DERIVED: u8 = 4;

pub type LayerKey = ([u8; 32], u64);

#[derive(Clone, Copy, Default)]
pub struct Pattern {
    pub subject: Option<TermId>,
    pub predicate: Option<TermId>,
    pub object: Option<TermId>,
    pub graph: Option<Option<TermId>>,
}

impl Pattern {
    pub fn rows(self, index: &QuadIndex, view: View) -> impl Iterator<Item = (&Quad, &QuadMeta)> {
        index.pattern(self.subject, self.predicate, self.object, self.graph, view)
    }

    fn object_first(self) -> bool {
        // POSG and GPOS differ from Quad's order on the unbound positions
        // only when the predicate is set and both subject and object are free.
        self.subject.is_none() && self.predicate.is_some() && self.object.is_none()
    }
}

fn with_flags(flags: u8) -> QuadMeta {
    // Stand-in for a visibility field in the one-index candidate. This
    // fixture has no asserters. It does not change the quadstore row stride.
    QuadMeta {
        held: flags & (ASSERTED | DERIVED) != 0,
        asserter: TermId::from_u32(u32::from(flags)),
        statement: None,
    }
}

fn flags(meta: &QuadMeta) -> u8 {
    meta.asserter.expect("benchmark row has flags").as_u32() as u8
}

pub fn one_index(held: &[Quad], history: &[Quad], derived: &HashSet<Quad>) -> QuadIndex {
    let mut by_quad = HashMap::with_capacity(held.len() + history.len() + derived.len());
    for (quads, flag) in [(held, ASSERTED), (history, HISTORY)] {
        for &quad in quads {
            *by_quad.entry(quad).or_default() |= flag;
        }
    }
    for &quad in derived {
        *by_quad.entry(quad).or_default() |= DERIVED;
    }
    QuadIndex::build(
        by_quad
            .into_iter()
            .map(|(quad, flags)| (quad, with_flags(flags))),
    )
}

pub fn one_asserted(
    store: &QuadIndex,
    pattern: Pattern,
    view: View,
) -> impl Iterator<Item = &Quad> {
    let admitted = match view {
        View::Live => ASSERTED,
        View::History => ASSERTED | HISTORY,
    };
    pattern
        .rows(store, view)
        .filter_map(move |(quad, meta)| (flags(meta) & admitted != 0).then_some(quad))
}

pub struct TwoIndexes {
    pub asserted: QuadIndex,
    layers: HashMap<LayerKey, QuadIndex>,
}

impl TwoIndexes {
    pub fn build(key: LayerKey, held: &[Quad], history: &[Quad], derived: &HashSet<Quad>) -> Self {
        let asserted = QuadIndex::build(held.iter().map(|&quad| (quad, QuadMeta::HELD)).chain(
            history.iter().map(|&quad| {
                (
                    quad,
                    QuadMeta {
                        held: false,
                        ..QuadMeta::HELD
                    },
                )
            }),
        ));
        let derived = QuadIndex::build(derived.iter().map(|&quad| (quad, QuadMeta::HELD)));
        Self {
            asserted,
            layers: HashMap::from([(key, derived)]),
        }
    }

    pub fn open(&self, key: LayerKey) -> Option<Pair<'_>> {
        Some(Pair {
            asserted: &self.asserted,
            derived: self.layers.get(&key)?,
        })
    }
}

#[derive(Clone, Copy)]
pub struct Pair<'a> {
    pub asserted: &'a QuadIndex,
    pub derived: &'a QuadIndex,
}

pub trait LiveRead<'a>: Copy {
    fn rows(self, pattern: Pattern) -> impl Iterator<Item = &'a Quad>;
    fn graph_names(self) -> impl Iterator<Item = TermId>;
    fn contains_graph(self, graph: TermId) -> bool;
}

impl<'a> LiveRead<'a> for &'a QuadIndex {
    fn rows(self, pattern: Pattern) -> impl Iterator<Item = &'a Quad> {
        pattern.rows(self, View::Live).map(|(quad, _)| quad)
    }

    fn graph_names(self) -> impl Iterator<Item = TermId> {
        self.graph_names(View::Live)
    }

    fn contains_graph(self, graph: TermId) -> bool {
        self.contains_graph(graph, View::Live)
    }
}

impl<'a> LiveRead<'a> for Pair<'a> {
    fn rows(self, pattern: Pattern) -> impl Iterator<Item = &'a Quad> {
        let object_first = pattern.object_first();
        merge(
            self.asserted.rows(pattern),
            self.derived.rows(pattern),
            move |left, right| {
                if object_first {
                    (left.object, left.subject, left.graph).cmp(&(
                        right.object,
                        right.subject,
                        right.graph,
                    ))
                } else {
                    left.cmp(right)
                }
            },
        )
    }

    fn graph_names(self) -> impl Iterator<Item = TermId> {
        merge(
            self.asserted.graph_names(View::Live),
            self.derived.graph_names(View::Live),
            TermId::cmp,
        )
    }

    fn contains_graph(self, graph: TermId) -> bool {
        self.asserted.contains_graph(graph, View::Live)
            || self.derived.contains_graph(graph, View::Live)
    }
}

fn merge<T>(
    a: impl Iterator<Item = T>,
    b: impl Iterator<Item = T>,
    compare: impl Fn(&T, &T) -> Ordering,
) -> impl Iterator<Item = T> {
    let mut a = a.peekable();
    let mut b = b.peekable();
    std::iter::from_fn(move || match (a.peek(), b.peek()) {
        (Some(left), Some(right)) => match compare(left, right) {
            Ordering::Less => a.next(),
            Ordering::Greater => b.next(),
            Ordering::Equal => {
                b.next();
                a.next()
            },
        },
        (None, _) => b.next(),
        (_, None) => a.next(),
    })
}

// Both designs use the same dictionary and query adapter. Separate indexes
// must agree on these ids for a streaming union of their sorted ranges.
pub struct QueryRead<'a, S> {
    pub store: S,
    pub terms: &'a Dictionary<Term>,
    pub transient: RefCell<Dictionary<Term>>,
}

impl<'a, S: LiveRead<'a> + 'a> QueryableDataset<'a> for QueryRead<'a, S> {
    type InternalTerm = TermId;
    type Error = Infallible;

    fn internal_quads_for_pattern(
        &self,
        subject: Option<&TermId>,
        predicate: Option<&TermId>,
        object: Option<&TermId>,
        graph: Option<Option<&TermId>>,
    ) -> impl Iterator<Item = Result<InternalQuad<TermId>, Infallible>> + use<'a, S> {
        let pattern = Pattern {
            subject: subject.copied(),
            predicate: predicate.copied(),
            object: object.copied(),
            graph: graph.map(|name| name.copied()),
        };
        let named_only = graph.is_none();
        self.store
            .rows(pattern)
            .filter(move |quad| !named_only || !quad.graph.is_default_graph())
            .map(|quad| {
                Ok(InternalQuad {
                    subject: quad.subject,
                    predicate: quad.predicate,
                    object: quad.object,
                    graph_name: (!quad.graph.is_default_graph()).then_some(quad.graph),
                })
            })
    }

    fn internal_named_graphs(
        &self,
    ) -> impl Iterator<Item = Result<TermId, Infallible>> + use<'a, S> {
        self.store.graph_names().map(Ok)
    }

    fn contains_internal_graph_name(&self, graph: &TermId) -> Result<bool, Infallible> {
        Ok(self.store.contains_graph(*graph))
    }

    fn internalize_term(&self, term: Term) -> Result<TermId, Infallible> {
        if let Some(id) = self.terms.lookup(&term) {
            return Ok(id);
        }
        let base = u32::try_from(self.terms.len()).expect("dictionary length fits u32");
        let local = self.transient.borrow_mut().intern(term);
        let raw = base
            .checked_add(local.as_u32())
            .expect("transient ids fit u32");
        assert!(raw < u32::MAX, "transient id collides with default graph");
        Ok(TermId::from_u32(raw).expect("transient id is positive"))
    }

    fn externalize_term(&self, id: TermId) -> Result<Term, Infallible> {
        if let Some(term) = self.terms.get(id) {
            return Ok(term.clone());
        }
        let base = u32::try_from(self.terms.len()).expect("dictionary length fits u32");
        let local = TermId::from_u32(id.as_u32() - base).expect("transient id is positive");
        Ok(self.transient.borrow().resolve(local).clone())
    }
}
