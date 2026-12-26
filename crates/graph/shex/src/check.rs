//! The check over the numbers of the packed index.

use std::sync::Arc;

use mere_shapes::circles::{self, Settled};
use mere_shapes::{Data, GraphSelector, Watch};

use crate::CompiledSchema;
use shapes::Shape;

mod counts;
mod extended;
mod shapes;
mod slow;
mod values;
mod why;
mod worker;

pub(crate) use worker::Worker;

/// What is known about a pair of a node and a shape that leads back to itself. The specification asks for the most pairs
/// that can conform, so a node is taken for one that does until that is refuted. For an [odd](crate::forbidden::odd)
/// shape it is the other way round.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Verdict {
    Assumed,
    Refuted,
}

impl circles::Verdict for Verdict {
    const ALL: &'static [Self] = &[Self::Assumed, Self::Refuted];
}

/// What all threads of a check share.
pub(crate) struct Check<'a> {
    pub(crate) schema: &'a CompiledSchema,
    pub(crate) data: &'a Data,
    selector: &'a GraphSelector,
    watch: &'a Arc<Watch>,
    shapes: Vec<Shape<'a>>,
    settled: Settled<'a, Verdict>,
}

impl<'a> Check<'a> {
    pub(crate) fn new(
        schema: &'a CompiledSchema,
        data: &'a Data,
        selector: &'a GraphSelector,
        watch: &'a Arc<Watch>,
    ) -> Self {
        let shapes = shapes::shapes(schema, data);
        Self {
            schema,
            data,
            selector,
            watch,
            settled: Settled::new(watch, shapes.len(), data.read.term_count()),
            shapes,
        }
    }
}
