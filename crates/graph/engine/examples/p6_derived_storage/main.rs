// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Engine split D143 F-M4. Compare physical storage at a pinned revision.

mod controls;
mod store;

use std::collections::HashSet;
use std::hint::black_box;
use std::time::{Duration, Instant};

use oxrdf::{NamedNode, Term};
use quadstore::{Dictionary, Quad, TermId, View};
use spareval::{QueryEvaluator, QueryResults};
use spargebra::{Query, SparqlParser};
use store::{LayerKey, LiveRead, Pattern, QueryRead, TwoIndexes, one_asserted, one_index};

const NODES: usize = 100_000;
const SAMPLES: usize = 11;
const LINK: &str = "urn:p6:link";
const RULE: [u8; 32] = [0xA3; 32]; // A fixed digest identity for the fixture rule.

#[derive(Clone, Copy)]
struct Rule {
    link: TermId,
    basis: [TermId; 2],
}

impl Rule {
    fn infer(self, asserted: &[Quad]) -> HashSet<Quad> {
        // Each still-held witness independently entails the conclusion.
        asserted
            .iter()
            .filter(|quad| self.basis.contains(&quad.predicate))
            .map(|&quad| Quad {
                predicate: self.link,
                ..quad
            })
            .collect()
    }
}

struct Fixture {
    terms: Dictionary<Term>,
    held: Vec<Quad>,
    history: Vec<Quad>,
    rule: Rule,
}

fn iri(terms: &mut Dictionary<Term>, value: &str) -> TermId {
    terms.intern(NamedNode::new(value).expect("fixture IRI").into())
}

fn fixture(derive_every: usize) -> Fixture {
    let mut terms = Dictionary::new();
    let nodes: Vec<_> = (0..NODES)
        .map(|node| iri(&mut terms, &format!("urn:p6:node:{node}")))
        .collect();
    let rule = Rule {
        link: iri(&mut terms, LINK),
        basis: [
            iri(&mut terms, "urn:p6:basis-a"),
            iri(&mut terms, "urn:p6:basis-b"),
        ],
    };
    let metadata =
        ["kind", "source", "stamp", "span"].map(|name| iri(&mut terms, &format!("urn:p6:{name}")));
    let metadata_graph = iri(&mut terms, "urn:p6:metadata-graph");
    let history_graph = iri(&mut terms, "urn:p6:history-graph");
    let mut held = Vec::new();
    let mut history = Vec::with_capacity(NODES);
    for (i, &subject) in nodes.iter().enumerate() {
        let target = |distance| nodes[(i + distance) % NODES];
        for distance in [1, 2, 4] {
            held.push(Quad::in_default_graph(subject, rule.link, target(distance)));
        }
        for predicate in metadata {
            held.push(Quad {
                subject,
                predicate,
                object: target(1),
                graph: metadata_graph,
            });
        }
        history.push(Quad {
            subject,
            predicate: rule.link,
            object: target(8),
            graph: history_graph,
        });
        if i.is_multiple_of(derive_every) {
            let object = target(if (i / derive_every).is_multiple_of(2) {
                1
            } else {
                8
            });
            held.push(Quad::in_default_graph(subject, rule.basis[0], object));
            if (i / derive_every).is_multiple_of(3) {
                held.push(Quad::in_default_graph(subject, rule.basis[1], object));
            }
        }
    }
    Fixture {
        terms,
        held,
        history,
        rule,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Scan {
    rows: usize,
    sum: u64,
}

fn scan<'a>(quads: impl Iterator<Item = &'a Quad>) -> Scan {
    let mut result = Scan::default();
    for quad in quads {
        let quad = black_box(quad);
        result.rows += 1;
        let [subject, predicate, object, graph] =
            [quad.subject, quad.predicate, quad.object, quad.graph]
                .map(|id| u64::from(id.as_u32()));
        let value = subject.wrapping_mul(31) ^ (predicate << 17) ^ (object << 9) ^ (graph << 32);
        result.sum = result.sum.wrapping_add(value);
    }
    result
}

fn two_hop<'a>(
    parsed: &Query,
    store: impl LiveRead<'a> + 'a,
    terms: &'a Dictionary<Term>,
) -> usize {
    let results = QueryEvaluator::new()
        .prepare(parsed)
        .execute(QueryRead {
            store,
            terms,
            transient: Default::default(),
        })
        .expect("fixture query evaluates");
    let QueryResults::Solutions(rows) = results else {
        panic!("expected SELECT")
    };
    let mut count = 0;
    for row in rows {
        black_box(row.expect("query result"));
        count += 1;
    }
    count
}

fn expected_two_hop(quads: &HashSet<Quad>, predicate: TermId) -> usize {
    let mut incoming = vec![0_usize; NODES + 1];
    let mut outgoing = vec![0_usize; NODES + 1];
    for quad in quads {
        if quad.predicate == predicate && quad.graph.is_default_graph() {
            incoming[quad.object.as_u32() as usize] += 1;
            outgoing[quad.subject.as_u32() as usize] += 1;
        }
    }
    incoming.into_iter().zip(outgoing).map(|(i, o)| i * o).sum()
}

