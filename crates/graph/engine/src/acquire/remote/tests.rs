use oxrdf::{BlankNode, Literal, NamedNode, Term, Triple};

use super::*;
use crate::query::{
    Answer, AnswerFormat, Answered, Ended, QueryResultsFormat, Rows, View, write_answer,
};

const ENDPOINT: &str = "https://example.org/sparql";

fn iri(text: &str) -> NamedNode {
    NamedNode::new(text).unwrap()
}

fn grant() -> Grant {
    Grant::new(iri(ENDPOINT)).unwrap()
}

fn text(request: &Request) -> &str {
    std::str::from_utf8(&request.body).unwrap()
}

fn response(status: u16, content_type: &str, body: &str) -> Response {
    Response {
        status,
        content_type: Some(content_type.to_owned()),
        location: None,
        body: body.as_bytes().to_vec(),
    }
}

#[test]
fn a_grant_is_for_a_web_address() {
    for no in [
        "file:///etc/passwd",
        "urn:mere:1",
        "ftp://example.org/",
        "data:,a",
    ] {
        assert_eq!(Grant::new(iri(no)), Err(RemoteError::Address(iri(no))));
    }
    let fragment = Grant::new(iri("http://wikiba.se/ontology#label")).unwrap();
    let request = fragment.query("ASK {}", &RemoteDataset::default());
    assert_eq!(request.url, "http://wikiba.se/ontology");
    assert_eq!(request.endpoint, iri("http://wikiba.se/ontology#label"));
}

#[test]
fn a_query_travels_in_three_ways() {
    let query = "SELECT * { ?s ?p \"1+1 & é\" }";
    let encoded = "SELECT%20*%20%7B%20%3Fs%20%3Fp%20%221%2B1%20%26%20%C3%A9%22%20%7D";
    let dataset = RemoteDataset {
        default: vec![iri("http://example.org/a?b=c")],
        named: vec![iri("urn:x"), iri("urn:y")],
    };
    let graphs = "default-graph-uri=http%3A%2F%2Fexample.org%2Fa%3Fb%3Dc\
                  &named-graph-uri=urn%3Ax&named-graph-uri=urn%3Ay";

    let form = grant().query(query, &dataset);
    assert_eq!((form.method, form.url.as_str()), (Method::Post, ENDPOINT));
    assert_eq!(form.content_type, Some("application/x-www-form-urlencoded"));
    assert_eq!(text(&form), format!("query={encoded}&{graphs}"));

    let body = grant().with_via(Via::Body).query(query, &dataset);
    assert_eq!(body.method, Method::Post);
    assert_eq!(body.url, format!("{ENDPOINT}?{graphs}"));
    assert_eq!(body.content_type, Some("application/sparql-query"));
    assert_eq!(text(&body), query);

    let address = grant().with_via(Via::Address).query(query, &dataset);
    assert_eq!(address.method, Method::Get);
    assert_eq!(address.url, format!("{ENDPOINT}?query={encoded}&{graphs}"));
    assert_eq!((address.content_type, address.body.len()), (None, 0));

    for (endpoint, start) in [
        ("https://example.org/sparql?key=1#part", "key=1&"),
        ("https://example.org/sparql?", ""),
    ] {
        let grant = Grant::new(iri(endpoint)).unwrap().with_via(Via::Address);
        let address = grant.query("ASK {}", &RemoteDataset::default()).url;
        let expected = format!("https://example.org/sparql?{start}query=ASK%20%7B%7D");
        assert_eq!(address, expected);
    }
}

#[test]
fn the_first_word_after_the_declarations_says_what_is_accepted() {
    let accepted = |query: &str| {
        grant()
            .query(query, &RemoteDataset::default())
            .accept
            .unwrap()
    };
    let rows = accepted("select ?s { ?s wdt:P31 wd:Q5 }");
    assert!(rows.starts_with("application/sparql-results+json,"));
    assert!(!rows.contains("turtle") && !rows.contains("csv"));
    let graph = accepted("DESCRIBE <urn:x>");
    assert_eq!(
        graph,
        "text/turtle, application/n-triples;q=0.9, application/rdf+xml;q=0.8, application/ld+json;q=0.5"
    );
    let declared =
        "# SELECT\nBASE <http://a/#x>\r\nPREFIX construct:<http://b/> version '1.2' # x\n";
    assert_eq!(accepted(&format!("{declared}ASK{{}}")), rows);
    assert_eq!(accepted(&format!("{declared}construct WHERE {{}}")), graph);
    for unknown in [
        "",
        "#",
        "PREFIX",
        "DEFINE input:inference \"x\" SELECT * {}",
    ] {
        assert_eq!(accepted(unknown), format!("{rows}, {graph}"));
    }
}

