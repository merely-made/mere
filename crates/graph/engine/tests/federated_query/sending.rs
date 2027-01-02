//! What leaves the device, and what does not.

use mere::acquire::remote::Request;
use mere::query::{
    Endpoint, FederatedError, FederatedOptions, IndexedDataset, QueryOptions, Service,
    ServiceLimits, UpdateOptions, View, services, sparql_on, sparql_update_on,
};
use oxrdf::{BaseDirection, GraphName, Literal, NamedNode, Quad, Term, Variable};

use super::{DOWN, ONE, PREFIXES, TWO, ask, carried_out, dataset, granted, rows, sent, world};

const HERE: &str = r#":a :name "A" ; :age 3 . :b :name "B" ; :age 5 . :c :name "C" ; :age 7 ."#;
const THERE: &str = r#":x :called "A" ; :born 3 . :y :called "B" ; :born 5 . :z :called "C" ; :born 9 .
    :u :called "D" ; :born 9 ."#;

const INTEGER: &str = "^^<http://www.w3.org/2001/XMLSchema#integer>";

/// The rows of values at the end of a query, sorted.
pub fn values(text: &str) -> Vec<String> {
    let text = text.replace(INTEGER, "");
    let Some(start) = text.rfind(" VALUES (") else {
        return Vec::new();
    };
    let (_, table) = text[start..].split_once('{').unwrap();
    let rows = table.trim_end_matches('}').split(") (");
    let rows = rows.map(|row| row.trim_matches([' ', '(', ')']).replace('"', ""));
    let mut rows: Vec<_> = rows.collect();
    rows.sort();
    rows
}

#[test]
fn a_grant_changes_the_values_and_not_the_answer() {
    let query = "SELECT ?s ?x { ?s :name ?name ; :age ?age
        SERVICE one:sparql { ?x :called ?name ; :born ?age } }";
    let clause = "SELECT ?age ?name ?x WHERE { ?x <http://example.org/called> ?name .\
        ?x <http://example.org/born> ?age . }";
    let all = r#" VALUES ( ?age ?name ) { ( "3"I "A" ) ( "5"I "B" ) ( "7"I "C" ) }"#;
    for (names, end) in [
        (&["age", "name", "x", "s"][..], all),
        (
            &["age"],
            r#" VALUES ( ?age ) { ( "3"I ) ( "5"I ) ( "7"I ) }"#,
        ),
        (
            &["name"],
            r#" VALUES ( ?name ) { ( "A" ) ( "B" ) ( "C" ) }"#,
        ),
        (&["x", "s"], ""),
        (&[], ""),
    ] {
        let world = world(THERE, "");
        let (rows, _) = ask(&world, HERE, query, granted(&[(ONE, names)])).unwrap();
        assert_eq!(rows, ["?s=<:a> ?x=<:x>", "?s=<:b> ?x=<:y>"]);
        let expected = format!("{clause}{}", end.replace('I', INTEGER));
        assert_eq!(sent(&world), [("one.example".to_owned(), expected)]);
    }
}

