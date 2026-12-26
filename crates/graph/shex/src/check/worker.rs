//! What one thread does with a node and a shape.

use std::collections::HashMap;

use mere::dataset::TermId;
use mere_shapes::circles::{self, Circles};
use mere_shapes::{Loaded, Remembered, Ticks, once};

use super::extended::Step;
use super::shapes::{Arcs, Constraint, Form, Property, Shape};
use super::slow::Slow;
use super::{Check, Verdict};
use crate::ValidationError;

/// Its checks answer `None` if they first have to know more about pairs that lead back to themselves, and only then ask
/// for some.
pub(crate) struct Worker<'a> {
    pub(super) check: &'a Check<'a>,
    pub(super) ticks: Ticks<'a>,
    loaded: Loaded,
    remembered: Remembered<bool>,
    pub(super) circles: Circles<'a, Verdict>,
    buffers: Vec<Vec<TermId>>,
    text: String,
    pub(super) slow: Option<Slow>,
    /// What rudof could not read.
    pub(crate) error: Option<ValidationError>,
}

impl<'a> circles::Check<'a> for Worker<'a> {
    type Verdict = Verdict;

    fn circles(&mut self) -> &mut Circles<'a, Verdict> {
        &mut self.circles
    }

    fn evaluate(&mut self, shape: usize, node: TermId) -> Verdict {
        match self.own_or_child(shape, node) {
            Some(conforms) if conforms == self.check.schema.odd[shape] => Verdict::Refuted,
            _ => Verdict::Assumed,
        }
    }
}

impl<'a> Worker<'a> {
    pub(crate) fn new(check: &'a Check<'a>) -> Self {
        Self {
            check,
            ticks: Ticks::new(check.watch),
            loaded: Loaded::default(),
            remembered: Remembered::new(check.shapes.len(), check.data.read.term_count()),
            circles: Circles::new(&check.settled),
            buffers: Vec::new(),
            text: String::new(),
            slow: None,
            error: None,
        }
    }

    /// Whether a node conforms to a shape, or to one that extends it.
    pub(crate) fn conforms(&mut self, shape: usize, node: TermId) -> Option<bool> {
        let check = self.check;
        let Shape {
            cut,
            form,
            children,
            ..
        } = &check.shapes[shape];
        if *cut {
            let verdict = self.circles.known(shape, node)?;
            return Some((verdict == Verdict::Assumed) != check.schema.odd[shape]);
        }
        if children.is_empty() && matches!(form, Form::Any | Form::Never | Form::Value(_)) {
            return self.own_or_child(shape, node);
        }
        if let Some(known) = self.remembered.get(shape, node) {
            return Some(known);
        }
        let before = self.circles.asked();
        let conforms = self.own_or_child(shape, node)?;
        if self.circles.asked() == before {
            self.remembered.set(shape, node, conforms);
        }
        Some(conforms)
    }

    fn own_or_child(&mut self, at: usize, node: TermId) -> Option<bool> {
        let check = self.check;
        let shape = &check.shapes[at];
        let loaded =
            shape.wide && self.loaded.rows(node).is_none() && self.loaded.load(check.data, node);
        let conforms = match (&shape.form, shape.children.as_slice()) {
            (Form::Unknown, _) => self.ask(at, node).map(|it| it.is_ok()),
            (_, []) => match shape.is_abstract {
                true => Some(false),
                false => self.own(at, node),
            },
            (_, children) => {
                let own = (!shape.is_abstract).then_some(None);
                let ways = own.into_iter().chain(children.iter().map(Some));
                self.decide(ways, true, |it, way| match way {
                    Some(child) => it.all_conform(child, node),
                    None => it.own(at, node),
                })
            },
        };
        if loaded {
            self.loaded.unload();
        }
        conforms
    }

