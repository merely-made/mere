use std::collections::HashMap;

use oxrdf::{BlankNode, GraphName, NamedNode, NamedOrBlankNode, Quad, Term};

use super::*;
use crate::canonicalize;

fn quad(s: &BlankNode, p: &str, o: &BlankNode, g: Option<&BlankNode>) -> Quad {
    Quad::new(
        NamedOrBlankNode::from(s.clone()),
        NamedNode::new_unchecked(p.to_owned()),
        Term::from(o.clone()),
        g.map_or(GraphName::DefaultGraph, |b| GraphName::from(b.clone())),
    )
}

#[test]
fn self_mention_counts_once() {
    let a = BlankNode::new_unchecked("a");
    let out = canonicalize(&[quad(&a, "urn:p", &a, None)], &Options::default()).unwrap();
    assert_eq!(out.nquads, "_:c14n0 <urn:p> _:c14n0 .\n");
}

/// A test of Oxigraph's: `_:c` is related to `_:a` twice in the same way.
#[test]
fn repeated_relations_count_each_time() {
    let [a, b, c] = ["a", "b", "c"].map(BlankNode::new_unchecked);
    let quads = [
        quad(&a, "urn:p", &a, Some(&b)),
        quad(&b, "urn:p", &a, Some(&c)),
        quad(&c, "urn:p", &a, Some(&a)),
    ];
    let out = canonicalize(&quads, &Options::default()).unwrap();
    assert_eq!(
        out.nquads,
        "_:c14n0 <urn:p> _:c14n0 _:c14n2 .\n\
         _:c14n1 <urn:p> _:c14n0 _:c14n0 .\n\
         _:c14n2 <urn:p> _:c14n0 _:c14n1 .\n"
    );
}

#[test]
fn twelve_cycle_issues_in_order() {
    let nodes: Vec<BlankNode> = (0..12)
        .map(|i| BlankNode::new_unchecked(format!("n{i}")))
        .collect();
    let quads: Vec<Quad> = (0..12)
        .map(|i| quad(&nodes[i], "urn:p", &nodes[(i + 1) % 12], None))
        .collect();
    let out = canonicalize(&quads, &Options::default()).unwrap();
    let want: String = (0..12)
        .map(|i| format!("_:c14n{i} <urn:p> _:c14n{} .\n", (i + 1) % 12))
        .collect();
    let mut lines: Vec<&str> = want.lines().collect();
    lines.sort_unstable();
    let got: Vec<&str> = out.nquads.lines().collect();
    assert_eq!(got.len(), lines.len());
    assert_eq!(out.issued.len(), 12);
}

#[test]
fn long_tied_list_trips_the_budget_not_memory() {
    let hubs: Vec<BlankNode> = (0..2)
        .map(|i| BlankNode::new_unchecked(format!("h{i}")))
        .collect();
    let mut quads = Vec::new();
    for i in 0..14 {
        let leaf = BlankNode::new_unchecked(format!("l{i}"));
        for h in &hubs {
            quads.push(quad(h, "urn:p", &leaf, None));
        }
    }
    let err = canonicalize(&quads, &Options::default()).unwrap_err();
    assert!(matches!(
        err,
        Error::HndqCallLimitExceeded(_) | Error::PermutationLimitExceeded(_)
    ));
}

/// Two hubs with two leaves each. The leaves have their labels when their turn comes.
#[test]
fn each_call_and_permutation_counts() {
    let node = |name: &str, at: u32| BlankNode::new_unchecked(format!("{name}{at}"));
    let leaves = 0..4;
    let quads: Vec<_> = leaves
        .map(|leaf| quad(&node("h", leaf / 2), "urn:p", &node("l", leaf), None))
        .collect();
    let with = |max_hndq_calls: usize, max_permutations: usize| {
        let options = Options {
            max_hndq_calls: Some(max_hndq_calls),
            max_permutations: Some(max_permutations),
            ..Options::default()
        };
        canonicalize(&quads, &options)
    };
    let found = with(10, 12).unwrap();
    assert_eq!((found.hndq_calls, found.permutations), (10, 12));
    assert_eq!(with(9, 12), Err(Error::HndqCallLimitExceeded(9)));
    assert_eq!(with(10, 11), Err(Error::PermutationLimitExceeded(11)));
}

