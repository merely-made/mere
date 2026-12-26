use std::collections::BTreeSet;

use oxrdf::{GraphName, Literal, NamedNode, Quad};

use super::super::terms::{Id, Terms};
use super::{blanks, statements};
use crate::dataset::{IndexedDataset, Random, View};
use crate::rules::WORKING;

fn text(terms: &Terms, [subject, predicate, object, graph]: [Id; 4]) -> String {
    let triple = terms.triple([subject, predicate, object]).unwrap();
    triple.in_graph(terms.graph(graph)).to_string()
}

fn quads(random: &mut Random, count: usize) -> Vec<(Quad, bool)> {
    let mut quads: Vec<(Quad, bool)> = Vec::new();
    for _ in 0..count {
        let mut quad = random.quad();
        // Many texts are the same for long, and some statements are in several graphs.
        let times = |random: &mut Random, most| "eight...".repeat(random.below(most) as usize);
        match random.below(8) {
            0 | 1 => {
                let text = times(random, 5) + &"a".repeat(random.below(9) as usize);
                quad.object = Literal::from(text).into();
            },
            2 | 3 => {
                let name = format!("http://e/{}{}", times(random, 5), random.below(9));
                quad.subject = NamedNode::new_unchecked(name).into();
            },
            4 => {
                let name = [times(random, 2), "a/b".into()][random.below(2) as usize].clone();
                quad.predicate = NamedNode::new_unchecked(format!("{WORKING}{name}"));
            },
            5 if !quads.is_empty() => {
                let (old, _) = &quads[random.below(quads.len() as u64) as usize];
                let graph_name = quad.graph_name;
                quad = Quad {
                    graph_name,
                    ..old.clone()
                };
            },
            _ => {},
        }
        quads.push((quad, random.below(5) != 0));
    }
    quads
}

#[test]
fn held_statements_come_in_the_order_of_their_texts() {
    for seed in 1..=60_u64 {
        let mut random = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let quads = quads(&mut random, [0, 1, 2, 5, 30, 400][seed as usize % 6]);
        let dataset = IndexedDataset::from_quads(quads.iter().cloned());
        let mut graphs: Vec<GraphName> = Vec::new();
        for (quad, _) in &quads {
            if !graphs.contains(&quad.graph_name) {
                graphs.push(quad.graph_name.clone());
            }
        }
        for some in [false, true] {
            graphs.retain(|_| !some || random.below(2) == 0);
            let mut terms = Terms::of(&dataset.terms);
            let numbers = graphs.iter().map(|graph| terms.get_graph(graph).unwrap());
            let numbers: Vec<_> = numbers.collect();
            let rows = statements(&dataset, &mut terms, numbers);
            let found: Vec<_> = rows.into_iter().map(|row| text(&terms, row)).collect();
            let wanted = quads.iter().filter(|(quad, held)| {
                *held
                    && graphs.contains(&quad.graph_name)
                    && !quad.predicate.as_str().starts_with(WORKING)
            });
            let wanted: BTreeSet<_> = wanted.map(|(quad, _)| quad.to_string()).collect();
            assert!(
                found.iter().eq(&wanted),
                "seed {seed}: {found:#?}\n{wanted:#?}"
            );
        }
    }
}

#[test]
fn blank_nodes_are_those_of_every_asserted_statement() {
    let mut random = Random(77);
    let quads = quads(&mut random, 300);
    let dataset = IndexedDataset::from_quads(quads);
    let mut wanted = std::collections::HashSet::new();
    for quad in dataset.quads(View::History) {
        super::collect_blanks(&quad.subject.into(), &mut wanted);
        super::collect_blanks(&quad.object, &mut wanted);
        if let GraphName::BlankNode(name) = quad.graph_name {
            wanted.insert(name);
        }
    }
    assert!(wanted.len() > 20);
    assert_eq!(blanks(&dataset, &Terms::of(&dataset.terms)), wanted);
}
