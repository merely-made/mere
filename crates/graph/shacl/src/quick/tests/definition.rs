//! What shapes that lead back to themselves say of small graphs, compared with the definition: every verdict begins as
//! the worst one, and all are taken anew until none changes.

use mere::dataset::TermId;
use mere_shapes::circles::Check;
use oxrdf::{GraphName, Quad};
use proptest::collection::vec;
use rayon::prelude::*;

use super::*;
use crate::quick::{Verdict, Worker};

/// Where each node leads to, and which of them have an end.
#[derive(Clone, Debug)]
struct Small {
    next: Vec<Vec<usize>>,
    ends: Vec<bool>,
}

/// What `:S` and `:T` say of each node.
type Known = [Vec<Verdict>; 2];

struct Rules {
    shapes: &'static str,
    /// What they say of a node by what is known of all.
    says: [fn(&Small, usize, &Known) -> Verdict; 2],
}

const RULES: [Rules; 4] = [
    Rules {
        shapes:
            ":S sh:or ( [ sh:path :next ; sh:someValue :S ] [ sh:path :end ; sh:minCount 1 ] ) .
            :T sh:or ( [ sh:path :next ; sh:someValue :T ] [ sh:not :S ] ) .",
        says: [
            |it, at, [s, _]| fails_unless(it.some(at, s) || it.ends[at]),
            |it, at, [s, t]| fails_unless(it.some(at, t) || s[at] == Verdict::Fails),
        ],
    },
    Rules {
        shapes: ":S sh:property [ sh:path :next ; sh:node :S ] .
            :T sh:or ( [ sh:path :next ; sh:someValue :T ] :S ) .",
        says: [
            |it, at, [s, _]| fails_unless(it.all(at, s)),
            |it, at, [s, t]| fails_unless(it.some(at, t) || s[at] != Verdict::Fails),
        ],
    },
    Rules {
        shapes:
            ":S sh:or ( [ sh:path :next ; sh:someValue :T ] [ sh:path :end ; sh:minCount 1 ] ) .
            :T sh:property [ sh:path :next ; sh:node :S ; sh:minCount 1 ] .",
        says: [
            |it, at, [_, t]| fails_unless(it.some(at, t) || it.ends[at]),
            |it, at, [s, _]| fails_unless(it.all(at, s) && !it.next[at].is_empty()),
        ],
    },
    Rules {
        shapes:
            ":S sh:or ( [ sh:path :next ; sh:someValue :S ] [ sh:path :end ; sh:minCount 1 ] ) ;
                sh:property [ sh:path :end ; sh:minCount 1 ; sh:severity sh:Debug ] .
            :T sh:path :next ; sh:maxCount 1 ; sh:severity sh:Debug ; sh:property :T .",
        says: [
            |it, at, [s, _]| {
                fails_unless(it.some(at, s) || it.ends[at]).min(noted_unless(it.ends[at]))
            },
            |it, at, [_, t]| {
                let worst = it.next[at].iter().map(|&next| t[next]).min();
                noted_unless(it.next[at].len() <= 1).min(worst.unwrap_or(Verdict::Clean))
            },
        ],
    },
];

fn fails_unless(right: bool) -> Verdict {
    if right {
        Verdict::Clean
    } else {
        Verdict::Fails
    }
}

fn noted_unless(right: bool) -> Verdict {
    if right {
        Verdict::Clean
    } else {
        Verdict::Noted
    }
}

impl Small {
    fn some(&self, at: usize, known: &[Verdict]) -> bool {
        let mut next = self.next[at].iter();
        next.any(|&next| known[next] != Verdict::Fails)
    }

    fn all(&self, at: usize, known: &[Verdict]) -> bool {
        let mut next = self.next[at].iter();
        next.all(|&next| known[next] != Verdict::Fails)
    }

    fn known(&self, rules: &Rules) -> Known {
        let nodes = self.ends.len();
        let mut known = [(); 2].map(|()| vec![Verdict::Fails; nodes]);
        // Only `:T` has a negation, of what `:S` says in the end.
        for shapes in [0..1, 0..2] {
            loop {
                let before = known.clone();
                for shape in shapes.clone() {
                    for at in 0..nodes {
                        known[shape][at] = rules.says[shape](self, at, &known);
                    }
                }
                if known == before {
                    break;
                }
            }
        }
        known
    }
}

fn dataset(smalls: &[Small]) -> (IndexedRead, Vec<Vec<TermId>>) {
    let iri = |name: String| NamedNode::new_unchecked(format!("https://e.example/{name}"));
    let node = |graph: usize, at: usize| iri(format!("{graph}-{at}"));
    let [next, end, is] = ["next", "end", "is"].map(|name| iri(name.into()));
    let quad = |s: NamedNode, p: &NamedNode, o: NamedNode| {
        (Quad::new(s, p.clone(), o, GraphName::DefaultGraph), true)
    };
    let mut quads = Vec::new();
    for (graph, small) in smalls.iter().enumerate() {
        // The numbers of the terms follow the order in which they come.
        let nodes = 0..small.ends.len();
        quads.extend(
            nodes
                .clone()
                .map(|at| quad(node(graph, at), &is, node(graph, at))),
        );
        for at in nodes {
            let to = small.next[at].iter();
            quads.extend(to.map(|&to| quad(node(graph, at), &next, node(graph, to))));
            quads.extend(small.ends[at].then(|| quad(node(graph, at), &end, end.clone())));
        }
    }
    let data = Arc::new(IndexedDataset::from_quads(quads));
    let read = IndexedRead::asserted(data, View::Live);
    let number = |graph, at| read.number(&node(graph, at)).unwrap();
    let numbers = smalls.iter().enumerate().map(|(graph, small)| {
        let nodes = 0..small.ends.len();
        nodes.map(|at| number(graph, at)).collect()
    });
    let numbers = numbers.collect();
    (read, numbers)
}

