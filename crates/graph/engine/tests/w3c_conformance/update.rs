use std::collections::BTreeSet;
use std::path::Path;

use mere::query::{IndexedDataset, UpdateOptions, UpdateStep, sparql_update_on};
use mere::session::ChangeSet;
use oxrdf::{Dataset, NamedNode, QuadRef};

use crate::manifest::{Entry, Store, test_base};
use crate::rdf::isomorphic;
use crate::report::Outcome;
use crate::sparql::Loader;

type State = (Dataset, BTreeSet<String>);

fn load_store(root: &Path, store: &Store, load: Loader) -> Result<State, String> {
    let mut all = Dataset::new();
    let mut names = BTreeSet::new();
    for path in &store.data {
        load(root, path, false)?.iter().for_each(|quad| {
            all.insert(quad);
        });
    }
    for (name, path) in &store.graphs {
        let graph = NamedNode::new(name).map_err(|e| e.to_string())?;
        for quad in load(root, path, false)?.iter() {
            let moved = QuadRef::new(quad.subject, quad.predicate, quad.object, graph.as_ref());
            all.insert(moved);
        }
        names.insert(graph.to_string());
    }
    Ok((all, names))
}

fn run(root: &Path, e: &Entry, load: Loader) -> Result<(), String> {
    let request = e
        .parts
        .get("request")
        .and_then(|paths| paths.first())
        .ok_or("no request in the manifest entry")?;
    let text = std::fs::read_to_string(request).map_err(|err| err.to_string())?;
    let before = load_store(root, &e.before, load)?;
    let after = load_store(root, &e.after, load)?;
    let rows = before.0.iter().map(|quad| (quad.into_owned(), true));
    let options = UpdateOptions {
        base_iri: Some(test_base(root, request)),
        ..UpdateOptions::default()
    };
    let mut step = sparql_update_on(IndexedDataset::from_quads(rows), &text, options)
        .map_err(|err| err.to_string())?;
    let set = loop {
        match step {
            UpdateStep::Ready(set) => break set,
            UpdateStep::Needs(paused) => {
                let offline = Err("the suite runs offline".to_string());
                step = paused.resume(offline).map_err(|err| err.to_string())?;
            },
        }
    };
    judge(before, &set, after)
}

fn judge(before: State, set: &ChangeSet, after: State) -> Result<(), String> {
    let (mut state, mut names) = before;
    let (want, want_names) = after;
    for quad in &set.withdrawn {
        if !state.remove(quad) {
            return Err(format!("withdrew a statement that is not there: {quad}"));
        }
    }
    for quad in &set.asserted {
        if !state.insert(quad) {
            return Err(format!("asserted a statement twice: {quad}"));
        }
    }
    names.extend(set.graphs_created.iter().map(ToString::to_string));
    for name in &set.graphs_dropped {
        names.remove(&name.to_string());
    }
    if names != want_names {
        return Err(format!("graphs are {names:?}, expected {want_names:?}"));
    }
    if isomorphic(state, want) {
        Ok(())
    } else {
        Err("the store differs from the expected one".into())
    }
}

pub(crate) fn update_control(root: &Path, entries: &[Entry], load: Loader) {
    let updates: Vec<&Entry> = entries
        .iter()
        .filter(|e| e.kinds.iter().any(|kind| kind == "UpdateEvaluationTest"))
        .collect();
    let untouched = |e: &&&Entry| {
        let states = load_store(root, &e.before, load)
            .and_then(|before| Ok((before, load_store(root, &e.after, load)?)));
        states.is_ok_and(|(before, after)| judge(before, &ChangeSet::default(), after).is_ok())
    };
    let idle = updates.iter().filter(untouched).count();
    println!(
        "CONTROL\tupdate\t{idle} of {} tests also pass when nothing is changed",
        updates.len()
    );
    assert!(
        idle * 2 <= updates.len(),
        "the update rows prove too little"
    );
}

pub(crate) fn update_eval(root: &Path, e: &Entry, load: Loader) -> Outcome {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(root, e, load))) {
        Ok(Ok(())) => Outcome::Pass,
        Ok(Err(reason)) => Outcome::Fail(reason),
        Err(_) => Outcome::Fail("the update panicked".into()),
    }
}
