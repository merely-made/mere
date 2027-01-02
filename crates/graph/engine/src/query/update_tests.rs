use std::collections::BTreeSet;

use oxrdf::{Dataset, Literal};
use proptest::prelude::*;

use super::*;

fn node(local: &str) -> NamedNode {
    NamedNode::new(format!("http://e/{local}")).unwrap()
}

fn graph(local: &str) -> GraphName {
    if local.is_empty() {
        GraphName::DefaultGraph
    } else {
        node(local).into()
    }
}

fn quad(s: &str, p: &str, o: &str, g: &str) -> Quad {
    Quad::new(node(s), node(p), node(o), graph(g))
}

fn dataset(quads: &[Quad]) -> Arc<IndexedDataset> {
    let rows = quads.iter().map(|quad| (quad.clone(), true));
    Arc::new(IndexedDataset::from_quads(rows))
}

fn options() -> UpdateOptions {
    UpdateOptions {
        base_iri: Some("http://e/".into()),
        ..UpdateOptions::default()
    }
}

fn start(quads: &[Quad], update: &str) -> Result<UpdateStep, UpdateError> {
    sparql_update_on(dataset(quads), update, options())
}

fn ready(step: UpdateStep) -> ChangeSet {
    match step {
        UpdateStep::Ready(changes) => changes,
        UpdateStep::Needs(paused) => panic!("still waiting for {:?}", paused.request()),
    }
}

fn paused(step: UpdateStep) -> Box<PausedUpdate> {
    match step {
        UpdateStep::Needs(paused) => paused,
        UpdateStep::Ready(changes) => panic!("nothing to load, {changes:?}"),
    }
}

fn changes(quads: &[Quad], update: &str) -> ChangeSet {
    ready(start(quads, update).unwrap())
}

#[test]
fn transfers_check_the_source_before_touching_the_destination() {
    let held = [quad("a", "p", "b", "dest")];
    for op in ["COPY", "ADD", "MOVE"] {
        for dest in ["GRAPH <dest>", "GRAPH <new>", "DEFAULT"] {
            let pair = format!("GRAPH <absent> TO {dest}");
            assert_eq!(
                start(&held, &format!("{op} {pair}")).unwrap_err(),
                UpdateError::GraphMissing(node("absent"))
            );
            assert!(changes(&held, &format!("{op} SILENT {pair}")).is_empty());
        }
        assert!(changes(&held, &format!("{op} GRAPH <absent> TO GRAPH <absent>")).is_empty());
        let set = changes(
            &held,
            &format!("CREATE GRAPH <empty>; {op} GRAPH <empty> TO GRAPH <dest>"),
        );
        assert_eq!(
            set.withdrawn.as_slice(),
            if op == "ADD" { &[][..] } else { &held }
        );
        assert_eq!(set.graphs_created.is_empty(), op == "MOVE");
        assert!(set.graphs_dropped.is_empty());
        let set = changes(&held, &format!("{op} DEFAULT TO GRAPH <new>"));
        assert_eq!(set.graphs_created, [NamedOrBlankNode::from(node("new"))]);
    }
}

#[test]
fn each_operation_sees_the_ones_before_it() {
    let set = changes(
        &[quad("a", "p", "b", "")],
        "INSERT DATA { <c> <p> <d> };
         INSERT { ?s <q> ?o } WHERE { ?s <p> ?o };
         DELETE DATA { <c> <p> <d> };
         DELETE WHERE { <a> ?p ?o }",
    );
    assert_eq!(set.asserted, [quad("c", "q", "d", "")]);
    assert_eq!(set.withdrawn, [quad("a", "p", "b", "")]);
}