/// Compares what the quick check says with the definition, and does it again with several threads at the same nodes.
fn check(smalls: &[Small]) {
    let (read, numbers) = dataset(smalls);
    RULES.par_iter().for_each(|rules| {
        let known: Vec<_> = smalls.iter().map(|small| small.known(rules)).collect();
        let check = |runner: &Runner<'_>, from: usize, shapes: [usize; 2]| {
            let mut worker = Worker::new(runner.quick);
            for of in shapes {
                let shape = place(runner, ["S", "T"][of]);
                let nodes = numbers.iter().flat_map(|nodes| {
                    let (before, after) = nodes.split_at(from);
                    after.iter().chain(before).copied()
                });
                let mut is_left = vec![false; read.term_count() + 1];
                for (_, nodes) in worker.left(shape, &nodes.collect::<Vec<_>>()) {
                    nodes
                        .iter()
                        .for_each(|it| is_left[it.as_u32() as usize] = true);
                }
                for ((small, nodes), known) in smalls.iter().zip(&numbers).zip(&known) {
                    for (at, (&node, &known)) in nodes.iter().zip(&known[of]).enumerate() {
                        let clean = !is_left[node.as_u32() as usize];
                        let conforms = worker.settled(|it| it.conforms(shape, node));
                        let expected = (known == Verdict::Clean, known != Verdict::Fails);
                        assert_eq!(
                            (clean, conforms),
                            expected,
                            "{at}: {small:?} {}",
                            rules.shapes
                        );
                    }
                }
            }
        };
        let shapes = CompiledShapes::new(&graph(rules.shapes)).unwrap();
        let options = ValidationOptions::default();
        let run = shapes.run(read.clone(), GraphSelector::Default, &options, true);
        let orders = [(0, [1, 0]), (0, [0, 1]), (1, [1, 0]), (2, [0, 1])];
        for (from, shapes) in &orders[..2] {
            run.with(|runner: &Runner<'_>| check(runner, *from, *shapes));
        }
        run.with(|runner: &Runner<'_>| {
            let orders = orders.par_iter();
            orders.for_each(|(from, shapes)| check(runner, *from, *shapes));
        });
    });
}

/// All graphs with so many nodes in which the first one leads to all others.
fn every(nodes: usize) -> impl Iterator<Item = Small> {
    let set = move |bits: u32, first: usize| move |at: &usize| bits >> (first + at) & 1 == 1;
    let ways = move |bits| (0..nodes).map(move |at| (0..nodes).filter(set(bits, at * nodes)));
    let all =
        (0..1 << (nodes * nodes)).map(move |bits| ways(bits).map(Iterator::collect).collect());
    let leads_to_all = move |next: &Vec<Vec<usize>>| {
        let mut found = vec![0];
        let mut at = 0;
        while at < found.len() {
            for to in &next[found[at]] {
                if !found.contains(to) {
                    found.push(*to);
                }
            }
            at += 1;
        }
        found.len() == nodes
    };
    let ends = move |with| (0..nodes).map(|at| set(with, 0)(&at)).collect();
    let with_ends = move |next: Vec<Vec<usize>>| {
        (0..1 << nodes).map(move |with| Small {
            next: next.clone(),
            ends: ends(with),
        })
    };
    all.filter(leads_to_all).flat_map(with_ends)
}

#[test]
fn small_circles_have_the_verdicts_of_the_definition() {
    // With four nodes, the ways from a node to itself and what has no end or several is left out.
    let some = |it: &Small| {
        let ends = it.ends.iter().filter(|it| **it).count();
        ends == 1 && !it.ends[0] && (0..4).all(|at| !it.next[at].contains(&at))
    };
    let smalls: Vec<_> = every(3).chain(every(4).filter(some)).collect();
    println!("{} graphs", smalls.len());
    check(&smalls);
}

fn small() -> impl Strategy<Value = Small> {
    (4..10usize).prop_flat_map(|nodes| {
        let ways = vec((0..nodes, 0..nodes), 0..=2 * nodes);
        let ends = vec(0..nodes, 0..3);
        (ways, ends).prop_map(move |(ways, with)| {
            let mut next = vec![Vec::new(); nodes];
            for (from, to) in ways {
                if !next[from].contains(&to) {
                    next[from].push(to);
                }
            }
            let ends = (0..nodes).map(|at| with.contains(&at)).collect();
            Small { next, ends }
        })
    })
}

#[test]
fn larger_circles_have_the_verdicts_of_the_definition() {
    proptest!(config(20), |(smalls in vec(small(), 1..200))| check(&smalls));
}
