//! What one thread of the quick check does with a node and a shape.

use std::sync::atomic::Ordering::Relaxed;

use mere::dataset::TermId;
use rudof_rdf::rdf_core::term::Object;
use shacl::ir::ShapeLabelIdx;

use super::circles::Circles;
use super::shapes::{Classes, Shape};
use super::{Quick, Verdict};
use crate::watch::Ticks;

/// The most rows of a node that are read at once. One with more is asked for each property.
const ROWS: usize = 256;
/// How many verdicts a thread remembers for a shape.
const REMEMBERED: usize = 1 << 12;

pub(crate) struct Worker<'a> {
    pub(super) quick: &'a Quick<'a>,
    pub(super) ticks: Ticks<'a>,
    /// What the nodes that are being checked say, each as its properties and values in order.
    loaded: Vec<(TermId, Vec<(TermId, TermId)>)>,
    /// The last verdicts for a shape, each in the place that its node has.
    remembered: Vec<Vec<Option<(TermId, Verdict)>>>,
    pub(super) circles: Circles,
    buffers: Vec<Vec<TermId>>,
    pub(super) text: String,
}

impl Drop for Worker<'_> {
    fn drop(&mut self) {
        self.quick.watch.give_back(self.circles.bytes());
    }
}

impl<'a> Worker<'a> {
    pub(crate) fn new(quick: &'a Quick<'a>) -> Self {
        Self {
            quick,
            ticks: Ticks::new(quick.watch),
            loaded: Vec::new(),
            remembered: vec![Vec::new(); quick.shapes.len()],
            circles: Circles::default(),
            buffers: Vec::new(),
            text: String::new(),
        }
    }

    pub(super) fn buffer(&mut self) -> Vec<TermId> {
        self.buffers.pop().unwrap_or_default()
    }

    pub(super) fn give_back(&mut self, mut buffer: Vec<TermId>) {
        buffer.clear();
        self.buffers.push(buffer);
    }

    /// The nodes of these that rudof has to check: first those for the whole shape, and then those for each of
    /// its property shapes alone.
    pub(crate) fn left(&mut self, shape: usize, nodes: &[TermId]) -> Vec<(usize, Vec<TermId>)> {
        let at = shape;
        let shape = &self.quick.shapes[shape];
        let parts = [at].into_iter().chain(shape.separate().iter().copied());
        let mut left: Vec<_> = parts.map(|part| (part, Vec::new())).collect();
        for &node in nodes {
            if !self.ticks.tick() {
                break;
            }
            let loaded = shape.wide && self.load(node);
            let own = match shape.own_unknown {
                true => Some(Verdict::Fails),
                false => self.settled(|it| it.own(shape, node)),
            };
            if own.is_some_and(|verdict| verdict != Verdict::Clean) {
                left[0].1.push(node);
            } else if own.is_some() {
                for (property, nodes) in &mut left[1..] {
                    let unknown = self.quick.shapes[*property].unknown;
                    if unknown || self.settled(|it| it.verdict(*property, node)) != Verdict::Clean {
                        nodes.push(node);
                    }
                }
            }
            if loaded {
                self.unload();
            }
        }
        left
    }

    /// Whether a node conforms to a shape. `None` if only rudof can say so, or if it has to say why.
    pub(crate) fn answer(
        &mut self,
        node: &Object,
        shape: ShapeLabelIdx,
        why: bool,
    ) -> Option<bool> {
        let quick = self.quick;
        let shape = *quick.places.get(&shape)?;
        if quick.malformed || quick.shapes[shape].unknown {
            return None;
        }
        let node = quick.data.object(node)?;
        let verdict = self.settled(|it| it.nested(shape, node));
        let enough = verdict == Verdict::Clean || !why;
        enough.then_some(verdict != Verdict::Fails)
    }

    /// Everything but the property shapes that can be checked alone. `None` if the shape leaves the node alone.
    fn own(&mut self, shape: &'a Shape, node: TermId) -> Option<Verdict> {
        if !self.all_conform(&shape.conditions, node) {
            return None;
        }
        let values = match &shape.path {
            Some(path) => self.values(path, node),
            None => {
                let mut values = self.buffer();
                values.push(node);
                values
            },
        };
        let mut verdict = self.constraints(shape, node, &values);
        if shape.path.is_some() && !self.is_over(verdict) {
            verdict = verdict.min(self.properties(shape, &values));
        }
        self.give_back(values);
        Some(verdict)
    }

    /// For a shape whose results count, and not only whether the node conforms.
    fn verdict(&mut self, shape: usize, node: TermId) -> Verdict {
        match self.quick.shapes[shape].cut {
            true => self.known(shape, node),
            false => self.evaluate(shape, node),
        }
    }

    pub(super) fn evaluate(&mut self, shape: usize, node: TermId) -> Verdict {
        let shape = &self.quick.shapes[shape];
        let Some(verdict) = self.own(shape, node) else {
            return Verdict::Clean;
        };
        if shape.path.is_some() || self.is_over(verdict) {
            return verdict;
        }
        verdict.min(self.properties(shape, &[node]))
    }