    /// Whether a node conforms to a shape itself.
    pub(super) fn own(&mut self, at: usize, node: TermId) -> Option<bool> {
        match &self.check.shapes[at].form {
            Form::Any => Some(true),
            Form::Never => Some(false),
            Form::All(parts) => self.all_conform(parts, node),
            Form::Some(parts) => self.decide(parts, true, |it, &part| it.conforms(part, node)),
            Form::Not(part) => self.conforms(*part, node).map(|conforms| !conforms),
            Form::Same(part) => self.conforms(*part, node),
            Form::Value(rules) => {
                let data = self.check.data;
                let text = &mut self.text;
                Some(rules.iter().all(|rule| rule.holds(data, node, text)))
            },
            Form::Arcs(arcs) => self.arcs(arcs, node),
            Form::Extended(ways) => self.decide(ways, true, |it, way| {
                it.decide(way.steps(), false, |it, step| it.holds(step, node))
            }),
            Form::Unknown => self.ask(at, node).map(|it| it.is_ok()),
        }
    }

    pub(super) fn all_conform(&mut self, shapes: &[usize], node: TermId) -> Option<bool> {
        self.decide(shapes, false, |it, &shape| it.conforms(shape, node))
    }

    pub(super) fn holds(&mut self, step: Step<'a>, node: TermId) -> Option<bool> {
        match step {
            Step::Part(arcs) => self.arcs(arcs, node),
            Step::Beside(shape) => self.conforms(shape, node),
        }
    }

    /// The answer of the first part whose answer is `deciding`, or else the other one.
    pub(super) fn decide<T>(
        &mut self,
        parts: impl IntoIterator<Item = T>,
        deciding: bool,
        mut test: impl FnMut(&mut Self, T) -> Option<bool>,
    ) -> Option<bool> {
        let start = self.circles.asked();
        let mut unknown = false;
        for part in parts {
            let before = self.circles.asked();
            match test(self, part) {
                Some(answer) if answer == deciding => {
                    self.circles.forget(start, before);
                    return Some(answer);
                },
                Some(_) => {},
                // Where one is enough, the first ones often make the others needless.
                None if unknown && deciding => self.circles.want_no_more(before),
                None => unknown = true,
            }
        }
        (!unknown).then_some(!deciding)
    }

    fn arcs(&mut self, arcs: &'a Arcs<'a>, node: TermId) -> Option<bool> {
        if let Some(named) = &arcs.closed
            && self.has_others(named, node)
        {
            return Some(false);
        }
        let mut values = self.buffer();
        let mut ends = Vec::with_capacity(arcs.properties.len());
        for property in &arcs.properties {
            self.values(property, node, &mut values);
            ends.push(values.len());
        }
        let answer = self.fit(arcs, &values, &ends);
        self.give_back(values);
        answer
    }

    /// Whether a node has predicates that are not among these.
    fn has_others(&mut self, named: &[TermId], node: TermId) -> bool {
        let mut last = None;
        let mut is_other = |predicate: TermId| {
            let again = last.replace(predicate) == Some(predicate);
            !again && named.binary_search(&predicate).is_err()
        };
        if let Some(rows) = self.loaded.rows(node) {
            return rows.iter().any(|row| is_other(row.0));
        }
        let rows = self.check.data.rows(Some(node), None, None);
        let ticks = &mut self.ticks;
        let mut rows = rows.take_while(|_| ticks.tick());
        rows.any(|row| is_other(row.predicate))
    }