#[test]
fn an_answer_of_one_server_goes_to_the_next_only_with_its_grant() {
    let query = "SELECT * { SERVICE one:sparql { ?x :called ?name ; :born 9 }
        SERVICE two:sparql { ?y :called ?name } }";
    let second = r#":p :called "A" . :q :called "C" ."#;
    for (names, expected) in [(&["name"][..], &["C", "D"][..]), (&[], &[])] {
        let world = world(THERE, second);
        let grants = granted(&[(ONE, &["name"]), (TWO, names)]);
        let (rows, _) = ask(&world, "", query, grants).unwrap();
        assert_eq!(rows, [r#"?name="C" ?x=<:z> ?y=<:q>"#]);
        let sent = sent(&world);
        assert_eq!(sent.len(), 2);
        assert_eq!(values(&sent[0].1), [""; 0]);
        assert_eq!(sent[1].0, "two.example");
        assert_eq!(values(&sent[1].1), expected);
    }
}

#[test]
fn a_query_without_a_grant_sends_nothing() {
    let refused = |pattern: &str, options: FederatedOptions, missing: &[&str]| {
        let world = world(THERE, THERE);
        let query = format!("SELECT * {{ ?s :name ?name {pattern} }}");
        let error = ask(&world, HERE, &query, options).unwrap_err();
        let missing = missing
            .iter()
            .map(|name| NamedNode::new_unchecked((*name).to_owned()));
        assert_eq!(
            error,
            FederatedError::NotGranted(missing.collect()),
            "{query}"
        );
        assert!(sent(&world).is_empty(), "{query}");
    };
    let one = || granted(&[(ONE, &["name"])]);
    let clause = "{ ?x :called ?name }";
    refused(
        &format!("SERVICE one:sparql {clause}"),
        granted(&[]),
        &[ONE],
    );
    // SILENT is no permission.
    refused(
        &format!("SERVICE SILENT one:sparql {clause}"),
        granted(&[]),
        &[ONE],
    );
    // The first server could be asked, but the query would not get to its end.
    refused(
        &format!("SERVICE one:sparql {clause} SERVICE two:sparql {clause}"),
        one(),
        &[TWO],
    );
    refused(
        &format!("SERVICE two:sparql {clause} SERVICE down:sparql {clause}"),
        one(),
        &[TWO, DOWN],
    );
    refused(
        &format!("SERVICE two:sparql {clause} SERVICE two:sparql {clause}"),
        one(),
        &[TWO],
    );
    refused(
        &format!("OPTIONAL {{ SERVICE two:sparql {clause} }}"),
        one(),
        &[TWO],
    );
    refused(
        &format!("FILTER EXISTS {{ SERVICE two:sparql {clause} }}"),
        one(),
        &[TWO],
    );
    // This one would be asked by the first server.
    refused(
        &format!("SERVICE one:sparql {{ SERVICE two:sparql {clause} }}"),
        one(),
        &[TWO],
    );
    refused(
        &format!(
            "SERVICE one:sparql {{ ?x ?p ?o FILTER EXISTS {{ SERVICE two:sparql {clause} }} }}"
        ),
        one(),
        &[TWO],
    );
    // One of the values of a variable
    refused(
        &format!("VALUES ?server {{ one:sparql two:sparql }} SERVICE SILENT ?server {clause}"),
        one(),
        &[TWO],
    );
    // Another address of a server that has one
    refused(
        &format!("SERVICE one:other {clause}"),
        one(),
        &["http://one.example/other"],
    );
}

#[test]
fn the_other_ways_to_run_a_query_ask_no_server() {
    let query = format!("{PREFIXES} SELECT * {{ SERVICE one:sparql {{ ?s ?p ?o }} }}");
    let options = QueryOptions::default();
    assert!(sparql_on(&dataset(HERE), &query, View::Live, options).is_err());
    let update =
        format!("{PREFIXES} INSERT {{ ?s ?p ?o }} WHERE {{ SERVICE one:sparql {{ ?s ?p ?o }} }}");
    assert!(sparql_update_on(dataset(HERE), &update, UpdateOptions::default()).is_err());
}

#[test]
fn values_go_through_a_server_only_with_the_grants_of_both() {
    let query = "SELECT * { ?s :name ?name ; :age 3
        SERVICE one:sparql { ?x :called ?name SERVICE two:sparql { ?y :called ?name } } }";
    for (one, two, expected) in [
        (&["name"][..], &["name"][..], &["A"][..]),
        (&["name"], &[], &[]),
        (&[], &["name"], &[]),
    ] {
        let world = world(THERE, THERE);
        let (rows, _) = ask(&world, HERE, query, granted(&[(ONE, one), (TWO, two)])).unwrap();
        assert_eq!(rows, [r#"?name="A" ?s=<:a> ?x=<:x> ?y=<:x>"#]);
        let sent = sent(&world);
        assert_eq!(sent.len(), 1, "{sent:?}");
        assert_eq!(values(&sent[0].1), expected);
    }
}

#[test]
fn blank_nodes_from_here_are_not_sent() {
    let here = ":a :knows [ :age 1 ] , :b . :c :knows [] .";
    let query = "SELECT ?s ?who { ?s :knows ?who SERVICE one:sparql { ?who :called ?name } }";
    // The same label there is another node.
    let one = world("_:b0 :called \"no\" . :b :called \"B\" .", "");
    let (rows, calls) = ask(&one, here, query, granted(&[(ONE, &["who"])])).unwrap();
    assert_eq!(rows, ["?s=<:a> ?who=<:b>"]);
    assert_eq!(values(&sent(&one)[0].1), ["<http://example.org/b>"]);
    assert_eq!(calls[0].sent, 1);

    // Without another value there is no question,
    let one = world(THERE, "");
    let (rows, calls) = ask(&one, ":c :knows [] .", query, granted(&[(ONE, &["who"])])).unwrap();
    assert!(rows.is_empty() && calls.is_empty() && sent(&one).is_empty());
    // but a silent clause keeps the row if its server gives no answer.
    let silent = query.replace("SERVICE one:", "SERVICE SILENT down:");
    let grants = granted(&[(DOWN, &["who"])]);
    let (rows, calls) = ask(&one, ":c :knows [] .", &silent, grants).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!((calls[0].requests, calls[0].sent), (1, 0));
    assert!(sent(&one)[0].1.ends_with(" LIMIT 0"));
    // Without a row, its answer does not matter either.
    let (rows, calls) = ask(&one, "", &silent, granted(&[(DOWN, &["who"])])).unwrap();
    assert!(rows.is_empty() && calls.is_empty());
}

#[test]
fn a_value_that_could_end_the_text_early_is_not_sent() {
    let strange = [
        Term::from(NamedNode::new_unchecked("http://example.org/> ) } #")),
        NamedNode::new_const_unchecked("http://example.org/a b").into(),
        Literal::new_language_tagged_unchecked("x", "en ) }").into(),
        Literal::new_language_tagged_unchecked("x", "en-gb ) }").into(),
        Literal::new_language_tagged_unchecked("x", "en-").into(),
        // SPARQL 1.1 can't read this one.
        Literal::new_directional_language_tagged_unchecked("x", "en", BaseDirection::Ltr).into(),
        Literal::new_typed_unchecked("x", NamedNode::new_unchecked("a>b")).into(),
    ];
    let node = |name: &str| NamedNode::new_unchecked(format!("http://example.org/{name}"));
    let query = "SELECT ?n { ?s :value ?value ; :n ?n
        SERVICE one:sparql { ?x :value ?value ; :n ?n } }";
    for value in strange {
        let statement = |predicate, object| {
            let quad = Quad::new(node("a"), node(predicate), object, GraphName::DefaultGraph);
            (quad, true)
        };
        let one = Term::from(Literal::from(1));
        let here = [statement("value", value.clone()), statement("n", one)];
        let here = IndexedDataset::from_quads(here);
        let world = world(":x :n 1 ; :value 2 .", "");
        let mut send = |request: &Request| world.send(request);
        let options = granted(&[(ONE, &["value", "n"])]);
        let ready = carried_out(here, query, options, &mut send).unwrap();
        assert!(rows(&ready).is_empty());
        let sent = sent(&world);
        assert!(
            sent[0].1.contains(" VALUES ( ?n ) { ( "),
            "{value}: {sent:?}"
        );
        assert!(!sent[0].1.contains(&value.to_string()), "{sent:?}");
    }
    // Quotes and line ends in a literal are written with a backslash.
    let world = world(r#":x :value "a\"\n) }\\" ."#, "");
    let here = r#":a :value "a\"\n) }\\" ."#;
    let query = "SELECT ?x { ?s :value ?value SERVICE one:sparql { ?x :value ?value } }";
    let (rows, _) = ask(&world, here, query, granted(&[(ONE, &["value"])])).unwrap();
    assert_eq!(rows, ["?x=<:x>"]);
    assert_eq!(values(&sent(&world)[0].1).len(), 1);
}

#[test]
fn the_address_of_the_host_is_not_sent() {
    let query = "SELECT * { SERVICE <sparql> { ?x :called ?name FILTER(?x != IRI('x')) } }";
    let options = || {
        let mut options = granted(&[(ONE, &[])]);
        options.query.base_iri = Some("http://one.example/private/../".to_owned());
        options
    };
    let one = world(THERE, "");
    assert_eq!(ask(&one, "", query, options()).unwrap().0.len(), 4);
    assert!(!sent(&one)[0].1.contains("BASE"));
    // One that the query declares is a part of its text.
    let query = format!(
        "BASE <http://example.org/> {}",
        query.replace("<sparql>", "one:sparql")
    );
    assert_eq!(ask(&one, "", &query, options()).unwrap().0.len(), 3);
    let base = "BASE <http://example.org/> SELECT";
    assert!(sent(&one)[1].1.starts_with(base));
    // Also if it is for the next server.
    let query = format!(
        "{base} * {{ SERVICE one:sparql {{ ?x :called ?name
            SERVICE two:sparql {{ ?y :called ?name FILTER(?y != IRI('x')) }} }} }}"
    );
    let play = world(THERE, THERE);
    let (rows, _) = ask(&play, "", &query, granted(&[(ONE, &[]), (TWO, &[])])).unwrap();
    assert_eq!(rows.len(), 3);
    assert!(sent(&play)[0].1.starts_with(base));
    // It is not sent for what is worked out here.
    let query = format!(
        "{base} * {{ ?s :name ?name FILTER(?s = IRI('a')) SERVICE one:sparql {{ ?x :called ?name }} }}"
    );
    let play = world(THERE, "");
    let (rows, _) = ask(&play, HERE, &query, granted(&[(ONE, &["name"])])).unwrap();
    assert_eq!(rows, [r#"?name="A" ?s=<:a> ?x=<:x>"#]);
    let text = &sent(&play)[0].1;
    assert!(!text.contains("BASE"));
    assert_eq!(values(text), ["A"]);
}

#[test]
fn the_values_of_one_request_have_a_limit() {
    let query = "SELECT * { ?s :name ?name SERVICE one:sparql { ?x :called ?name } }";
    let options = |rows_per_request, rows_sent| FederatedOptions {
        limits: ServiceLimits {
            rows_per_request,
            rows_sent,
            ..ServiceLimits::default()
        },
        ..granted(&[(ONE, &["name"]), (TWO, &["name"])])
    };
    for (size, requests) in [(0, 3), (1, 3), (2, 2), (3, 1)] {
        let world = world(THERE, "");
        let (rows, calls) = ask(&world, HERE, query, options(size, 3)).unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(
            (calls[0].requests, calls[0].sent, calls[0].received),
            (requests, 3, 3)
        );
        assert_eq!(sent(&world).len(), requests);
    }
    let one = world(THERE, "");
    let error = ask(&one, HERE, query, options(2, 2)).unwrap_err();
    let endpoint = NamedNode::new_unchecked(ONE);
    assert_eq!(error, FederatedError::TooManyRows { endpoint, limit: 2 });
    assert!(sent(&one).is_empty());

    // The first row of each request would be another one than the first row of all.
    let query = "SELECT * { ?s :name ?name SERVICE one:sparql {
        SELECT ?x ?name { ?x :called ?name } ORDER BY DESC(?name) LIMIT 2 } }";
    for (size, expected) in [(2, 0), (3, 3)] {
        let world = world(THERE, "");
        let (rows, calls) = ask(&world, HERE, query, options(size, 3)).unwrap();
        assert_eq!(rows, [r#"?name="C" ?s=<:c> ?x=<:z>"#]);
        assert_eq!((calls[0].requests, calls[0].sent), (1, expected));
        // One number for all rows
        for drawn in [
            "{ SELECT (RAND() AS ?r) { } }",
            "SERVICE two:sparql { SELECT (RAND() AS ?r) { } }",
        ] {
            let query = format!(
                "SELECT * {{ ?s :name ?name SERVICE one:sparql {{ ?x :called ?name {drawn} }} }}"
            );
            let (rows, calls) = ask(&world, HERE, &query, options(size, 3)).unwrap();
            assert_eq!(rows.len(), 3);
            assert_eq!((calls[0].requests, calls[0].sent), (1, expected), "{drawn}");
        }
    }

    // A question without values is within each limit.
    let query = "SELECT * { ?s :name ?name SERVICE one:sparql { ?x :called 'A' } }";
    let (rows, calls) = ask(&one, HERE, query, options(3, 0)).unwrap();
    assert_eq!((rows.len(), calls[0].requests, calls[0].sent), (3, 1, 0));
    // A part that could give other rows each time is kept only up to the limit.
    let query = query.replace(
        "?s :name ?name",
        "{ SELECT ?name { ?s :name ?name } LIMIT 5 }",
    );
    let (rows, _) = ask(&one, HERE, &query, options(3, 1)).unwrap();
    assert_eq!(rows.len(), 3);
}

#[test]
fn a_host_can_list_the_servers_first() {
    let listed = |query: &str| {
        let services = services(&format!("{PREFIXES} {query}"), None)?;
        let named = |endpoint: &Endpoint| match endpoint {
            Endpoint::Named(name) => name
                .as_str()
                .replace("http://", "")
                .replace(".example/sparql", ""),
            Endpoint::Variable(name) => name.to_string(),
        };
        let line = |service: &Service| {
            let through = service
                .through
                .as_ref()
                .map(|one| format!(" through {}", named(one)));
            let silent = if service.silent { " silent" } else { "" };
            let values = service
                .values
                .iter()
                .map(Variable::as_str)
                .collect::<Vec<_>>();
            let own = named(&service.endpoint);
            format!(
                "{own}{}{silent}: {}",
                through.unwrap_or_default(),
                values.join(" ")
            )
        };
        Ok::<_, FederatedError>(services.iter().map(line).collect::<Vec<_>>())
    };
    for (pattern, expected) in [
        ("?s :name ?name", &[][..]),
        ("SERVICE one:sparql { ?x :called ?name }", &["one: "]),
        (
            "?s :name ?name SERVICE SILENT one:sparql { ?x :called ?name }",
            &["one silent: name"],
        ),
        (
            "?s :name ?name SERVICE one:sparql { ?x :called ?y OPTIONAL { ?x :born ?name } }",
            &["one: "],
        ),
        (
            "SERVICE one:sparql { ?x :called ?name } SERVICE two:sparql { ?x :born ?age }",
            &["one: ", "two: x"],
        ),
        (
            "SERVICE one:sparql { ?x :at ?server } SERVICE ?server { ?x :called ?name }",
            &["one: ", "?server: x"],
        ),
        (
            "SERVICE ?server { ?x :called ?name } SERVICE one:sparql { ?x :at ?server }",
            &["one: ", "?server: x"],
        ),
        (
            "SERVICE ?server { ?x :called ?name } { SELECT ?server { SERVICE one:sparql { ?x :at ?server } } }",
            &["one: ", "?server: "],
        ),
        (
            "?x :name ?name SERVICE one:sparql { ?x :a ?b SERVICE two:sparql { ?b :called ?name } }",
            &["one: name x", "two through one: name x"],
        ),
        (
            "SERVICE one:sparql { SERVICE two:sparql { ?x :a ?b } SERVICE two:sparql { ?b :a ?c } }",
            &["one: ", "two through one: "],
        ),
        (
            "BIND(UUID() AS ?x) SERVICE one:sparql { ?x :called ?name }",
            &["one: x"],
        ),
    ] {
        assert_eq!(
            listed(&format!("SELECT * {{ {pattern} }}")).unwrap(),
            expected,
            "{pattern}"
        );
    }
    for wrong in [
        "SELECT * { SERVICE ?server { ?x :called ?name } }",
        "SELECT * { ?x :a ?b SERVICE ?server { ?x :called ?name } }",
        "SELECT * { SERVICE one:sparql { ?x :called ?name } SERVICE ?server { ?x :called ?name } }",
        "SELECT * { ?x :a ?y SERVICE one:sparql { SERVICE ?y { ?x :called ?name } } }",
    ] {
        assert!(
            matches!(listed(wrong), Err(FederatedError::Unsupported(_))),
            "{wrong}"
        );
        let world = world(THERE, THERE);
        assert!(ask(&world, HERE, wrong, granted(&[(ONE, &[])])).is_err());
        assert!(sent(&world).is_empty());
    }
}
