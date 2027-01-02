use std::collections::HashMap;

use oxrdf::{GraphName, Quad, Term};

use crate::write_canonical_term;

/// Terms that have the numbers from 1 on.
pub trait Terms: Sync {
    fn count(&self) -> usize;

    /// Writes a term in its canonical form, as [`write_canonical_term`] does.
    fn write(&self, number: u32, text: &mut String);
}

/// The terms of quads, in the order in which they come.
#[derive(Default)]
pub(crate) struct Numbers {
    terms: Vec<Term>,
    numbers: HashMap<Term, u32>,
}

impl Numbers {
    /// Each quad once.
    pub(crate) fn rows(&mut self, quads: &[Quad]) -> Vec<[u32; 4]> {
        let row = |quad: &Quad| {
            [
                self.number(quad.subject.clone().into()),
                self.number(quad.predicate.clone().into()),
                self.number(quad.object.clone()),
                match quad.graph_name.clone() {
                    GraphName::DefaultGraph => 0,
                    GraphName::NamedNode(node) => self.number(node.into()),
                    GraphName::BlankNode(node) => self.number(node.into()),
                },
            ]
        };
        let mut rows: Vec<_> = quads.iter().map(row).collect();
        rows.sort_unstable();
        rows.dedup();
        rows
    }

    fn number(&mut self, term: Term) -> u32 {
        *self.numbers.entry(term.clone()).or_insert_with(|| {
            self.terms.push(term);
            u32::try_from(self.terms.len()).expect("no more than four billion terms")
        })
    }
}

impl Terms for Numbers {
    fn count(&self) -> usize {
        self.terms.len()
    }

    fn write(&self, number: u32, text: &mut String) {
        write_canonical_term(&self.terms[number as usize - 1], text);
    }
}