#[test]
fn a_change_needs_its_own_permission() {
    let refused = Err(RemoteError::ReadOnly(iri(ENDPOINT)));
    let dataset = RemoteDataset::default();
    assert_eq!(grant().update("CLEAR ALL", &dataset), refused);
    let change = grant().change_graph(&StoredGraph::Default, GraphChange::Delete);
    assert_eq!(change, refused);

    for via in [Via::Form, Via::Address] {
        let writer = grant().with_writing().with_via(via);
        let request = writer.update("CLEAR ALL", &dataset).unwrap();
        assert_eq!(request.method, Method::Post);
        assert_eq!(
            (text(&request), &request.accept),
            ("update=CLEAR%20ALL", &None)
        );
    }
    let writer = grant().with_writing().with_via(Via::Body);
    let using = RemoteDataset {
        default: vec![iri("urn:a")],
        named: vec![iri("urn:b")],
    };
    let request = writer.update("DELETE WHERE { ?s ?p ?o }", &using).unwrap();
    assert_eq!(
        request.url,
        format!("{ENDPOINT}?using-graph-uri=urn%3Aa&using-named-graph-uri=urn%3Ab")
    );
    assert_eq!(request.content_type, Some("application/sparql-update"));
    for named in ["WITH <urn:c> DELETE", "DELETE"] {
        let using = if named == "DELETE" {
            "USING <urn:c>"
        } else {
            ""
        };
        let update = format!("{named} {{ ?s ?p 1 }} {using} WHERE {{ ?s ?p ?o }}");
        assert_eq!(
            writer.update(
                &update,
                &RemoteDataset {
                    named: vec![iri("urn:b")],
                    ..RemoteDataset::default()
                }
            ),
            Err(RemoteError::DatasetTwice)
        );
        assert!(writer.update(&update, &dataset).is_ok());
    }
}

#[test]
fn a_graph_is_named_in_the_address_or_is_the_address() {
    let writer = grant().with_writing();
    let named = StoredGraph::Named(iri("http://example.org/é?a=1&b=2"));
    let read = writer.read_graph(&named);
    let address = format!("{ENDPOINT}?graph=http%3A%2F%2Fexample.org%2F%C3%A9%3Fa%3D1%26b%3D2");
    assert_eq!((read.method, read.url.as_str()), (Method::Get, &*address));
    assert!(read.accept.unwrap().starts_with("text/turtle, "));
    let look = writer.look_for_graph(&StoredGraph::Default);
    assert_eq!(look.method, Method::Head);
    assert_eq!(look.url, format!("{ENDPOINT}?default"));

    let statement = Triple::new(iri("urn:s"), iri("urn:p"), Literal::from("a\n"));
    let statements = std::slice::from_ref(&statement);
    let direct = StoredGraph::Direct;
    let put = writer
        .change_graph(&direct, GraphChange::Replace(statements))
        .unwrap();
    assert_eq!((put.method, put.url.as_str()), (Method::Put, ENDPOINT));
    assert_eq!(put.content_type, Some("text/turtle; charset=utf-8"));
    assert_eq!(text(&put), "<urn:s> <urn:p> \"a\\n\" .\n");
    let add = writer.change_graph(&named, GraphChange::Add(statements));
    let add = add.unwrap();
    assert_eq!((add.method, &add.body), (Method::Post, &put.body));
    let gone = writer.change_graph(&named, GraphChange::Delete).unwrap();
    assert_eq!((gone.method, gone.url), (Method::Delete, address));
    assert_eq!((gone.content_type, gone.body.len()), (None, 0));
}

