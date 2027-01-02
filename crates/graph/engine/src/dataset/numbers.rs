//! Statements as the numbers of their terms, for a reader that looks at very many of them.

use crate::dataset::LiteralParts;
use oxrdf::{GraphName, Term};
use quadstore::{Graphs, Quad, TermId};

use super::terms::Kind;
use super::{IndexedRead, graph_id};

/// What a term is, without a copy of its text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TermParts<'a> {
    /// The IRI is the first piece followed by the second.
    Iri([&'a str; 2]),
    Blank,
    Literal(LiteralParts<'a>),
    Triple([TermId; 3]),
}

/// A term has one number in all statements of a dataset, and another one in another dataset.
impl IndexedRead {
    /// How many terms have a number. The first one is 1.
    pub fn term_count(&self) -> usize {
        self.dataset.term_count()
    }

    /// `None` for a term that the dataset does not have.
    pub fn number(&self, term: impl Into<Term>) -> Option<TermId> {
        self.dataset.terms.lookup(term)
    }

    pub fn graph_number(&self, name: &GraphName) -> Option<TermId> {
        graph_id(name, |term| self.dataset.terms.lookup(term))
    }

    /// The number of the triple term of these three terms.
    pub fn triple_number(&self, terms: [TermId; 3]) -> Option<TermId> {
        self.dataset.terms.lookup_triple(terms)
    }

    pub fn term(&self, number: TermId) -> Option<Term> {
        self.dataset.terms.term(number)
    }

    pub fn term_parts(&self, number: TermId) -> Option<TermParts<'_>> {
        let kept = self.dataset.terms.kept(number)?;
        Some(match kept.kind {
            Kind::Iri => TermParts::Iri([kept.name, kept.text]),
            Kind::Blank | Kind::Numbered => TermParts::Blank,
            Kind::Triple => {
                let [subject, predicate, object] = kept.parts().map(TermId::from_u32);
                TermParts::Triple([subject?, predicate?, object?])
            },
            _ => TermParts::Literal(kept.literal()?),
        })
    }

    /// The languages of all literals, and perhaps some other names that have no colon.
    pub fn languages(&self) -> impl Iterator<Item = &str> {
        self.dataset
            .terms
            .names()
            .filter(|name| !name.contains(':'))
    }

    /// A statement of several graphs comes once for each of them.
    pub fn rows(
        &self,
        subject: Option<TermId>,
        predicate: Option<TermId>,
        object: Option<TermId>,
        graphs: Graphs,
    ) -> impl Iterator<Item = Quad> {
        self.dataset
            .pattern(subject, predicate, object, graphs, self.view)
    }

    /// No fewer than the rows, without reading them. It counts withdrawn and derived statements too.
    pub fn rows_at_most(
        &self,
        subject: Option<TermId>,
        predicate: Option<TermId>,
        object: Option<TermId>,
        graphs: Graphs,
    ) -> usize {
        let estimate = self.dataset.estimate(subject, predicate, object, graphs);
        estimate.rows
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use oxrdf::{BaseDirection, BlankNode, Literal, NamedNode, Triple, vocab::xsd};

    use super::super::{IndexedDataset, View};
    use super::*;

    fn iri(local: &str) -> NamedNode {
        NamedNode::new_unchecked(format!("http://e/{local}"))
    }

    fn terms() -> Vec<Term> {
        let direction = BaseDirection::Rtl;
        vec![
            iri("a").into(),
            NamedNode::new_const_unchecked("urn:x").into(),
            BlankNode::new_unchecked("b").into(),
            BlankNode::new_unchecked(format!("{:x}", 7)).into(),
            Literal::from("text").into(),
            Literal::new_typed_unchecked("1", xsd::INTEGER).into(),
            Literal::new_language_tagged_unchecked("chat", "fr").into(),
            Literal::new_directional_language_tagged_unchecked("x", "he", direction).into(),
            Triple::new(iri("s"), iri("p"), Literal::from("in a triple")).into(),
        ]
    }

    fn read() -> IndexedRead {
        let quads = terms().into_iter().flat_map(|term| {
            let quad = |graph: GraphName| oxrdf::Quad::new(iri("s"), iri("p"), term.clone(), graph);
            [
                (quad(GraphName::DefaultGraph), true),
                (quad(iri("g").into()), true),
            ]
        });
        let gone = oxrdf::Quad::new(iri("s"), iri("p"), iri("gone"), GraphName::DefaultGraph);
        let dataset = IndexedDataset::from_quads(quads.chain([(gone, false)]));
        IndexedRead::asserted(dataset, View::Live)
    }

    #[test]
    fn a_number_gives_its_term_and_the_parts_of_it() {
        let read = read();
        for term in terms() {
            let number = read.number(term.clone()).unwrap();
            assert_eq!(read.term(number).as_ref(), Some(&term));
            match (read.term_parts(number).unwrap(), &term) {
                (TermParts::Iri(pieces), Term::NamedNode(iri)) => {
                    assert_eq!(pieces.concat(), iri.as_str());
                },
                (TermParts::Literal(parts), Term::Literal(literal)) => {
                    assert_eq!(parts, LiteralParts::from(literal));
                },
                (TermParts::Triple(parts), Term::Triple(triple)) => {
                    assert_eq!(read.triple_number(parts), Some(number));
                    assert_eq!(read.term(parts[2]).as_ref(), Some(&triple.object));
                },
                (parts, term) => {
                    assert_eq!(parts, TermParts::Blank);
                    assert!(term.is_blank_node());
                },
            }
        }
        let [s, p] = ["s", "p"].map(|local| read.number(iri(local)).unwrap());
        assert_eq!(read.triple_number([s, p, s]), None);
        assert_eq!(read.number(iri("absent")), None);
        let past = TermId::from_u32(read.term_count() as u32 + 1).unwrap();
        assert_eq!(read.term_parts(past), None);
    }

    #[test]
    fn rows_are_those_of_the_view_and_of_the_graphs() {
        let read = read();
        let named = read.graph_number(&iri("g").into()).unwrap();
        let default = read.graph_number(&GraphName::DefaultGraph).unwrap();
        let subject = read.number(iri("s"));
        for (graphs, times) in [
            (Graphs::One(default), 1),
            (Graphs::One(named), 1),
            (Graphs::Named, 1),
            (Graphs::All, 2),
        ] {
            let rows: Vec<_> = read.rows(subject, None, None, graphs).collect();
            assert_eq!(rows.len(), terms().len() * times);
            assert!(read.rows_at_most(subject, None, None, graphs) >= rows.len());
            let objects: HashSet<_> = rows
                .iter()
                .map(|row| read.term(row.object).unwrap())
                .collect();
            assert_eq!(objects, terms().into_iter().collect::<HashSet<_>>());
        }
    }

    #[test]
    fn languages_are_all_there() {
        let languages: HashSet<_> = read().languages().map(str::to_owned).collect();
        assert_eq!(languages, HashSet::from(["fr".to_owned(), "he".to_owned()]));
    }
}
