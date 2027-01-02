//! The data with what SHACL's rules ask for themselves.

use std::collections::BTreeSet;
use std::ops::Deref;

use mere::dataset::{IndexedRead, TermId};
use mere_shapes::{GraphSelector, Ticks};
use oxrdf::NamedNode;
use oxrdf::vocab::{rdf, rdfs};

#[derive(Debug)]
pub(crate) struct Data {
    data: mere_shapes::Data,
    pub(super) names: Names,
}

/// The numbers of the terms that a check asks for itself.
#[derive(Debug)]
pub(super) struct Names {
    pub(super) a: Option<TermId>,
    pub(super) subclass_of: Option<TermId>,
    pub(super) first: Option<TermId>,
    pub(super) rest: Option<TermId>,
    pub(super) nil: Option<TermId>,
    pub(super) reifies: Option<TermId>,
    pub(super) shape: Option<TermId>,
}

impl Deref for Data {
    type Target = mere_shapes::Data;

    fn deref(&self) -> &Self::Target {
        &self.data
    }
}

impl Data {
    pub(crate) fn new(read: IndexedRead, selector: &GraphSelector) -> Self {
        let shape = NamedNode::new_unchecked("http://www.w3.org/ns/shacl#shape");
        let names = Names {
            a: read.number(rdf::TYPE),
            subclass_of: read.number(rdfs::SUB_CLASS_OF),
            first: read.number(rdf::FIRST),
            rest: read.number(rdf::REST),
            nil: read.number(rdf::NIL),
            reifies: read.number(rdf::REIFIES),
            shape: read.number(shape),
        };
        Self {
            data: mere_shapes::Data::new(read, selector),
            names,
        }
    }

    pub(crate) fn may_have_explicit_targets(&self) -> bool {
        self.names.shape.is_some()
    }

    /// These classes and all below them, in order.
    pub(super) fn with_subclasses(&self, classes: &[TermId], ticks: &mut Ticks<'_>) -> Vec<TermId> {
        let mut found = BTreeSet::from_iter(classes.iter().copied());
        let mut next = classes.to_vec();
        while let (Some(class), Some(subclass_of)) = (next.pop(), self.names.subclass_of) {
            for row in self.rows(None, Some(subclass_of), Some(class)) {
                if !ticks.tick() {
                    break;
                }
                if found.insert(row.subject) {
                    next.push(row.subject);
                }
            }
        }
        found.into_iter().collect()
    }

    /// The nodes that have one of these types.
    pub(super) fn instances(
        &self,
        classes: &[TermId],
        ticks: &mut Ticks<'_>,
        mut give: impl FnMut(TermId),
    ) {
        let Some(a) = self.names.a else {
            return;
        };
        for &class in classes {
            for row in self.rows(None, Some(a), Some(class)) {
                if !ticks.tick() {
                    return;
                }
                give(row.subject);
            }
        }
    }
}
