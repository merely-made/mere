//! Random quads, and what they are compared with.

use oxrdf::{
    BlankNode, Dataset, GraphName, Literal, NamedNode, NamedOrBlankNode, Quad, Term, Triple,
};
use oxrdfcanon::{CanonicalizationAlgorithm, CanonicalizationHashAlgorithm};

use crate::{HashAlgorithm, Options, canonicalize};

pub(crate) struct Random(u64);

impl Random {
    pub(crate) fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15))
    }

    pub(crate) fn below(&mut self, end: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % end
    }

    fn iri(&mut self) -> NamedNode {
        NamedNode::new_unchecked(match self.below(9) {
            0 => "urn:a b>".to_owned(),
            1 => format!("urn:a{}", "/x".repeat(self.below(12) as usize)),
            _ => format!("urn:{}", self.below(4)),
        })
    }

    fn blank(&mut self) -> BlankNode {
        BlankNode::new_unchecked(format!("b{}", self.below(7)))
    }

    fn literal(&mut self) -> Literal {
        let text = ["a", "", "\"", "a\t\n", "\u{7F}\0", "日本"][self.below(6) as usize];
        match self.below(5) {
            0 => Literal::new_typed_unchecked(text, self.iri()),
            1 => Literal::new_language_tagged_unchecked(text, "en"),
            2 => Literal::new_language_tagged_unchecked(text, "en-gb"),
            _ => Literal::from(text),
        }
    }

    fn subject(&mut self) -> NamedOrBlankNode {
        match self.below(2) {
            0 => self.blank().into(),
            _ => self.iri().into(),
        }
    }

    pub(crate) fn quad(&mut self) -> Quad {
        let object: Term = match self.below(4) {
            0 => self.literal().into(),
            1 => self.iri().into(),
            _ => self.blank().into(),
        };
        let graph = match self.below(6) {
            0 => GraphName::from(self.blank()),
            1 => GraphName::from(self.iri()),
            _ => GraphName::DefaultGraph,
        };
        Quad::new(self.subject(), self.iri(), object, graph)
    }

    /// Blank nodes that are hard to tell apart: one property, and copies under other names.
    fn alike(&mut self) -> Vec<Quad> {
        let predicate = NamedNode::new_unchecked("urn:p");
        let count = self.below(9);
        let quads = (0..count).map(|_| {
            let graph = match self.below(4) {
                0 => GraphName::from(self.blank()),
                _ => GraphName::DefaultGraph,
            };
            Quad::new(self.blank(), predicate.clone(), self.blank(), graph)
        });
        let mut quads: Vec<_> = quads.collect();
        for copy in 0..self.below(3) {
            let name = |term: &str| BlankNode::new_unchecked(format!("c{copy}{}", &term[2..]));
            let copies = quads.iter().take(count as usize).map(|quad| {
                let (subject, object) = (quad.subject.to_string(), quad.object.to_string());
                let graph = match &quad.graph_name {
                    GraphName::BlankNode(node) => GraphName::from(name(&node.to_string())),
                    other => other.clone(),
                };
                Quad::new(name(&subject), predicate.clone(), name(&object), graph)
            });
            let copies: Vec<_> = copies.collect();
            quads.extend(copies);
        }
        quads
    }

    pub(crate) fn triple_term(&mut self) -> Term {
        let Quad {
            subject,
            predicate,
            object,
            ..
        } = self.quad();
        Triple::new(subject, predicate, object).into()
    }
}

/// Two literals with one text are one, also in what is hashed.
#[test]
fn a_language_in_capitals_is_the_same() {
    for seed in 1..=100 {
        let mut random = Random::new(seed);
        let quads: Vec<_> = (0..random.below(20)).map(|_| random.quad()).collect();
        let mut both = quads.clone();
        for quad in &quads {
            if let Term::Literal(literal) = &quad.object
                && let Some(language) = literal.language()
            {
                let language = language.to_uppercase();
                let value = literal.value().to_owned();
                let object = Literal::new_language_tagged_unchecked(value, language).into();
                both.push(Quad {
                    object,
                    ..quad.clone()
                });
            }
        }
        let options = Options::default();
        assert_eq!(
            canonicalize(&both, &options),
            canonicalize(&quads, &options),
            "seed {seed}"
        );
    }
}

/// `oxrdfcanon` works in another way: over texts, and one after the other.
#[test]
fn it_is_what_oxrdfcanon_makes_of_it() {
    for seed in 1..=600 {
        let mut random = Random::new(seed);
        let mut quads = match random.below(2) {
            0 => random.alike(),
            _ => (0..random.below(30)).map(|_| random.quad()).collect(),
        };
        // It hashes an IRI that is not one without the escapes.
        quads.retain(|quad| !quad.to_string().contains("urn:a b>"));
        let (hash, hash_algorithm) = match random.below(3) {
            0 => (HashAlgorithm::Sha384, CanonicalizationHashAlgorithm::Sha384),
            _ => (HashAlgorithm::Sha256, CanonicalizationHashAlgorithm::Sha256),
        };
        let options = Options {
            hash,
            ..Options::default()
        };
        let Ok(found) = canonicalize(&quads, &options) else {
            continue;
        };
        let dataset: Dataset = quads.iter().cloned().collect();
        let canonicalizer = oxrdfcanon::RdfCanonicalizer::new(CanonicalizationAlgorithm::Rdfc1_0 {
            hash_algorithm,
        });
        let dataset = canonicalizer.canonicalize_dataset(dataset.iter()).unwrap();
        let mut wanted = Vec::new();
        for quad in dataset {
            let mut line = String::new();
            crate::write_canonical_quad(&quad, &mut line);
            wanted.push(line);
        }
        wanted.sort_unstable();
        assert_eq!(found.nquads, wanted.concat(), "seed {seed}: {quads:#?}");
        assert_eq!(found.nquads.capacity(), found.nquads.len());
    }
}