fn timed<T>(work: impl FnOnce() -> T) -> (Duration, T) {
    let started = Instant::now();
    let result = black_box(work());
    (started.elapsed(), result)
}

fn sample<T: Copy + Eq + std::fmt::Debug>(work: impl Fn() -> T, expected: T) -> Duration {
    let (elapsed, result) = timed(work);
    assert_eq!(result, expected);
    elapsed
}

fn ms(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

fn measure<T: Copy + Eq + std::fmt::Debug>(
    label: &str,
    expected: T,
    one: impl Fn() -> T,
    two: impl Fn() -> T,
) {
    let mut one_times = Vec::with_capacity(SAMPLES);
    let mut two_times = Vec::with_capacity(SAMPLES);
    let mut paired_ratios = Vec::with_capacity(SAMPLES);
    let mut one_wins = 0;
    for pair in 0..SAMPLES + 2 {
        let one_sample = || sample(&one, expected);
        let two_sample = || sample(&two, expected);
        let (one_elapsed, two_elapsed) = if pair % 2 == 0 {
            (one_sample(), two_sample())
        } else {
            let two_elapsed = two_sample();
            (one_sample(), two_elapsed)
        };
        if pair >= 2 {
            one_times.push(one_elapsed);
            two_times.push(two_elapsed);
            paired_ratios.push(ms(two_elapsed) / ms(one_elapsed));
            one_wins += usize::from(one_elapsed < two_elapsed);
        }
    }
    one_times.sort_unstable();
    two_times.sort_unstable();
    paired_ratios.sort_unstable_by(f64::total_cmp);
    let summarize = |times: &[Duration]| {
        let [median, min, max] = [times[SAMPLES / 2], times[0], times[SAMPLES - 1]].map(ms);
        format!("{median:.3} [{min:.3}, {max:.3}]")
    };
    let ratio = ms(two_times[SAMPLES / 2]) / ms(one_times[SAMPLES / 2]);
    println!(
        "{label}: output {expected:?}; one {} ms; two {} ms; two/one {ratio:.3}x; paired median {:.3}x; one faster {one_wins}/{SAMPLES}",
        summarize(&one_times),
        summarize(&two_times),
        paired_ratios[SAMPLES / 2],
    );
}

fn benchmark_case(derive_every: usize, parsed: &Query) {
    let Fixture {
        terms,
        held,
        history,
        rule,
    } = fixture(derive_every);
    let derived = rule.infer(&held);
    let key: LayerKey = (RULE, 1);
    let one = one_index(&held, &history, &derived);
    let two = TwoIndexes::build(key, &held, &history, &derived);
    let pair = two.open(key).expect("matching digest and revision");
    let mut expected: HashSet<_> = held.iter().copied().collect();
    let asserted_count = expected.len();
    expected.extend(derived.iter().copied());
    let scan_expected = scan(expected.iter());
    let hop_expected = expected_two_hop(&expected, rule.link);
    let pattern = Pattern::default();
    assert_eq!(
        one_asserted(&one, pattern, View::Live).count(),
        asserted_count
    );
    assert_eq!(
        one_asserted(&one, pattern, View::History).count(),
        asserted_count + history.len()
    );
    assert!(controls::exact(&expected, one.rows(pattern)));
    assert!(controls::exact(&expected, pair.rows(pattern)));
    let overlap = asserted_count + derived.len() - expected.len();
    println!(
        "derive_every={derive_every}, nodes={NODES}, asserted={asserted_count}, history={}, derived={}, overlap={overlap}, stored one={}, stored two={}",
        history.len(),
        derived.len(),
        one.len(),
        pair.asserted.len() + pair.derived.len()
    );
    println!(
        "index capacity bytes: one={}, two={}",
        one.memory_bytes(),
        pair.asserted.memory_bytes() + pair.derived.memory_bytes()
    );
    drop(expected);
    measure(
        "two-hop SPARQL",
        hop_expected,
        || two_hop(parsed, &one, &terms),
        || two_hop(parsed, pair, &terms),
    );
    measure(
        "full scan",
        scan_expected,
        || scan((&one).rows(pattern)),
        || scan(pair.rows(pattern)),
    );
}

fn main() {
    controls::run();
    match std::env::args().nth(1).as_deref() {
        Some("--check") => return,
        Some(other) => panic!("unknown argument {other}"),
        None => {},
    }
    let parsed = SparqlParser::new()
        .parse_query(&format!(
            "SELECT ?start ?end WHERE {{ ?start <{LINK}> ?middle . ?middle <{LINK}> ?end . }}"
        ))
        .expect("fixture query parses");
    println!(
        "2 warm-up pairs; {SAMPLES} measured pairs; alternating layout order; median [min, max]"
    );
    for derive_every in [100, 1] {
        benchmark_case(derive_every, &parsed);
    }
}
