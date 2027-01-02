//! What one thread of the quick check does with a node and a shape.

use std::sync::atomic::Ordering::Relaxed;

use mere::dataset::TermId;
use mere_shapes::circles::{Check, Circles};
use mere_shapes::{Loaded, Remembered, Ticks};
use rudof_rdf::rdf_core::term::Object;
use shacl::ir::ShapeLabelIdx;

use super::shapes::{Classes, Shape};
use super::{Quick, Verdict};

pub(crate) struct Worker<'a> {
    pub(super) quick: &'a Quick<'a>,
    pub(super) ticks: Ticks<'a>,
    loaded: Loaded,
    remembered: Remembered<Verdict>,
    circles: Circles<'a, Verdict>,
    buffers: Vec<Vec<TermId>>,
    pub(super) text: String,
}

impl<'a> Check<'a> for Worker<'a> {
    type Verdict = Verdict;

    fn circles(&mut self) -> &mut Circles<'a, Verdict> {
        &mut self.circles
    }

    fn evaluate(&mut self, shape: usize, node: TermId) -> Verdict {
        let shape = &self.quick.shapes[shape];
        let Some(verdict) = self.own(shape, node) else {
            return Verdict::Clean;
        };
        if shape.path.is_some() || self.is_over(verdict) {
            return verdict;
        }
        verdict.min(self.properties(shape, &[node]))
    }
}

impl<'a> Worker<'a> {
    pub(crate) fn new(quick: &'a Quick<'a>) -> Self {
        Self {
            quick,
            ticks: Ticks::new(quick.watch),
            loaded: Loaded::default(),
            remembered: Remembered::new(quick.shapes.len(), quick.data.read.term_count()),
            circles: Circles::new(&quick.settled),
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
            let loaded = shape.wide && self.loaded.load(self.quick.data, node);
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
                self.loaded.unload();
            }
        }
        left
    }

    /// Whether a node conforms to a shape. `None` if only rudof can say so, or if it has to say why.
    pub(crate) fn answer(&mut self, node: &Object, shape: ShapeLabelIdx) -> Option<bool> {
        let quick = self.quick;
        let shape = *quick.places.get(&shape)?;
        if quick.malformed || quick.shapes[shape].unknown || quick.at_once(shape) {
            return None;
        }
        let node = quick.data.object(node)?;
        let verdict = self.settled(|it| it.nested(shape, node));
        // A negative verdict cannot supply the nested findings. Nor does
        // conformance at a permitted severity mean there was no result.
        (verdict == Verdict::Clean).then_some(true)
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

    fn known(&mut self, shape: usize, node: TermId) -> Verdict {
        let known = self.circles.known(shape, node);
        known.unwrap_or(Verdict::Fails)
    }

    /// Whether nothing else can change a verdict. Without an answer yet, it is good to find all that is wanted.
    fn is_over(&self, verdict: Verdict) -> bool {
        verdict == Verdict::Fails && !self.circles.wants_more()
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
        if shape.properties.is_empty() {
            return verdict;
        }
        for &value in values {
            if !self.ticks.tick() {
                return Verdict::Fails;
            }
            let loaded = shape.wide && self.loaded.load(self.quick.data, value);
            for &property in &shape.properties {
                verdict = verdict.min(self.verdict(property, value));
                if self.is_over(verdict) {
                    break;
                }
            }
            if loaded {
                self.loaded.unload();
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
            if !self.ticks.tick() || !test(self, one) {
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
        if let Some(verdict) = self.remembered.get(shape, node) {
            return verdict;
        }
        let before = self.circles.asked();
        let verdict = self.evaluate(shape, node);
        if self.circles.asked() == before {
            self.remembered.set(shape, node, verdict);
        }
        verdict
    }

    pub(super) fn all_conform(&mut self, shapes: &[usize], node: TermId) -> bool {
        self.every(shapes, |it, shape| it.conforms(shape, node))
    }

    /// Adds what a node has for a property, or what has the node for it.
    pub(super) fn step(
        &mut self,
        node: TermId,
        predicate: TermId,
        inverse: bool,
        found: &mut Vec<TermId>,
    ) {
        if let Some(rows) = self.loaded.rows(node)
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
