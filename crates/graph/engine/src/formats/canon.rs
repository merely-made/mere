use oxrdf::{GraphName, NamedOrBlankNode, Quad, Term, Triple};

use crate::dataset::{self, Graphs, IndexedDataset, ReadView, Terms, View};

pub use mere_rdfc::{
    CanonicalRows, Canonicalized as Canonical, DEFAULT_MAX_HNDQ_CALLS, DEFAULT_MAX_PERMUTATIONS,
    Error as CanonError, HashAlgorithm as CanonHash, Lines as CanonicalLines,
    Options as CanonOptions, write_canonical_quad,
};

pub fn canonicalize(
    dataset: &IndexedDataset,
    view: View,
    options: &CanonOptions,
) -> Result<Canonical, CanonError> {
    canonical_rows(dataset, view, options).map(Canonical::from)
}

/// The canonical form without its text, which it can write piece by piece.
pub fn canonical_rows(
    dataset: &IndexedDataset,
    view: View,
    options: &CanonOptions,
) -> Result<CanonicalRows, CanonError> {
    let quads = dataset.pattern(None, None, None, Graphs::All, ReadView::Asserted(view));
    mere_rdfc::canonicalize_rows(&dataset.terms, quads.map(row).collect(), options)
}

fn row(quad: dataset::Quad) -> [u32; 4] {
    let graph = Some(quad.graph).filter(|graph| !graph.is_default_graph());
    let [subject, predicate, object] =
        [quad.subject, quad.predicate, quad.object].map(|id| id.as_u32());
    [
        subject,
        predicate,
        object,
        graph.map_or(0, |graph| graph.as_u32()),
    ]
}

pub fn canonicalize_quads(quads: &[Quad], options: &CanonOptions) -> Result<Canonical, CanonError> {
    mere_rdfc::canonicalize(quads, options)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SortedNQuadsError {
    BlankNode { quad: String },
}

impl std::fmt::Display for SortedNQuadsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BlankNode { quad } => write!(f, "a blank node has no sorted N-Quads: {quad}"),
        }
    }
}

impl std::error::Error for SortedNQuadsError {}

pub fn canonical_nquads(quads: impl IntoIterator<Item = Quad>) -> String {
    canonical_lines(quads).text()
}

/// The canonical lines of quads, in their order and each once. Blank nodes keep their labels.
pub fn canonical_lines(quads: impl IntoIterator<Item = Quad>) -> CanonicalLines {
    let mut terms = Terms::default();
    let quads = quads.into_iter();
    let rows = quads.map(|quad| row(dataset::intern(&mut terms, &quad)));
    let rows = rows.collect();
    CanonicalLines::of(&terms, rows)
}

pub fn canonical_ntriples(triples: impl IntoIterator<Item = Triple>) -> String {
    canonical_nquads(
        triples
            .into_iter()
            .map(|triple| triple.in_graph(GraphName::DefaultGraph)),
    )
}

pub fn sorted_nquads(quads: impl IntoIterator<Item = Quad>) -> Result<String, SortedNQuadsError> {
    sorted_lines(quads).map(|lines| lines.text())
}

/// [`sorted_nquads`] without its text, which it can write piece by piece.
pub fn sorted_lines(
    quads: impl IntoIterator<Item = Quad>,
) -> Result<CanonicalLines, SortedNQuadsError> {
    let mut blank = None;
    let lines = canonical_lines(quads.into_iter().take_while(|quad| {
        if quad_has_blank(quad) {
            blank = Some(format!("{quad} ."));
        }
        blank.is_none()
    }));
    match blank {
        Some(quad) => Err(SortedNQuadsError::BlankNode { quad }),
        None => Ok(lines),
    }
}

fn quad_has_blank(quad: &Quad) -> bool {
    matches!(quad.subject, NamedOrBlankNode::BlankNode(_))
        || term_has_blank(&quad.object)
        || matches!(quad.graph_name, GraphName::BlankNode(_))
}

