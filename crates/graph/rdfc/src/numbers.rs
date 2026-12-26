use std::collections::HashMap;

use oxrdf::{GraphNameRef, Quad, TermRef};

use crate::write_canonical_term;

/// Terms that have the numbers from 1 on.
pub trait Terms: Sync {
    fn count(&self) -> usize;

    /// Writes a term in its canonical form, as [`write_canonical_term`] does.
    fn write(&self, number: u32, text: &mut String);
}

/// The terms of quads, in the order in which they come.
#[derive(Default)]
pub(crate) struct Numbers<'a> {
    terms: Vec<TermRef<'a>>,
    numbers: HashMap<TermRef<'a>, u32>,
}

impl<'a> Numbers<'a> {
    /// Each quad once.
    pub(crate) fn rows(&mut self, quads: &'a [Quad]) -> Vec<[u32; 4]> {
        let row = |quad: &'a Quad| {
            [
                self.number(quad.subject.as_ref().into()),
                self.number(quad.predicate.as_ref().into()),
                self.number(quad.object.as_ref()),
                match quad.graph_name.as_ref() {
                    GraphNameRef::DefaultGraph => 0,
                    GraphNameRef::NamedNode(node) => self.number(node.into()),
                    GraphNameRef::BlankNode(node) => self.number(node.into()),
                },
            ]
        };
        let mut rows: Vec<_> = quads.iter().map(row).collect();
        rows.sort_unstable();
        rows.dedup();
        rows
    }

    fn number(&mut self, term: TermRef<'a>) -> u32 {
        *self.numbers.entry(term).or_insert_with(|| {
            self.terms.push(term);
            u32::try_from(self.terms.len()).expect("no more than four billion terms")
        })
    }
}

impl Terms for Numbers<'_> {
    fn count(&self) -> usize {
        self.terms.len()
    }

    fn write(&self, number: u32, text: &mut String) {
        write_canonical_term(self.terms[number as usize - 1], text);
    }
}