#[test]
fn a_prologue_can_stand_before_each_operation() {
    let write =
        "INSERT { ?s :p ?o } WHERE { ?s ?p ?name BIND(IRI(STRAFTER(STR(?name), 'e/')) AS ?o) }";
    let set = changes(
        &[quad("s", "name", "o", "")],
        &format!(
            "PREFIX : <http://e/one/> {write} ;
             DELETE DATA {{ <s> <name> <o> }} ;
             BASE <http://e/two/> PREFIX : <x/> DELETE {{ ?s ?p ?o }} INSERT {{ ?s :p ?new }}
             WHERE {{ ?s ?p ?o BIND(IRI('new') AS ?new) }} ;"
        ),
    );
    assert_eq!(set.withdrawn, [quad("s", "name", "o", "")]);
    assert_eq!(set.asserted, [quad("s", "two/x/p", "two/new", "")]);
}

#[test]
fn changes_that_cancel_out_are_not_reported() {
    let held = [quad("a", "p", "b", "g")];
    for update in [
        "DELETE DATA { GRAPH <g> { <a> <p> <b> } }; INSERT DATA { GRAPH <g> { <a> <p> <b> } }",
        "INSERT DATA { <x> <p> <y> }; DELETE DATA { <x> <p> <y> }",
        "DELETE { GRAPH ?g { ?s ?p ?o } } INSERT { GRAPH ?g { ?s ?p ?o } }
         WHERE { GRAPH ?g { ?s ?p ?o } }",
        "INSERT DATA { GRAPH <g> { <a> <p> <b> } }",
        "CREATE GRAPH <new>; DROP GRAPH <new>",
        "MOVE GRAPH <g> TO GRAPH <h>; MOVE GRAPH <h> TO GRAPH <g>",
    ] {
        assert!(changes(&held, update).is_empty(), "{update}");
    }
}

#[test]
fn a_change_reads_the_state_before_its_own_operation() {
    let value = |n: i32| {
        Quad::new(
            node("a"),
            node("p"),
            Literal::from(n),
            GraphName::DefaultGraph,
        )
    };
    let set = changes(
        &[value(1), value(2)],
        "DELETE { ?s <p> ?o } INSERT { ?s <p> ?next } WHERE { ?s <p> ?o BIND(?o + 1 AS ?next) }",
    );
    assert_eq!(set.asserted, [value(3)]);
    assert_eq!(set.withdrawn, [value(1)]);
}

#[test]
fn a_load_pauses_the_update_and_the_rest_runs_on_what_came_back() {
    let label = BlankNode::new("shared").unwrap();
    let held = Quad::new(label.clone(), node("p"), node("b"), GraphName::DefaultGraph);
    let update = "LOAD <doc> INTO GRAPH <g>;
                  INSERT { ?s <q> ?o } WHERE { GRAPH <g> { ?s <p> ?o } }";
    let step = paused(start(std::slice::from_ref(&held), update).unwrap());
    assert_eq!(
        step.request(),
        &LoadRequest {
            source: node("doc"),
            destination: graph("g"),
            silent: false,
        }
    );
    let set = ready(step.resume(Ok(vec![held])).unwrap());
    assert_eq!(set.graphs_created, [NamedOrBlankNode::from(node("g"))]);
    let [loaded, copied] = &set.asserted[..] else {
        panic!("{:?}", set.asserted);
    };
    let (loaded, copied) = if loaded.predicate == node("p") {
        (loaded, copied)
    } else {
        (copied, loaded)
    };
    assert_eq!(loaded.graph_name, graph("g"));
    assert_eq!(copied.subject, loaded.subject);
    assert_ne!(
        loaded.subject,
        NamedOrBlankNode::from(label),
        "a document's labels are its own"
    );
}

#[test]
fn a_failed_load_stops_the_update_unless_it_is_silent() {
    let refused = || Err("offline".to_string());
    let error = paused(start(&[], "LOAD <doc>").unwrap())
        .resume(refused())
        .unwrap_err();
    assert_eq!(
        error,
        UpdateError::Load {
            source: node("doc"),
            reason: "offline".into(),
        }
    );
    let named = Ok(vec![quad("a", "p", "b", "own")]);
    assert!(
        paused(start(&[], "LOAD <doc>").unwrap())
            .resume(named)
            .is_err()
    );
    let step = start(&[], "LOAD SILENT <doc>; INSERT DATA { <a> <p> <b> }").unwrap();
    let set = ready(paused(step).resume(refused()).unwrap());
    assert_eq!(set.asserted, [quad("a", "p", "b", "")]);
}