    /// Whether the values of the properties fit, which end at these places.
    fn fit(&mut self, arcs: &'a Arcs<'a>, values: &[TermId], ends: &[usize]) -> Option<bool> {
        let starts = [0].iter().chain(ends);
        let mut numbers: Vec<_> = starts.zip(ends).map(|(start, end)| end - start).collect();
        if arcs.plain && !arcs.counts.fit(&numbers) {
            return Some(false);
        }
        let of = |at: usize| &values[at.checked_sub(1).map_or(0, |before| ends[before])..ends[at]];
        // Rules cost less than references.
        for (at, property) in arcs.properties.iter().enumerate() {
            let constraints = &arcs.constraints[property.constraints.clone()];
            if constraints.iter().any(|it| it.rules.is_empty()) || property.extra {
                continue;
            }
            for &value in of(at) {
                if !self.ticks.tick() || !constraints.iter().any(|it| self.keeps(it, value)) {
                    return Some(false);
                }
            }
        }
        if arcs.plain && arcs.constraints.iter().all(|it| it.references.is_empty()) {
            return Some(true);
        }

        numbers.clear();
        numbers.resize(arcs.constraints.len(), 0);
        let mut several: HashMap<Vec<usize>, usize> = HashMap::new();
        let mut fitting = Vec::new();
        let mut unknown = false;
        let start = self.circles.asked();
        for (at, property) in arcs.properties.iter().enumerate() {
            for &value in of(at) {
                if !self.ticks.tick() {
                    return Some(false);
                }
                let before = self.circles.asked();
                let known = self.fitting(arcs, property, value, &mut fitting);
                match fitting.as_slice() {
                    _ if !known => unknown = true,
                    [] if property.extra => {},
                    [] => {
                        self.circles.forget(start, before);
                        return Some(false);
                    },
                    [one] => numbers[*one] += 1,
                    more => *several.entry(more.to_vec()).or_default() += 1,
                }
            }
        }
        if unknown {
            return None;
        }
        if several.is_empty() {
            return Some(arcs.counts.fit(&numbers));
        }
        let component = |at: &usize| arcs.constraints[*at].component;
        let single = numbers.iter().enumerate();
        let single = single.map(|(at, &number)| (vec![component(&at)], number));
        let several = several.iter();
        let several = several.map(|(all, &number)| (all.iter().map(component).collect(), number));
        let watch = self.check.watch;
        Some(arcs.table.fits(single.chain(several), || watch.look()))
    }

    /// Finds the constraints that a value fits. Says whether that is known by now.
    pub(super) fn fitting(
        &mut self,
        arcs: &'a Arcs<'a>,
        property: &Property<'_>,
        value: TermId,
        fitting: &mut Vec<usize>,
    ) -> bool {
        fitting.clear();
        let mut known = true;
        for at in property.constraints.clone() {
            let constraint = &arcs.constraints[at];
            let fits = match self.keeps(constraint, value) {
                true => self.all_conform(&constraint.references, value),
                false => Some(false),
            };
            match fits {
                Some(true) => fitting.push(at),
                Some(false) => {},
                None => known = false,
            }
        }
        known
    }

    fn keeps(&mut self, constraint: &Constraint<'_>, value: TermId) -> bool {
        let data = self.check.data;
        let mut rules = constraint.rules.iter();
        rules.all(|rule| rule.holds(data, value, &mut self.text))
    }

    pub(super) fn buffer(&mut self) -> Vec<TermId> {
        self.buffers.pop().unwrap_or_default()
    }

    pub(super) fn give_back(&mut self, mut buffer: Vec<TermId>) {
        buffer.clear();
        self.buffers.push(buffer);
    }

    /// Adds what a node has for a property, each value once.
    pub(super) fn values(
        &mut self,
        property: &Property<'_>,
        node: TermId,
        values: &mut Vec<TermId>,
    ) {
        let Some(predicate) = property.predicate else {
            return;
        };
        let direct = property.name.is_direct();
        if let Some(rows) = self.loaded.rows(node)
            && direct
        {
            let first = rows.partition_point(|row| row.0 < predicate);
            let rows = rows[first..].iter().take_while(|row| row.0 == predicate);
            values.extend(rows.map(|row| row.1));
            return;
        }
        let (subject, object) = match direct {
            true => (Some(node), None),
            false => (None, Some(node)),
        };
        let start = values.len();
        let data = self.check.data;
        for row in data.rows(subject, Some(predicate), object) {
            if !self.ticks.tick() {
                break;
            }
            values.push(if direct { row.object } else { row.subject });
        }
        if data.repeats() {
            let mut own = self.buffer();
            own.extend(values.drain(start..));
            once(&mut own, data.read.term_count(), self.check.watch);
            values.append(&mut own);
            self.give_back(own);
        }
    }
}