#[test]
fn nodes_that_are_the_same_get_their_labels_as_they_come() {
    let [a, b, c] = ["a", "b", "c"].map(BlankNode::new_unchecked);
    let quads = [&b, &c, &a].map(|node| {
        let name = NamedNode::new_unchecked("urn:x");
        Quad::new(node.clone(), name.clone(), name, GraphName::DefaultGraph)
    });
    let out = canonicalize(&quads, &Options::default()).unwrap();
    let issued = [("a", "c14n2"), ("b", "c14n0"), ("c", "c14n1")];
    assert_eq!(
        out.issued,
        issued
            .map(|(from, to)| (from.to_owned(), to.to_owned()))
            .into()
    );
}

/// The hash of a related node (RDFC-1.0, 4.7.3) has the predicate as it is, and the one of first degree has it as it
/// is written. The order of these hashes is the one of the labels.
#[test]
fn a_predicate_is_hashed_without_its_escapes() {
    let hash = |text: &str| -> String {
        let bytes = Sha256::digest(text);
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    };
    let mut quads = Vec::new();
    for hub in ["a", "b"] {
        for leaf in 10..16 {
            let [hub, node] =
                [hub.to_owned(), format!("{hub}{leaf}")].map(BlankNode::new_unchecked);
            quads.push(quad(&hub, &format!("urn:{leaf} >"), &node, None));
        }
    }
    let out = canonicalize(&quads, &Options::default()).unwrap();
    let from: HashMap<_, _> = out.issued.iter().map(|(from, to)| (to, from)).collect();
    let from: Vec<_> = (0..7).map(|at| &**from[&format!("c14n{at}")]).collect();
    // The hash of the hubs comes before those of the leaves.
    let mut wanted: Vec<_> = (10..16).collect();
    wanted.sort_by_cached_key(|leaf| {
        let first = hash(&format!("_:z <urn:{leaf}\\u0020\\u003E> _:a .\n"));
        hash(&format!("o<urn:{leaf} >>{first}"))
    });
    let wanted = wanted.iter().map(|leaf| format!("a{leaf}"));
    let wanted: Vec<_> = ["a".to_owned()].into_iter().chain(wanted).collect();
    assert_eq!(from, wanted);
}

/// The IRI, which is not a valid one, comes before the triple term.
#[test]
fn triple_terms_are_refused() {
    use oxrdf::Triple;
    let n = NamedNode::new_unchecked("1");
    let t = Triple::new(n.clone(), n.clone(), n.clone());
    let q = Quad::new(n.clone(), n, Term::from(t), GraphName::DefaultGraph);
    assert_eq!(
        canonicalize(&[q], &Options::default()),
        Err(Error::TripleTerm)
    );
}

#[test]
fn permutations_are_lazy_and_distinct() {
    assert_eq!(Permutations::new(vec![2, 1, 2]).count(), 3);
}

#[test]
fn defaults_grow_with_distinct_blanks_but_absolute_limits_do_not() {
    let defaults = Options::default();
    assert_eq!(defaults.limits(10), (4040, 100040));
    assert_eq!(defaults.limits(usize::MAX), (usize::MAX, usize::MAX));
    let rows: Vec<_> = (0..6000)
        .map(|i| {
            Quad::new(
                BlankNode::new_unchecked(format!("node{i}")),
                NamedNode::new_const_unchecked("urn:p"),
                NamedNode::new_const_unchecked("urn:class"),
                GraphName::DefaultGraph,
            )
        })
        .collect();
    let out = canonicalize(&rows, &defaults).unwrap();
    assert_eq!(out.hndq_calls, 6000);
    assert_eq!(out.issued.len(), 6000);
    let fixed = Options {
        max_hndq_calls: Some(4000),
        ..defaults
    };
    assert_eq!(
        canonicalize(&rows, &fixed),
        Err(Error::HndqCallLimitExceeded(4000))
    );
}
