//! What comes back from a server.

use std::time::Duration;

use mere::acquire::remote::{Request, Response};
use mere::dataset::IndexedRead;
use mere::query::{
    Answer, CancellationToken, Ended, FederatedError, FederatedStep, Limit, QueryError, View,
    sparql_federated_on,
};
use sparesults::QueryResultsFormat;

use super::stand_in::World;
use super::{ONE, PREFIXES, TWO, ask, carried_out, dataset, granted, rows, sent, world};

const HERE: &str = r#":a :name "A" . :b :name "B" ."#;
const QUERY: &str = "SELECT * { ?s :name ?name SERVICE one:sparql { ?x :called ?name } }";

fn json(columns: &str, rows: &str) -> Response {
    let body = format!(r#"{{"head":{{"vars":[{columns}]}},"results":{{"bindings":[{rows}]}}}}"#);
    Response {
        status: 200,
        content_type: Some("application/sparql-results+json".to_owned()),
        body: body.into_bytes(),
        ..Response::default()
    }
}

const X_A: &str =
    r#"{"x":{"type":"uri","value":"http://example.org/x"},"name":{"type":"literal","value":"A"}}"#;
const X_D: &str =
    r#"{"x":{"type":"uri","value":"http://example.org/x"},"name":{"type":"literal","value":"D"}}"#;

#[test]
fn an_answer_to_another_question_is_none() {
    let names = r#""x","name""#;
    let good = json(names, X_A);
    let bodies = [
        (Err("no route".to_owned()), "no route"),
        (
            Ok(Response {
                status: 503,
                body: b"later".to_vec(),
                ..good.clone()
            }),
            "503",
        ),
        (
            Ok(Response {
                content_type: Some("text/html".to_owned()),
                ..good.clone()
            }),
            "text/html",
        ),
        (
            Ok(Response {
                body: b"{".to_vec(),
                ..good.clone()
            }),
            "",
        ),
        (
            Ok(Response {
                body: br#"{"head":{},"boolean":true}"#.to_vec(),
                ..good.clone()
            }),
            "it has no rows",
        ),
        (
            Ok(json(r#""x","name","y""#, X_A)),
            "nobody asked for a column ?y",
        ),
        (
            Ok(json(names, r#"{"name":{"type":"literal","value":"A"}}"#)),
            "without a value for ?x",
        ),
        (
            Ok(json(
                r#""name""#,
                r#"{"name":{"type":"literal","value":"A"}}"#,
            )),
            "without a value for ?x",
        ),
    ];
    for (response, expected) in bodies {
        for silent in [false, true] {
            let query = if silent {
                QUERY.replace("SERVICE", "SERVICE SILENT")
            } else {
                QUERY.to_owned()
            };
            let mut send = |_: &Request| response.clone();
            let options = granted(&[(ONE, &["name"])]);
            let ready = carried_out(dataset(HERE), &query, options, &mut send);
            if !silent {
                let Err(FederatedError::Service { endpoint, reason }) = ready.map(|_| ()) else {
                    panic!("{response:?} is an answer");
                };
                assert_eq!(endpoint.as_str(), ONE);
                assert!(reason.contains(expected), "{reason}");
                continue;
            }
            let ready = ready.unwrap();
            assert_eq!(
                rows(&ready),
                [r#"?name="A" ?s=<:a>"#, r#"?name="B" ?s=<:b>"#]
            );
            let answered = ready.answer().unwrap().finish().unwrap();
            let [limit] = &answered.coverage.limits[..] else {
                panic!("{:?}", answered.coverage);
            };
            assert!(
                limit.reason.contains(ONE) && limit.reason.contains(expected),
                "{limit:?}"
            );
            let [call] = ready.calls() else { panic!() };
            assert!(call.failed.as_ref().unwrap().contains(expected));
            assert_eq!(call.received, 0);
        }
    }
}

#[test]
fn a_server_may_ignore_the_values() {
    let all = [X_A, X_D].join(",");
    let mut asked = 0;
    let mut send = |_: &Request| {
        asked += 1;
        Ok(json(r#""x","name""#, &all))
    };
    let mut options = granted(&[(ONE, &["name"])]);
    options.limits.rows_per_request = 1;
    let ready = carried_out(dataset(HERE), QUERY, options, &mut send).unwrap();
    assert_eq!(rows(&ready), [r#"?name="A" ?s=<:a> ?x=<:x>"#]);
    assert_eq!(ready.calls()[0].received, 1);
    assert_eq!(asked, 2);
}

#[test]
fn a_block_that_fails_takes_the_others_with_it() {
    let query = QUERY.replace("SERVICE", "SERVICE SILENT");
    let mut asked = 0;
    let mut send = |_: &Request| {
        asked += 1;
        if asked == 1 {
            Ok(json(r#""x","name""#, X_A))
        } else {
            Err("gone".to_owned())
        }
    };
    let mut options = granted(&[(ONE, &["name"])]);
    options.limits.rows_per_request = 1;
    let ready = carried_out(dataset(HERE), &query, options, &mut send).unwrap();
    assert_eq!(
        rows(&ready),
        [r#"?name="A" ?s=<:a>"#, r#"?name="B" ?s=<:b>"#]
    );
}

#[test]
fn a_response_that_is_missing_is_a_failure() {
    let query = format!("{PREFIXES} {QUERY}");
    let read = IndexedRead::asserted(dataset(HERE), View::Live);
    let step = sparql_federated_on(read, &query, granted(&[(ONE, &[])])).unwrap();
    let FederatedStep::Needs(paused) = step else {
        panic!("nothing to ask")
    };
    assert!(matches!(
        paused.resume([]),
        Err(FederatedError::Service { .. })
    ));
}

#[test]
fn a_variable_asks_each_of_its_servers() {
    let here = ":a :at one:sparql , two:sparql . :b :at one:sparql . :c :at 1 .";
    let one = r#":a :called "A" . :b :called "B" . :c :called "C" ."#;
    let two = r#":a :called "A2" ."#;
    let query = "SELECT * { ?s :at ?server SERVICE ?server { ?s :called ?name } }";
    let grants = || granted(&[(ONE, &["s"]), (TWO, &["s"])]);
    let play = world(one, two);
    let (all, calls) = ask(&play, &here.replace(":c :at 1 .", ""), query, grants()).unwrap();
    assert_eq!(
        all,
        [
            r#"?name="A" ?s=<:a> ?server=<http://one.example/sparql>"#,
            r#"?name="A2" ?s=<:a> ?server=<http://two.example/sparql>"#,
            r#"?name="B" ?s=<:b> ?server=<http://one.example/sparql>"#,
        ]
    );
    let mut counts: Vec<_> = calls
        .iter()
        .map(|call| (call.endpoint.as_str(), call.sent))
        .collect();
    counts.sort_unstable();
    assert_eq!(counts, [(ONE, 2), (TWO, 1)]);

    // A number is no server.
    let play = world(one, two);
    assert!(matches!(
        ask(&play, here, query, grants()),
        Err(FederatedError::Unsupported(_))
    ));
    assert!(sent(&play).is_empty());
    let silent = query.replace("SERVICE", "SERVICE SILENT");
    let mut send = |request: &Request| play.send(request);
    let ready = carried_out(dataset(here), &silent, grants(), &mut send).unwrap();
    let all = rows(&ready);
    assert_eq!(all.len(), 4);
    assert!(all.contains(&r#"?s=<:c> ?server="1"^^<xsd:integer>"#.to_owned()));
    let answered = ready.answer().unwrap().finish().unwrap();
    let [limit] = &answered.coverage.limits[..] else {
        panic!("{:?}", answered.coverage);
    };
    assert!(limit.reason.contains("not the address"), "{limit:?}");

    // What a server says about the variable has to be itself.
    let query = "SELECT * { ?s :at ?server SERVICE ?server { ?s :at ?server } }";
    let play = world(":a :at one:sparql .", ":a :at one:sparql .");
    let (rows, _) = ask(&play, ":a :at one:sparql , two:sparql .", query, grants()).unwrap();
    assert_eq!(rows, ["?s=<:a> ?server=<http://one.example/sparql>"]);
}

#[test]
fn a_variable_may_wait_for_its_servers() {
    let here = r#":a :name "A" ; :at one:sparql . :b :name "B" ."#;
    let query = "SELECT * { ?s :name ?name OPTIONAL { ?s :at ?server }
        SERVICE ?server { ?x :called ?name } MORE }";
    let play = world(
        r#":x :called "A" . :y :called "B" ."#,
        ":a :at one:sparql . :b :at one:sparql .",
    );
    let grants = || granted(&[(ONE, &["name"]), (TWO, &["s"])]);
    // Another clause can bring them.
    let brought = query.replace("MORE", "SERVICE two:sparql { ?s :at ?server }");
    let (rows, _) = ask(&play, here, &brought, grants()).unwrap();
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_eq!(sent(&play)[0].0, "two.example");
    // A condition of the query is about the rows with an answer.
    let play = world("", "");
    for more in ["", "FILTER(BOUND(?server))"] {
        let error = ask(&play, here, &query.replace("MORE", more), grants());
        assert!(matches!(error, Err(FederatedError::Unsupported(_))));
        assert!(sent(&play).is_empty());
    }
}

#[test]
fn a_clause_without_a_variable_has_rows_in_every_format() {
    for format in [
        QueryResultsFormat::Json,
        QueryResultsFormat::Xml,
        QueryResultsFormat::Tsv,
    ] {
        for (name, expected) in [("A", 2), ("B", 0)] {
            let there = dataset(r#":x :called "A" ."#);
            let play = World::new([(ONE.to_owned(), there)], format);
            let query = format!(
                "SELECT * {{ ?s :name ?name SERVICE one:sparql {{ :x :called '{name}' }} }}"
            );
            let (rows, calls) = ask(&play, HERE, &query, granted(&[(ONE, &[])])).unwrap();
            assert_eq!((rows.len(), calls[0].sent), (expected, 0), "{format:?}");
        }
    }
}

#[test]
fn blank_nodes_of_two_responses_are_different() {
    let query =
        "SELECT * { SERVICE one:sparql { ?x :called ?a } SERVICE one:sparql { ?x :called ?b } }";
    let play = world("[] :called 1 .", "");
    let (rows, _) = ask(&play, "", query, granted(&[(ONE, &[])])).unwrap();
    assert!(rows.is_empty(), "{rows:?}");
    // In one response they are the same.
    let query = "SELECT * { SERVICE one:sparql { ?x :called ?a . ?y :called ?b } FILTER(?x = ?y) }";
    assert_eq!(
        ask(&play, "", query, granted(&[(ONE, &[])]))
            .unwrap()
            .0
            .len(),
        1
    );
}

#[test]
fn what_is_drawn_once_stays_the_same() {
    let there = r#":x :called "A" . :y :called "B" ."#;
    let draw = "BIND(IF(RAND() < 0.5, 'A', 'B') AS ?name)";
    for (pattern, name) in [
        (
            format!("{draw} SERVICE one:sparql {{ ?x :called ?name }}"),
            "?name",
        ),
        (
            format!(
                "{{ SELECT (?name AS ?n) {{ {draw} }} }} SERVICE one:sparql {{ ?x :called ?n }}"
            ),
            "?n",
        ),
    ] {
        for _ in 0..20 {
            let play = world(there, "");
            let query = format!("SELECT * {{ {pattern} }}");
            let names = granted(&[(ONE, &["name", "n"])]);
            let (rows, _) = ask(&play, "", &query, names).unwrap();
            assert_eq!(rows.len(), 1, "{rows:?}");
            let text = &sent(&play)[0].1;
            let drawn = rows[0]
                .split(' ')
                .next()
                .unwrap()
                .strip_prefix(&format!("{name}="))
                .unwrap();
            assert!(text.contains(&format!("( {drawn} )")), "{rows:?} {text}");
        }
    }
    let play = world(there, "");
    let query = "SELECT * { BIND(STR(NOW()) AS ?t) OPTIONAL { SERVICE one:sparql { ?x :at ?t } } }";
    let (rows, _) = ask(&play, "", query, granted(&[(ONE, &["t"])])).unwrap();
    let now = rows[0].strip_prefix("?t=").unwrap();
    assert!(sent(&play)[0].1.contains(now), "{rows:?}");
}

#[test]
fn a_query_with_servers_keeps_its_limits() {
    let mut options = granted(&[(ONE, &["name"])]);
    options.limits.bytes_received = Some(100);
    let mut send = |_: &Request| Ok(json(r#""x","name""#, X_A));
    let error = carried_out(dataset(HERE), QUERY, options, &mut send)
        .map(|_| ())
        .unwrap_err();
    assert!(
        matches!(error, FederatedError::TooLarge { limit: 100, .. }),
        "{error}"
    );

    // SILENT does not hide it.
    let silent = QUERY.replace("SERVICE", "SERVICE SILENT");
    let mut options = granted(&[(ONE, &["name"])]);
    options.limits.bytes_received = Some(100);
    assert!(carried_out(dataset(HERE), &silent, options, &mut send).is_err());

    let twice = "SELECT * { ?s :name ?name SERVICE one:sparql { ?x :called ?name }
        SERVICE one:sparql { ?y :called ?name } }";
    // The second response has what the first one left.
    let options = granted(&[(ONE, &["name"])]);
    let all = options.limits.bytes_received.unwrap();
    let read = IndexedRead::asserted(dataset(HERE), View::Live);
    let step = sparql_federated_on(read, &format!("{PREFIXES} {twice}"), options).unwrap();
    let FederatedStep::Needs(paused) = step else {
        panic!("nothing to ask")
    };
    assert_eq!(paused.bytes_left(), Some(all));
    let first = json(r#""x","name""#, X_A);
    let size = first.body.len();
    let FederatedStep::Needs(paused) = paused.resume([Ok(first)]).unwrap() else {
        panic!("nothing more to ask")
    };
    assert_eq!(paused.bytes_left(), Some(all - size));

    // The second request is too late.
    let time = Duration::from_millis(20);
    let mut options = granted(&[(ONE, &["name"])]);
    options.query.limits.time = Some(time);
    let mut slow = |_: &Request| {
        std::thread::sleep(2 * time);
        Ok(json(r#""x","name""#, X_A))
    };
    let ended = carried_out(dataset(HERE), twice, options, &mut slow).map(|_| ());
    let late = QueryError::Limited(Limit::Time(time));
    assert_eq!(ended, Err(late.into()));

    let stopped = |query| {
        let token = CancellationToken::new();
        let mut options = granted(&[(ONE, &["name"])]);
        options.query.cancellation = Some(token.clone());
        let mut stop = |_: &Request| {
            token.cancel();
            Ok(json(r#""x","name""#, X_A))
        };
        let ready = carried_out(dataset(HERE), query, options, &mut stop)?;
        Ok::<_, FederatedError>(ready.answer()?.finish()?.ended)
    };
    assert_eq!(stopped(twice), Err(QueryError::Cancelled.into()));
    let apart = "SELECT * { SERVICE one:sparql { ?x :called ?name }
        SERVICE one:sparql { ?y :called 'A' } }";
    assert_eq!(stopped(apart), Err(QueryError::Cancelled.into()));
    assert_eq!(stopped(QUERY), Ok(Ended::Cancelled));

    // The memory counts for what is worked out before a request, and for the answer.
    let bounded = |query: &str, memory| {
        let play = world(r#":x :called "A" . :y :called "B" ."#, "");
        let mut options = granted(&[(ONE, &["name"])]);
        options.query.limits.memory = Some(memory);
        let mut send = |request: &Request| play.send(request);
        let ready = carried_out(dataset(HERE), query, options, &mut send);
        let ended = ready.and_then(|ready| Ok(ready.answer()?.finish()?.ended));
        (ended, sent(&play).len())
    };
    let full = Limit::Memory(1);
    assert_eq!(
        bounded(QUERY, 1),
        (Err(QueryError::Limited(full).into()), 0)
    );
    let long = "x".repeat(20_000);
    let query = QUERY.replace('*', &format!("(CONCAT(STR(?x), '{long}') AS ?long)"));
    let full = Limit::Memory(10_000);
    assert_eq!(bounded(&query, 10_000), (Ok(Ended::Limited(full)), 1));

    // A limit on rows is for the answer alone.
    let play = world(r#":x :called "A" . :y :called "B" ."#, "");
    let mut options = granted(&[(ONE, &["name"])]);
    options.query.limits.rows = Some(1);
    let (rows, calls) = ask(&play, HERE, QUERY, options).unwrap();
    assert_eq!((rows.len(), calls[0].sent, calls[0].received), (1, 2, 2));
}

#[test]
fn every_kind_of_query_can_ask() {
    let there = r#":x :called "A" ."#;
    let clause = "{ ?s :name ?name SERVICE one:sparql { ?x :called ?name } }";
    for (query, expected) in [
        (format!("ASK {clause}"), 1),
        (format!("CONSTRUCT {{ ?s :same ?x }} WHERE {clause}"), 1),
        (format!("DESCRIBE ?s WHERE {clause}"), 1),
        ("SELECT * { ?s :name ?name }".to_owned(), 2),
    ] {
        let play = world(there, "");
        let mut send = |request: &Request| play.send(request);
        let options = granted(&[(ONE, &["name"])]);
        let ready = carried_out(dataset(HERE), &query, options, &mut send).unwrap();
        // It can be answered again.
        for _ in 0..2 {
            let count = match ready.answer().unwrap().finish().unwrap().answer {
                Answer::Rows(rows) => rows.rows.len(),
                Answer::Boolean(value) => usize::from(value),
                Answer::Graph(graph) => graph.len(),
            };
            assert_eq!(count, expected, "{query}");
        }
    }
    // The graphs that a query names are those here.
    let play = world(there, "");
    let here = r#":g { :a :name "A" } :h { :b :name "A" }"#;
    let query = "SELECT * FROM :g { ?s :name ?name SERVICE one:sparql { ?x :called ?name } }";
    let (rows, _) = ask(&play, here, query, granted(&[(ONE, &["name"])])).unwrap();
    assert_eq!(rows, [r#"?name="A" ?s=<:a> ?x=<:x>"#]);
}

#[test]
fn a_host_can_wait_on_another_thread() {
    fn moves<T: Send>() {}
    moves::<FederatedStep>();
}