    /// Whether nothing else can change a verdict. Without an answer yet, it is good to find all that is wanted.
    fn is_over(&self, verdict: Verdict) -> bool {
        verdict == Verdict::Fails && self.circles.wanted.is_empty()
    }

    fn constraints(&mut self, shape: &'a Shape, node: TermId, values: &[TermId]) -> Verdict {
        let mut verdict = Verdict::Clean;
        for constraint in &shape.constraints {
            if !self.holds(&constraint.rule, node, values) {
                let broken = match constraint.counts {
                    true => Verdict::Fails,
                    false => Verdict::Noted,
                };
                verdict = verdict.min(broken);
                if self.is_over(verdict) {
                    break;
                }
            }
        }
        verdict
    }

    fn properties(&mut self, shape: &'a Shape, values: &[TermId]) -> Verdict {
        let mut verdict = Verdict::Clean;
        for &value in values {
            let loaded = shape.wide && self.load(value);
            for &property in &shape.properties {
                verdict = verdict.min(self.verdict(property, value));
                if self.is_over(verdict) {
                    break;
                }
            }
            if loaded {
                self.unload();
            }
            if self.is_over(verdict) {
                break;
            }
        }
        verdict
    }

    /// Whether something is so for all of these.
    pub(super) fn every<T: Copy>(
        &mut self,
        all: &[T],
        mut test: impl FnMut(&mut Self, T) -> bool,
    ) -> bool {
        let mut verdict = Verdict::Clean;
        for &one in all {
            if !test(self, one) {
                verdict = Verdict::Fails;
            }
            if self.is_over(verdict) {
                break;
            }
        }
        verdict == Verdict::Clean
    }

    pub(super) fn conforms(&mut self, shape: usize, node: TermId) -> bool {
        self.nested(shape, node) != Verdict::Fails
    }

    fn nested(&mut self, shape: usize, node: TermId) -> Verdict {
        match self.quick.shapes[shape].cut {
            true => self.known(shape, node),
            false => self.remember(shape, node),
        }
    }

    fn remember(&mut self, shape: usize, node: TermId) -> Verdict {
        if self.remembered[shape].is_empty() {
            let terms = self.quick.data.read.term_count();
            let places = terms.next_power_of_two().min(REMEMBERED);
            self.remembered[shape] = vec![None; places];
        }
        let place = node.as_u32() as usize % self.remembered[shape].len();
        if let Some((of, verdict)) = self.remembered[shape][place]
            && of == node
        {
            return verdict;
        }
        let waiting = |it: &Self| (it.circles.wanted.len(), it.circles.read.len());
        let before = waiting(self);
        let verdict = self.evaluate(shape, node);
        if waiting(self) == before {
            self.remembered[shape][place] = Some((node, verdict));
        }
        verdict
    }

    pub(super) fn all_conform(&mut self, shapes: &[usize], node: TermId) -> bool {
        self.every(shapes, |it, shape| it.conforms(shape, node))
    }

    /// Reads all rows of a node, if there are not too many.
    fn load(&mut self, node: TermId) -> bool {
        let rows = self.quick.data.rows(Some(node), None, None);
        let rows = rows.map(|row| (row.predicate, row.object));
        let mut rows: Vec<_> = rows.take(ROWS + 1).collect();
        if rows.len() > ROWS {
            return false;
        }
        rows.sort_unstable();
        self.loaded.push((node, rows));
        true
    }

    fn unload(&mut self) {
        self.loaded.pop();
    }

    /// Adds what a node has for a property, or what has the node for it.
    pub(super) fn step(
        &mut self,
        node: TermId,
        predicate: TermId,
        inverse: bool,
        found: &mut Vec<TermId>,
    ) {
        if let Some((of, rows)) = self.loaded.last()
            && *of == node
            && !inverse
        {
            let first = rows.partition_point(|row| row.0 < predicate);
            let rows = rows[first..].iter().take_while(|row| row.0 == predicate);
            found.extend(rows.map(|row| row.1));
            return;
        }
        let quick = self.quick;
        let (subject, object) = match inverse {
            true => (None, Some(node)),
            false => (Some(node), None),
        };
        for row in quick.data.rows(subject, Some(predicate), object) {
            if !self.ticks.tick() {
                break;
            }
            found.push(if inverse { row.subject } else { row.object });
        }
    }

    pub(super) fn is_instance(&mut self, node: TermId, classes: &Classes) -> bool {
        let quick = self.quick;
        let Some(a) = quick.data.names.a else {
            return false;
        };
        let instances = classes.instances.get().or_else(|| {
            // To ask for one costs about as much as to walk past this many instances.
            let asked = classes.asked.fetch_add(1, Relaxed);
            let often = asked >= classes.instances_at_most / 64;
            often.then(|| classes.instances.get_or_init(|| quick.bits(&classes.all)))
        });
        if let Some(bits) = instances {
            let at = node.as_u32() as usize;
            return bits[at / 64] >> (at % 64) & 1 == 1;
        }
        let mut types = quick.data.rows(Some(node), Some(a), None);
        types.any(|row| classes.all.binary_search(&row.object).is_ok())
    }
}