#[test]
fn a_graph_exists_until_it_is_dropped() {
    let held = [quad("a", "p", "b", "g")];
    let missing = |update: &str| start(&held, update).unwrap_err();
    assert_eq!(
        missing("CREATE GRAPH <g>"),
        UpdateError::GraphExists(node("g"))
    );
    assert_eq!(
        missing("CLEAR GRAPH <h>"),
        UpdateError::GraphMissing(node("h"))
    );
    assert_eq!(
        missing("DROP GRAPH <g>; DROP GRAPH <g>"),
        UpdateError::GraphMissing(node("g"))
    );
    assert!(
        changes(
            &held,
            "CREATE SILENT GRAPH <g>; CLEAR SILENT GRAPH <h>; DROP SILENT GRAPH <h>",
        )
        .is_empty()
    );

    let cleared = changes(&held, "CLEAR GRAPH <g>; CREATE GRAPH <new>");
    assert_eq!(cleared.withdrawn, held);
    assert_eq!(
        cleared.graphs_created,
        [NamedOrBlankNode::from(node("new"))]
    );
    assert!(cleared.graphs_dropped.is_empty(), "a cleared graph remains");

    let dropped = changes(&held, "DROP ALL; INSERT DATA { GRAPH <h> { <a> <p> <b> } }");
    assert_eq!(dropped.graphs_created, [NamedOrBlankNode::from(node("h"))]);
    assert_eq!(dropped.graphs_dropped, [NamedOrBlankNode::from(node("g"))]);

    let seen = changes(
        &held,
        "CREATE GRAPH <new>; CLEAR GRAPH <g>; INSERT { ?g <is> <here> } WHERE { GRAPH ?g {} }",
    );
    let seen: BTreeSet<_> = seen.asserted.iter().map(ToString::to_string).collect();
    let names = ["g", "new"].map(|name| quad(name, "is", "here", "").to_string());
    assert_eq!(seen, BTreeSet::from(names));
}

#[test]
fn blank_nodes_in_data_are_new_each_time() {
    let label = BlankNode::new("x").unwrap();
    let held = Quad::new(label, node("p"), node("b"), GraphName::DefaultGraph);
    let set = changes(
        std::slice::from_ref(&held),
        "INSERT DATA { _:x <p> <b> . _:x <q> <<( _:x <p> _:x )>> }",
    );
    let subjects: BTreeSet<_> = set.asserted.iter().map(|q| q.subject.to_string()).collect();
    assert_eq!((set.asserted.len(), subjects.len()), (2, 1));
    assert!(!subjects.contains(&held.subject.to_string()));
    let Some(Term::Triple(term)) = set
        .asserted
        .iter()
        .map(|q| &q.object)
        .find(|object| object.is_triple())
    else {
        panic!("{:?}", set.asserted);
    };
    assert!(subjects.contains(&term.subject.to_string()));
    assert_eq!(term.object.to_string(), term.subject.to_string());
}

#[test]
fn an_update_stops_at_its_limit_or_when_cancelled() {
    let held = [quad("a", "p", "b", ""), quad("b", "p", "c", "")];
    let limited = |limit, update| {
        let options = UpdateOptions {
            max_changes: Some(limit),
            ..options()
        };
        sparql_update_on(dataset(&held), update, options)
    };
    let copy = "INSERT { ?s <q> ?o } WHERE { ?s <p> ?o }";
    assert_eq!(ready(limited(2, copy).unwrap()).asserted.len(), 2);
    assert_eq!(
        limited(1, copy).unwrap_err(),
        UpdateError::TooManyChanges(1)
    );
    assert_eq!(
        limited(1, "CLEAR ALL").unwrap_err(),
        UpdateError::TooManyChanges(1)
    );

    let token = CancellationToken::new();
    token.cancel();
    let options = UpdateOptions {
        cancellation: Some(token),
        ..options()
    };
    assert_eq!(
        sparql_update_on(dataset(&held), copy, options).unwrap_err(),
        UpdateError::Cancelled
    );
}

