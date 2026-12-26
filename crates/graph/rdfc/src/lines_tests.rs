use std::collections::BTreeSet;

use oxrdf::Literal;

use super::Lines;
use crate::numbers::Numbers;
use crate::tests::Random;
use crate::write_canonical_quad;

#[test]
fn lines_come_once_and_in_the_order_of_their_texts() {
    for seed in 1..=300 {
        let mut random = Random::new(seed);
        let mut quads = Vec::new();
        for _ in 0..[0, 1, 2, 5, 40, 150][seed as usize % 6] {
            let mut quad = random.quad();
            match random.below(6) {
                0 => quad.object = random.triple_term(),
                1 => {
                    let language = ["en", "EN", "En"][random.below(3) as usize];
                    let literal = Literal::new_language_tagged_literal_unchecked("a", language);
                    quad.object = literal.into();
                },
                _ => {},
            }
            quads.push(quad);
        }
        let mut wanted = BTreeSet::new();
        for quad in &quads {
            let mut line = String::new();
            write_canonical_quad(quad.as_ref(), &mut line);
            wanted.insert(line);
        }
        let mut terms = Numbers::default();
        let rows = terms.rows(&quads);
        let lines = Lines::of(&terms, rows);
        assert_eq!(lines.len(), wanted.len());
        assert_eq!(lines.is_empty(), wanted.is_empty());
        let mut written = String::new();
        lines.write(|text| written.push_str(text));
        let wanted: String = wanted.into_iter().collect();
        assert_eq!(written, wanted, "seed {seed}");
        assert_eq!(lines.text(), wanted);
    }
}