#[test]
fn rows_keep_their_types_in_each_format() {
    let node = BlankNode::new("b0").unwrap();
    let rows = Rows {
        variables: vec![Variable::new("a").unwrap(), Variable::new("b").unwrap()],
        rows: vec![
            vec![Some(iri("urn:x").into()), None],
            vec![Some(node.clone().into()), Some(Literal::from(5).into())],
            vec![
                Some(node.into()),
                Some(
                    Literal::new_language_tagged_literal("é", "de")
                        .unwrap()
                        .into(),
                ),
            ],
        ],
    };
    let request = grant().query("SELECT * {}", &RemoteDataset::default());
    let formats = [
        QueryResultsFormat::Json,
        QueryResultsFormat::Xml,
        QueryResultsFormat::Tsv,
    ];
    for format in formats {
        let answered = Answered {
            answer: Answer::Rows(rows.clone()),
            coverage: Default::default(),
            ended: Ended::Complete,
        };
        let mut body = Vec::new();
        write_answer(&answered, AnswerFormat::Results(format), &mut body).unwrap();
        let body = String::from_utf8(body).unwrap();
        let Answer::Rows(read) = request
            .answer(&response(200, format.media_type(), &body))
            .unwrap()
        else {
            panic!("a SELECT gives rows");
        };
        assert_eq!(read.variables, rows.variables);
        assert_eq!(read.rows[0], rows.rows[0]);
        let nodes = [1, 2].map(|row| read.rows[row][0].clone());
        assert_eq!(nodes[0], nodes[1]);
        assert_ne!(
            nodes[0], rows.rows[1][0],
            "a new name for the server's node"
        );
        assert_eq!(
            [1, 2].map(|row| &read.rows[row][1]),
            [1, 2].map(|row| &rows.rows[row][1])
        );
    }
    let csv = request.answer(&response(200, "text/csv", "a\r\n1\r\n"));
    assert_eq!(csv.unwrap_err(), RemoteError::MediaType("text/csv".into()));
}

#[test]
fn a_failure_is_no_answer() {
    let request = grant().query("ASK {}", &RemoteDataset::default());
    let yes = r#"{"head":{},"boolean":true}"#;
    let json = "application/sparql-results+json; charset=utf-8";
    let answer = |status, content_type, body| request.answer(&response(status, content_type, body));
    assert!(matches!(answer(200, json, yes), Ok(Answer::Boolean(true))));
    assert!(matches!(
        answer(200, "application/json", yes),
        Ok(Answer::Boolean(true))
    ));
    for status in [302, 500] {
        let refused = answer(status, json, yes).unwrap_err();
        assert_eq!(refused, RemoteError::Status(status, yes.to_owned()));
    }
    let page = "é".repeat(5000);
    let long = answer(400, "text/html", &page).unwrap_err();
    assert!(matches!(long, RemoteError::Status(400, text) if text.chars().count() == 300));
    for (content_type, body) in [("text/html", "<html>"), ("", yes), ("text/turtle", "")] {
        let media_type = answer(200, content_type, body).unwrap_err();
        assert_eq!(media_type, RemoteError::MediaType(content_type.to_owned()));
    }
    let no_graph = grant()
        .read_graph(&StoredGraph::Default)
        .answer(&response(200, json, yes));
    assert!(matches!(no_graph, Err(RemoteError::MediaType(_))));
    let cut_off = answer(200, json, &yes[..20]).unwrap_err();
    assert!(matches!(cut_off, RemoteError::Unreadable(_)));
}

#[test]
fn a_graph_is_read_against_its_address() {
    let grant = Grant::new(iri("http://example.org/a/b")).unwrap();
    let turtle = "<c> <#p> <> .";
    let graph = |request: &Request| {
        let Answer::Graph(graph) = request
            .answer(&response(200, "text/turtle", turtle))
            .unwrap()
        else {
            panic!("it is a graph");
        };
        graph.quads(View::Live).next().unwrap()
    };
    let quad = graph(&grant.read_graph(&StoredGraph::Direct));
    assert_eq!(quad.subject, iri("http://example.org/a/c").into());
    assert_eq!(quad.predicate, iri("http://example.org/a/b#p"));
    let object: Term = iri("http://example.org/a/b").into();
    assert_eq!(quad.object, object);
    let unknown = grant.query("DEFINE x SELECT", &RemoteDataset::default());
    assert_eq!(graph(&unknown).object, object);
}
