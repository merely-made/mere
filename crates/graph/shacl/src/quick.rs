//! A check over the numbers of the packed index that finds out fast that a node conforms. rudof only gets the nodes
//! that perhaps do not, so the report is the one that it would give for all of them.

use std::collections::HashMap;

use mere::dataset::TermId;
use mere_shapes::circles::{self, Settled};
use mere_shapes::{Ticks, Watch, once};
use oxrdf::Term;
use rudof_rdf::rdf_core::term::Object;
use shacl::ir::{IRSchema, IRShape, IRTarget, ShapeLabelIdx};
use shacl::types::Target;
use shacl::validator::ConformanceDisallows;

mod data;
mod links;
mod path;
mod rules;
mod shapes;
#[cfg(test)]
mod tests;
mod worker;

pub(crate) use data::Data;
use shapes::{Compiler, Shape};
pub(crate) use worker::Worker;

/// What rudof would find for a node and a shape, from the worst to the best. SHACL leaves open what a shape means that
/// refers to itself, and the selected recursion mode determines which end the search starts at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Verdict {
    /// Something that keeps the node from conforming.
    Fails,
    /// Only what does not.
    Noted,
    /// Nothing at all.
    Clean,
}

impl circles::Verdict for Verdict {
    const ALL: &'static [Self] = &[Self::Fails, Self::Noted, Self::Clean];
}

pub(crate) struct Quick<'a> {
    data: &'a Data,
    watch: &'a Watch,
    shapes: Vec<Shape>,
    /// Where each shape is in the list.
    places: HashMap<ShapeLabelIdx, usize>,
    settled: Settled<'a, Verdict>,
    malformed: bool,
}

/// The nodes that a shape is for.
#[derive(Default)]
pub(crate) struct Targets {
    /// In order.
    pub(crate) known: Vec<TermId>,
    /// Those that the dataset does not have.
    pub(crate) missing: Vec<Term>,
}

impl<'a> Quick<'a> {
    pub(crate) fn new(
        data: &'a Data,
        shapes: &[&IRShape],
        schema: &IRSchema,
        disallows: &ConformanceDisallows,
        watch: &'a Watch,
        recursion: crate::Recursion,
    ) -> Self {
        let place = |(at, shape): (usize, &&IRShape)| Some((*schema.get_idx(shape.id())?, at));
        let places: HashMap<_, _> = shapes.iter().enumerate().filter_map(place).collect();
        let mut compiler = Compiler {
            data,
            disallows,
            places: &places,
            ticks: Ticks::new(watch),
        };
        Self {
            data,
            watch,
            shapes: compiler.shapes(shapes),
            settled: {
                let cache = Settled::new(watch, shapes.len(), data.read.term_count());
                match recursion {
                    crate::Recursion::Least => cache,
                    crate::Recursion::Greatest => cache.descending(),
                }
            },
            places,
            malformed: data.has_malformed_language(),
        }
    }

    /// Whether rudof looks at all nodes for the shape, however few it has to check.
    pub(crate) fn gathers(&self, shape: usize) -> bool {
        self.shapes[shape].gathers
    }

    /// Whether one rudof has to check all nodes of the shape, as what it finds for one helps with the others.
    /// `details` says whether a result has to come with those that it follows from.
    pub(crate) fn at_once(&self, shape: usize, details: bool) -> bool {
        let shape = &self.shapes[shape];
        shape.entangled || (shape.circular && (shape.unknown || details))
    }

    /// `None` if rudof has to find them, and to check them all at once.
    pub(crate) fn targets(&self, shape: &IRShape) -> Option<Targets> {
        if self.malformed {
            return None;
        }
        let mut ticks = Ticks::new(self.watch);
        let mut known = Vec::new();
        let mut missing = Vec::new();
        for target in shape.targets() {
            self.target(target, &mut known, &mut missing, &mut ticks)?;
        }
        let names = &self.data.names;
        if let (Object::Iri(id), Some(of_shape)) = (shape.id(), names.shape)
            && let Some(id) = self.data.iri(id)
        {
            let rows = self.data.rows(None, Some(of_shape), Some(id));
            known.extend(rows.take_while(|_| ticks.tick()).map(|row| row.subject));
        }
        once(&mut known, self.data.read.term_count(), self.watch);
        Some(Targets { known, missing })
    }

    fn target(
        &self,
        target: &IRTarget,
        known: &mut Vec<TermId>,
        missing: &mut Vec<Term>,
        ticks: &mut Ticks<'_>,
    ) -> Option<()> {
        match target {
            Target::Node(node) => {
                let node = node.as_constant()?;
                match self.data.object(&node) {
                    Some(node) => known.push(node),
                    None => missing.push(node.into()),
                }
            },
            Target::Class(Object::Iri(class)) | Target::ImplicitClass(Object::Iri(class)) => {
                let class = self.data.iri(class);
                let classes = self.data.with_subclasses(class.as_slice(), ticks);
                self.data
                    .instances(&classes, ticks, |node| known.push(node));
            },
            Target::SubjectsOf(property) | Target::ObjectsOf(property) => {
                let property = self.data.iri(property);
                let rows = property.map(|property| self.data.rows(None, Some(property), None));
                let subjects = matches!(target, Target::SubjectsOf(_));
                for row in rows.into_iter().flatten() {
                    if !ticks.tick() {
                        break;
                    }
                    known.push(if subjects { row.subject } else { row.object });
                }
            },
            _ => return None,
        }
        Some(())
    }

    /// A bit for each term that is an instance of one of these.
    fn bits(&self, classes: &[TermId]) -> Vec<u64> {
        let mut bits = vec![0; self.data.read.term_count() / 64 + 1];
        self.watch.hold(size_of_val(bits.as_slice()));
        self.data
            .instances(classes, &mut Ticks::new(self.watch), |node| {
                let at = node.as_u32() as usize;
                bits[at / 64] |= 1 << (at % 64);
            });
        bits
    }
}
