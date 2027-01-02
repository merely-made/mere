use std::collections::HashMap;

use oxrdf::{
    BaseDirection, BlankNode, GraphName, Literal, NamedNode, NamedOrBlankNode, Quad, Term, Triple,
};
use quadstore::TermId;

use super::{Terms, digits, push_digits, split};

pub(crate) struct Random(pub(crate) u64);

impl Random {
    pub(crate) fn below(&mut self, most: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) % most
    }

    fn text(&mut self) -> String {
        const PIECES: [&str; 8] = ["", "a", "é", "/", "#", "\\", "𝄞", "\"\n "];
        let count = [0, 1, 3, 9][self.below(4) as usize];
        let mut text: String = (0..count).map(|_| PIECES[self.below(8) as usize]).collect();
        if self.below(200) == 0 {
            text = text.repeat(1 + self.below(30_000) as usize);
        }
        text
    }

    fn iri(&mut self) -> NamedNode {
        let base = ["http://e/", "urn:", "http://e/a:", "http://e/#"][self.below(4) as usize];
        // More namespaces than there are short numbers for.
        let folder = self.below(40);
        let local = self.text().replace(['#', '\\', '"', '\n', ' '], ":");
        NamedNode::new(format!("{base}{folder}/{local}")).expect("a valid IRI")
    }

    pub(crate) fn quad(&mut self) -> Quad {
        Quad {
            subject: match self.below(9) {
                0 => BlankNode::new_unchecked(format!("b{}", self.below(50))).into(),
                _ => self.iri().into(),
            },
            predicate: self.iri(),
            object: self.term(2),
            graph_name: match self.below(9) {
                0 => BlankNode::new_unchecked(format!("b{}", self.below(50))).into(),
                1 | 2 => self.iri().into(),
                _ => GraphName::DefaultGraph,
            },
        }
    }

    fn term(&mut self, depth: u32) -> Term {
        let direction = [BaseDirection::Ltr, BaseDirection::Rtl][self.below(2) as usize];
        let language = ["en", "de-at", "ar"][self.below(3) as usize];
        match self.below(9) {
            0 | 1 => self.iri().into(),
            2 => BlankNode::new_unchecked(format!("b{}", self.below(50))).into(),
            3 => BlankNode::new_unchecked(format!(
                "{:x}",
                match self.below(3) {
                    0 => u128::from(self.0) << 64 | u128::from(self.0),
                    1 => u128::MAX,
                    _ => 0xA000,
                }
            ))
            .into(),
            4 => Literal::from(self.text()).into(),
            5 => Literal::new_typed_unchecked(self.text(), self.iri()).into(),
            6 => Literal::new_language_tagged_unchecked(self.text(), language).into(),
            7 => {
                Literal::new_directional_language_tagged_unchecked(self.text(), language, direction)
                    .into()
            },
            _ if depth == 0 => self.iri().into(),
            _ => Term::Triple(Box::new(Triple {
                subject: NamedOrBlankNode::from(self.iri()),
                predicate: self.iri(),
                object: self.term(depth - 1),
            })),
        }
    }
}

#[test]
fn every_term_comes_back_and_has_one_number() {
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let mut terms = Terms::default();
    let mut model: HashMap<Term, TermId> = HashMap::new();
    let mut copy = None;
    for step in 0..30_000 {
        let term = random.term(2);
        assert_eq!(
            terms.lookup(term.clone()),
            model.get(&term).copied(),
            "{term}"
        );
        let id = terms.intern(term.clone());
        assert_eq!(terms.term(id).as_ref(), Some(&term));
        // The terms in a triple get numbers too.
        let mut inner = vec![term];
        while let Some(term) = inner.pop() {
            if let Term::Triple(triple) = &term {
                let Triple {
                    subject,
                    predicate,
                    object,
                } = (**triple).clone();
                inner.extend([subject.into(), predicate.into(), object]);
            }
            let id = terms.lookup(term.clone()).expect("it was added");
            assert_eq!(*model.entry(term).or_insert(id), id);
        }
        assert_eq!(terms.len(), model.len());
        if step == 11_111 {
            copy = Some((terms.clone(), model.len()));
        }
    }
    assert!(terms.kept.names.len() > 100);
    let (copy, count) = copy.expect("one was taken");
    assert_eq!(copy.len(), count);
    for (term, &id) in &model {
        assert_eq!(terms.term(id).as_ref(), Some(term));
        let in_copy = (id.as_u32() as usize <= count).then_some(id);
        assert_eq!(copy.lookup(term.clone()), in_copy);
        assert_eq!(copy.term(id).as_ref(), in_copy.map(|_| term));
    }
}

#[test]
fn an_iri_is_split_after_its_folder() {
    for (iri, namespace) in [
        ("http://example.org/people/12", "http://example.org/people/"),
        ("http://example.org/people/", "http://example.org/"),
        ("http://example.org/ns#", "http://example.org/"),
        ("http://example.org/ns#é", "http://example.org/ns#"),
        ("urn:isbn:0", "urn:isbn:"),
        ("urn:", ""),
        ("plain", ""),
        ("", ""),
    ] {
        assert_eq!(split(iri).0, namespace);
    }
}

#[test]
fn numbers_come_back_from_their_digits() {
    for number in [0, 1, 127, 128, u128::from(u32::MAX), 1 << 100, u128::MAX] {
        let mut text = String::new();
        push_digits(&mut text, number, 19);
        assert_eq!((text.len(), digits(&text)), (19, number));
    }
}