#[derive(Clone, Debug)]
enum Op {
    Insert(Vec<Quad>),
    Delete(Vec<Quad>),
    Clear(&'static str),
    Copy(&'static str, &'static str),
}

impl Op {
    fn text(&self) -> String {
        let data = |quads: &[Quad]| {
            quads
                .iter()
                .map(|q| {
                    let triple = format!("{} {} {}", q.subject, q.predicate, q.object);
                    match &q.graph_name {
                        GraphName::DefaultGraph => format!("{triple} . "),
                        name => format!("GRAPH {name} {{ {triple} }} "),
                    }
                })
                .collect::<String>()
        };
        let place = |g: &str| {
            if g.is_empty() {
                "DEFAULT".to_string()
            } else {
                format!("GRAPH <{g}>")
            }
        };
        match self {
            Self::Insert(quads) => format!("INSERT DATA {{ {} }}", data(quads)),
            Self::Delete(quads) => format!("DELETE DATA {{ {} }}", data(quads)),
            Self::Clear(g) => format!("CLEAR SILENT {}", place(g)),
            Self::Copy(from, to) => format!("COPY SILENT {} TO {}", place(from), place(to)),
        }
    }

    fn apply(&self, model: &mut Dataset, declared: &mut HashSet<GraphName>) {
        match self {
            Self::Insert(quads) => quads.iter().for_each(|q| {
                declared.insert(q.graph_name.clone());
                model.insert(q.clone());
            }),
            Self::Delete(quads) => quads.iter().for_each(|q| {
                model.remove(q);
            }),
            Self::Clear(g) => {
                let name = graph(g);
                let kept = model.iter().filter(|q| q.graph_name != name);
                *model = kept.collect();
            },
            Self::Copy(from, to) if from != to => {
                if !declared.contains(&graph(from)) {
                    return;
                }
                declared.insert(graph(to));
                Self::Clear(to).apply(model, declared);
                let (from, to) = (graph(from), graph(to));
                let copied: Vec<Quad> = model
                    .iter()
                    .filter(|q| q.graph_name == from)
                    .map(|q| Quad {
                        graph_name: to.clone(),
                        ..q
                    })
                    .collect();
                model.extend(copied);
            },
            Self::Copy(..) => {},
        }
    }
}

fn some_graph() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec!["", "g", "h"])
}

fn some_quads() -> impl Strategy<Value = Vec<Quad>> {
    let names = || prop::sample::select(vec!["a", "b", "c"]);
    prop::collection::vec((names(), names(), some_graph()), 0..5).prop_map(|rows| {
        rows.into_iter()
            .map(|(s, o, g)| quad(s, "p", o, g))
            .collect()
    })
}

fn some_op() -> impl Strategy<Value = Op> {
    prop_oneof![
        some_quads().prop_map(Op::Insert),
        some_quads().prop_map(Op::Delete),
        some_graph().prop_map(Op::Clear),
        (some_graph(), some_graph()).prop_map(|(from, to)| Op::Copy(from, to)),
    ]
}

proptest! {
    #[test]
    fn a_request_changes_what_its_operations_change_one_by_one(
        held in some_quads(),
        ops in prop::collection::vec(some_op(), 0..8),
    ) {
        let before: Dataset = held.iter().cloned().collect();
        let mut expected = before.clone();
        let mut declared = held.iter().map(|q|q.graph_name.clone()).chain([GraphName::DefaultGraph]).collect(); ops.iter().for_each(|op| op.apply(&mut expected,&mut declared));
        let request: Vec<String> = ops.iter().map(Op::text).collect();
        let set = changes(&held, &request.join(";\n"));

        let mut after = before.clone();
        for quad in &set.withdrawn {
            prop_assert!(after.remove(quad), "withdrew an absent {quad}");
        }
        for quad in &set.asserted {
            prop_assert!(after.insert(quad.clone()), "asserted a present {quad}");
        }
        prop_assert_eq!(after, expected);
    }
}