fn term_has_blank(term: &Term) -> bool {
    match term {
        Term::BlankNode(_) => true,
        Term::Triple(triple) => {
            matches!(triple.subject, NamedOrBlankNode::BlankNode(_))
                || term_has_blank(&triple.object)
        },
        Term::NamedNode(_) | Term::Literal(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use oxrdf::{GraphName, Literal, NamedNode, Term, Triple};

    use super::*;
    use crate::dataset::Random;

    #[test]
    fn a_dataset_is_canonicalized_with_its_issued_map() {
        let text = "_:e0 <http://example.org/p> <http://example.org/o> .\n";
        let dataset = crate::parse_nquads(text, None).expect("parses");
        let out = canonicalize(&dataset, View::Live, &CanonOptions::default()).expect("canonical");
        assert_eq!(
            out.nquads,
            "_:c14n0 <http://example.org/p> <http://example.org/o> .\n"
        );
        assert_eq!(out.issued.get("e0").map(String::as_str), Some("c14n0"));
    }

    #[test]
    fn sha384_runs() {
        let text = "_:a <urn:p> _:b .\n_:b <urn:p> _:a .\n";
        let dataset = crate::parse_nquads(text, None).expect("parses");
        let options = CanonOptions {
            hash: CanonHash::Sha384,
            ..CanonOptions::default()
        };
        let out = canonicalize(&dataset, View::Live, &options).expect("canonical");
        assert_eq!(out.issued.len(), 2);
    }

    #[test]
    fn a_triple_term_is_refused() {
        let n = NamedNode::new_unchecked("urn:x");
        let quad = Quad::new(
            n.clone(),
            n.clone(),
            Term::from(Triple::new(n.clone(), n.clone(), n)),
            GraphName::DefaultGraph,
        );
        assert_eq!(
            canonicalize_quads(&[quad], &CanonOptions::default()),
            Err(CanonError::TripleTerm)
        );
    }

    #[test]
    fn a_dataset_is_written_as_its_quads_are() {
        for seed in 1..=200 {
            let mut random = Random(0x9E37_79B9_7F4A_7C15 ^ seed);
            let mut quads: Vec<_> = (0..seed % 90).map(|_| random.quad()).collect();
            if let Some(quad) = quads.last_mut() {
                let text = "\0\u{1}\u{8}\t\n\u{b}\u{c}\r\u{1f}\"\\\u{7f}\u{80}\u{fffe}\u{ffff}";
                quad.object = Literal::new_language_tagged_literal_unchecked(text, "De-AT").into();
            }
            let mut lines: Vec<_> = quads
                .iter()
                .map(|quad| {
                    let mut line = String::new();
                    write_canonical_quad(quad.as_ref(), &mut line);
                    line
                })
                .collect();
            lines.sort_unstable();
            lines.dedup();
            assert_eq!(canonical_nquads(quads.clone()), lines.concat());

            // Most of them have a triple term, which RDFC-1.0 refuses.
            if seed % 9 > 0 {
                quads.retain(|quad| !matches!(quad.object, Term::Triple(_)));
            }
            let view = [View::Live, View::History][seed as usize % 2];
            let held = |at: usize| view == View::Live || at % 3 > 0;
            let all = quads.iter().cloned().enumerate();
            let mut all: Vec<_> = all.map(|(at, quad)| (quad, held(at))).collect();
            if view == View::Live {
                all.push((random.quad(), false));
            }
            let dataset = IndexedDataset::from_quads(all);
            let options = CanonOptions::default();
            let found = canonicalize(&dataset, view, &options);
            assert_eq!(found, canonicalize_quads(&quads, &options), "seed {seed}");
            let rows = canonical_rows(&dataset, view, &options);
            let text = rows.map(|rows| {
                let mut text = String::new();
                rows.lines.write(|lines| text.push_str(lines));
                text
            });
            assert_eq!(text, found.map(|found| found.nquads), "seed {seed}");
        }
    }

    fn iri(s: &str) -> NamedNode {
        NamedNode::new_unchecked(s)
    }

    fn plain_quads() -> Vec<Quad> {
        use oxrdf::Literal;
        let g = GraphName::NamedNode(iri("urn:g"));
        let mut quads = vec![
            Quad::new(
                iri("urn:b"),
                iri("urn:p"),
                iri("urn:a"),
                GraphName::DefaultGraph,
            ),
            Quad::new(iri("urn:a/b"), iri("urn:p"), iri("urn:é"), g.clone()),
            Quad::new(
                iri("urn:a"),
                iri("urn:p"),
                Literal::new_simple_literal("tab\tnl\nq\"bs\\ c\u{1}"),
                g.clone(),
            ),
            Quad::new(
                iri("urn:a"),
                iri("urn:p"),
                Literal::new_language_tagged_literal_unchecked("chat", "fr"),
                GraphName::DefaultGraph,
            ),
            Quad::new(
                iri("urn:a"),
                iri("urn:p"),
                Literal::new_typed_literal("7", iri("http://www.w3.org/2001/XMLSchema#integer")),
                g.clone(),
            ),
            Quad::new(
                iri("urn:a"),
                iri("urn:p"),
                Literal::new_typed_literal("s", iri("http://www.w3.org/2001/XMLSchema#string")),
                g,
            ),
            Quad::new(
                iri("urn:Z"),
                iri("urn:p"),
                Literal::new_simple_literal("日本"),
                GraphName::DefaultGraph,
            ),
        ];
        quads.push(quads[0].clone());
        quads.push(quads[3].clone());
        quads
    }

    #[test]
    fn sorted_nquads_equal_rdfc_on_a_blank_free_set() {
        let quads = plain_quads();
        let rdfc = canonicalize_quads(&quads, &CanonOptions::default())
            .unwrap()
            .nquads;
        let sorted = sorted_nquads(quads.clone()).unwrap();
        assert_eq!(sorted.lines().count(), 7, "the two repeats count once");
        assert_eq!(sorted, rdfc);
        let mut reversed = quads;
        reversed.reverse();
        assert_eq!(
            sorted_nquads(reversed).unwrap(),
            rdfc,
            "input order does not matter"
        );
    }

    #[test]
    fn sorted_nquads_keep_triple_terms() {
        let (s, p, o) = (iri("urn:s"), iri("urn:p"), iri("urn:o"));
        let reifies = iri("http://www.w3.org/1999/02/22-rdf-syntax-ns#reifies");
        let triple = Term::from(Triple::new(s.clone(), p.clone(), o.clone()));
        let mut quads = plain_quads();
        quads.push(Quad::new(
            iri("urn:r"),
            reifies.clone(),
            triple.clone(),
            GraphName::DefaultGraph,
        ));
        quads.push(Quad::new(s, p, o, GraphName::DefaultGraph));
        let text = sorted_nquads(quads.clone()).unwrap();
        assert!(text.contains(
            "<urn:r> <http://www.w3.org/1999/02/22-rdf-syntax-ns#reifies> <<( <urn:s> <urn:p> <urn:o> )>> .\n"
        ));
        let mut reversed = quads.clone();
        reversed.reverse();
        assert_eq!(sorted_nquads(reversed).unwrap(), text);
        let without = sorted_nquads(
            quads
                .into_iter()
                .filter(|q| !matches!(q.object, Term::Triple(_))),
        );
        assert_ne!(without.unwrap(), text, "the triple-term row is in the text");
    }

    #[test]
    fn sorted_nquads_refuse_blank_nodes() {
        use oxrdf::BlankNode;
        let b = BlankNode::new_unchecked("b0");
        let (s, p) = (iri("urn:s"), iri("urn:p"));
        let nested = Triple::new(
            s.clone(),
            p.clone(),
            Term::from(Triple::new(b.clone(), p.clone(), s.clone())),
        );
        let cases = [
            Quad::new(b.clone(), p.clone(), s.clone(), GraphName::DefaultGraph),
            Quad::new(s.clone(), p.clone(), b.clone(), GraphName::DefaultGraph),
            Quad::new(
                s.clone(),
                p.clone(),
                s.clone(),
                GraphName::BlankNode(b.clone()),
            ),
            Quad::new(
                s.clone(),
                p.clone(),
                Term::from(Triple::new(b.clone(), p.clone(), s.clone())),
                GraphName::DefaultGraph,
            ),
            Quad::new(
                s.clone(),
                p.clone(),
                Term::from(Triple::new(s.clone(), p.clone(), b)),
                GraphName::DefaultGraph,
            ),
            Quad::new(
                s.clone(),
                p.clone(),
                Term::from(nested),
                GraphName::DefaultGraph,
            ),
        ];
        for case in cases {
            let mut quads = plain_quads();
            quads.push(case.clone());
            let later = BlankNode::new_unchecked("later");
            quads.push(Quad::new(
                later,
                p.clone(),
                s.clone(),
                GraphName::DefaultGraph,
            ));
            assert_eq!(
                sorted_nquads(quads),
                Err(SortedNQuadsError::BlankNode {
                    quad: format!("{case} .")
                }),
                "{case}"
            );
        }
        assert!(
            sorted_nquads(plain_quads()).is_ok(),
            "control: the blank-free rest passes"
        );
    }

    #[test]
    fn a_blank_node_clique_is_refused_by_the_budget() {
        let mut text = String::new();
        for i in 0..10 {
            for j in 0..10 {
                text.push_str(&format!("_:e{i} <http://example.com/p> _:e{j} .\n"));
            }
        }
        let dataset = crate::parse_nquads(&text, None).expect("parses");
        let options = CanonOptions {
            max_hndq_calls: Some(500),
            ..CanonOptions::default()
        };
        assert!(matches!(
            canonicalize(&dataset, View::Live, &options),
            Err(CanonError::HndqCallLimitExceeded(500) | CanonError::PermutationLimitExceeded(_))
        ));
    }
}
