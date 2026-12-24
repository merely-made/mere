use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

use oxrdf::{BaseDirection, Dataset, Literal, NamedNode, Quad};
use oxrdfio::{JsonLdProfile, RdfFormat};
use sparesults::{QueryResultsFormat, QueryResultsParser, SliceQueryResultsParserOutput};
use spareval::ExpressionTerm;

use super::super::{AnswerFormat, WriteError, sparql_on, write_answer};
use super::*;
use crate::ContextCache;

fn dataset(trig: &str) -> IndexedDataset {
    let prefixes = "@prefix : <http://e/> . @prefix xsd: <http://www.w3.org/2001/XMLSchema#> .";
    crate::parse_trig(&format!("{prefixes}\n{trig}"), None).unwrap()
}

fn people() -> IndexedDataset {
    let mut trig = String::new();
    for i in 0..12 {
        let (next, far, age) = ((i + 1) % 12, (i * 5) % 12, 20 + i % 4);
        trig += &format!(":p{i} :knows :p{next}, :p{far} ; :age {age} .\n");
        if i % 3 == 0 {
            trig += &format!(":p{i} :name \"P{i}\"@en .\n:g{i} {{ :p{i} :likes :p{far} }}\n");
        }
    }
    dataset(&trig)
}

fn options(limits: QueryLimits, cancellation: Option<CancellationToken>) -> QueryOptions {
    QueryOptions {
        base_iri: Some("http://e/".into()),
        limits,
        cancellation,
        ..QueryOptions::default()
    }
}

fn ask(data: &IndexedDataset, query: &str, limits: QueryLimits) -> Result<Answered, QueryError> {
    let query = format!("PREFIX : <http://e/> {query}");
    sparql_on(data, &query, View::Live, options(limits, None))
}

fn all(data: &IndexedDataset, query: &str) -> Answered {
    let answered = ask(data, query, QueryLimits::default()).unwrap();
    assert_eq!(answered.ended, Ended::Complete, "{query}");
    answered
}

fn rows(answered: &Answered) -> Vec<Vec<Option<String>>> {
    answered.table(ToString::to_string).1
}

const ENDLESS: &str = "?a ?p ?b . ?c ?q ?d . ?e ?r ?f . ?g ?s ?h . ?i ?t ?j . ?k ?u ?l";

const QUERIES: [&str; 18] = [
    "SELECT * WHERE { ?s :knows ?o }",
    "SELECT ?s ?n WHERE { ?s :age ?a OPTIONAL { ?s :name ?n } }",
    "SELECT ?s WHERE { ?s :age ?a MINUS { ?s :name ?n } }",
    "SELECT ?s WHERE { ?s :age ?a FILTER NOT EXISTS { ?s :name ?n } }",
    "SELECT ?s WHERE { ?s :age ?a FILTER EXISTS { ?s :knows ?o . ?o :name ?n } }",
    "SELECT ?s ?b WHERE { ?s :age ?a BIND(EXISTS { ?s :name ?n } AS ?b) }",
    "SELECT ?s (IF(EXISTS { ?s :name ?n }, 1, 2) AS ?b) WHERE { ?s :age ?a }",
    "SELECT ?s WHERE { ?s :age ?a FILTER(COALESCE(EXISTS { ?s :name ?n }, true)) }",
    "SELECT DISTINCT ?a WHERE { ?s :age ?a }",
    "SELECT (COUNT(*) AS ?n) WHERE { ?s ?p ?o }",
    "SELECT ?a (COUNT(?s) AS ?n) (SAMPLE(?a) AS ?m) WHERE { ?s :age ?a } GROUP BY ?a",
    "SELECT ?a WHERE { ?s :age ?a } GROUP BY ?a HAVING(COUNT(*) > 2)",
    "SELECT ?s WHERE { :p0 :knows+ ?s }",
    "SELECT ?s WHERE { { ?s :name ?n } UNION { ?s :age 21 } }",
    "SELECT ?s ?t WHERE { ?s :name ?n { SELECT (MAX(?a) AS ?t) WHERE { ?x :age ?a } } }",
    "SELECT ?g ?s WHERE { GRAPH ?g { ?s :likes ?o } ?s :knows ?o }",
    "CONSTRUCT { ?o :knownBy ?s } WHERE { ?s :knows ?o }",
    "DESCRIBE ?s WHERE { ?s :name ?n }",
];

fn counted(rows: Vec<Vec<Option<String>>>) -> HashMap<Vec<Option<String>>, usize> {
    let mut counts = HashMap::new();
    for row in rows {
        *counts.entry(row).or_default() += 1;
    }
    counts
}

/// Cancels at each point where the evaluator can stop.
fn cut_short(query: &str, data: &IndexedDataset, mut check: impl FnMut(&Answered)) {
    let query = format!("PREFIX : <http://e/> {query}");
    for point in 0.. {
        let calls = AtomicUsize::new(0);
        let token =
            CancellationToken::with_check(move || calls.fetch_add(1, Ordering::Relaxed) >= point);
        let options = options(QueryLimits::default(), Some(token));
        match sparql_on(data, &query, View::Live, options) {
            Ok(answered) => {
                check(&answered);
                if answered.ended == Ended::Complete {
                    return;
                }
                assert_eq!(answered.ended, Ended::Cancelled);
            },
            Err(error) => assert_eq!(error, QueryError::Cancelled),
        }
    }
}

#[test]
fn what_a_cancelled_query_gave_is_right() {
    let data = people();
    for query in QUERIES {
        let whole = counted(rows(&all(&data, query)));
        cut_short(query, &data, |answered| {
            let part = counted(rows(answered));
            let right = part
                .iter()
                .all(|(row, n)| whole.get(row).is_some_and(|all| n <= all));
            assert!(right, "{query}: {part:?} is not a part of {whole:?}");
            if answered.ended == Ended::Complete {
                assert_eq!(part, whole, "{query}");
            }
        });
    }
}

#[test]
fn a_cancelled_order_is_a_beginning() {
    let data = people();
    let query = "SELECT ?a ?s WHERE { ?s :age ?a } ORDER BY ?a DESC(?s)";
    let whole = rows(&all(&data, query));
    cut_short(query, &data, |answered| {
        assert!(whole.starts_with(&rows(answered)));
    });
}

#[test]
fn a_cancelled_ask_has_no_answer() {
    let data = people();
    for (query, truth) in [
        ("ASK { ?s :name ?n . ?s :age 23 }", true),
        ("ASK { ?s :age ?a FILTER(?a > 30) }", false),
        ("ASK { ?s :age ?a FILTER NOT EXISTS { ?s :age ?b } }", false),
    ] {
        cut_short(query, &data, |answered| {
            assert!(matches!(answered.answer, Answer::Boolean(value) if value == truth));
            assert_eq!(answered.ended, Ended::Complete);
        });
    }
}

#[test]
fn a_row_limit_says_whether_there_was_more() {
    let data = people();
    for query in [
        "SELECT ?s WHERE { ?s :age ?a }",
        "CONSTRUCT { ?s :old ?a } WHERE { ?s :age ?a }",
    ] {
        for (limit, given, ended) in [
            (0, 0, Ended::Limited(Limit::Rows(0))),
            (11, 11, Ended::Limited(Limit::Rows(11))),
            (12, 12, Ended::Complete),
            (13, 12, Ended::Complete),
        ] {
            let limits = QueryLimits {
                rows: Some(limit),
                ..QueryLimits::default()
            };
            let answered = ask(&data, query, limits).unwrap();
            assert_eq!((rows(&answered).len(), answered.ended), (given, ended));
        }
    }
    let nothing = QueryLimits {
        rows: Some(0),
        ..QueryLimits::default()
    };
    let answered = ask(&data, "SELECT * WHERE { ?s :none ?o }", nothing).unwrap();
    assert_eq!(answered.ended, Ended::Complete);
}

#[test]
fn a_time_limit_stops_a_query_that_reads_nothing_more() {
    let data = people();
    let time = Duration::from_millis(30);
    let limits = QueryLimits {
        time: Some(time),
        ..QueryLimits::default()
    };
    let start = Instant::now();
    let query = format!("SELECT (COUNT(*) AS ?n) WHERE {{ {ENDLESS} }}");
    let answered = ask(&data, &query, limits).unwrap();
    assert_eq!(answered.ended, Ended::Limited(Limit::Time(time)));
    assert!(rows(&answered).is_empty());

    let never = "STRLEN(STR(?a)) + STRLEN(STR(?l)) < 0";
    let query = format!("ASK {{ {ENDLESS} FILTER({never}) }}");
    let error = ask(&data, &query, limits).unwrap_err();
    assert_eq!(error, QueryError::Limited(Limit::Time(time)));
    assert_eq!(error.to_string(), "no answer within 30ms");
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn a_memory_limit_stops_what_keeps_or_computes_too_much() {
    let data = people();
    let limited = |query: &str, bytes: usize| {
        let limits = QueryLimits {
            memory: Some(bytes),
            ..QueryLimits::default()
        };
        ask(&data, query, limits)
    };
    for query in [
        "SELECT ?s ?a WHERE { ?s :age ?a } ORDER BY ?a ?s",
        "SELECT DISTINCT ?s ?o WHERE { ?s ?p ?o }",
        "SELECT ?s (MIN(?p) AS ?n) WHERE { ?s ?p ?o } GROUP BY ?s",
        "SELECT ?s WHERE { ?s :age ?a MINUS { ?t ?p ?s ; :name ?n } }",
        "SELECT ?s WHERE { :p0 :knows+ ?s }",
        "SELECT (CONCAT(STR(?s), STR(?o)) AS ?both) WHERE { ?s ?p ?o }",
        "SELECT (GROUP_CONCAT(STR(?s)) AS ?all) WHERE { ?s ?p ?o }",
    ] {
        let whole = rows(&all(&data, query));
        let answered = limited(query, 200).unwrap();
        assert_eq!(
            answered.ended,
            Ended::Limited(Limit::Memory(200)),
            "{query}"
        );
        let given = rows(&answered);
        assert!(given.iter().all(|row| whole.contains(row)), "{query}");
        let answered = limited(query, 20_000).unwrap();
        assert_eq!(answered.ended, Ended::Complete, "{query}");
        assert_eq!(rows(&answered).len(), whole.len(), "{query}");
    }
    let nobody = "ASK { { SELECT ?s (MIN(?p) AS ?n) { ?s ?p ?o } GROUP BY ?s } FILTER(?n = 1) }";
    let error = limited(nobody, 200);
    assert_eq!(
        error.unwrap_err().to_string(),
        "no answer within 200 bytes of memory"
    );
}

#[test]
fn a_caller_can_cancel_before_the_time_is_over() {
    let data = people();
    let token = CancellationToken::new();
    let limits = QueryLimits {
        time: Some(Duration::from_secs(3600)),
        ..QueryLimits::default()
    };
    let query = format!("SELECT * WHERE {{ {ENDLESS} }}");
    let answering = data
        .read(View::Live)
        .query(&query, options(limits, Some(token.clone())))
        .unwrap();
    let Answer::Rows(Rows { mut rows, .. }) = answering.answer else {
        panic!("a SELECT gives rows");
    };
    assert!(rows.next().unwrap().is_ok());
    assert_eq!(rows.ended(), None);
    token.cancel();
    assert!(rows.next().is_none());
    assert_eq!(rows.ended(), Some(Ended::Cancelled));
}

#[test]
fn the_first_row_comes_before_the_last_one_is_known() {
    let data = people();
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    let token = CancellationToken::with_check(move || {
        counter.fetch_add(1, Ordering::Relaxed);
        false
    });
    let answering = data
        .read(View::Live)
        .query(
            &format!("SELECT * WHERE {{ {ENDLESS} }}"),
            options(QueryLimits::default(), Some(token)),
        )
        .unwrap();
    let Answer::Rows(Rows { rows, .. }) = answering.answer else {
        panic!("a SELECT gives rows");
    };
    assert_eq!(rows.take(100).filter(Result::is_ok).count(), 100);
    assert!(calls.load(Ordering::Relaxed) < 1_000);
}

#[test]
fn a_query_that_cannot_run_says_why() {
    let data = people();
    let run = |query: &str, base: &str| {
        let options = QueryOptions {
            base_iri: Some(base.into()),
            ..QueryOptions::default()
        };
        sparql_on(&data, query, View::Live, options)
    };
    let known = "ASK { <p0> <knows> <p1> }";
    assert!(matches!(
        run(known, "http://e/").unwrap().answer,
        Answer::Boolean(true)
    ));
    assert!(matches!(run(known, "e"), Err(QueryError::Base(_))));
    assert!(matches!(
        run("ASK {", "http://e/"),
        Err(QueryError::Syntax(_))
    ));
    let elsewhere = "SELECT * WHERE { SERVICE <http://e/> { ?s ?p ?o } }";
    assert!(matches!(
        run(elsewhere, "http://e/"),
        Err(QueryError::Evaluation(_))
    ));
}

/// One term of each kind, and the ones that a format could lose.
fn terms() -> Vec<Term> {
    let iri = NamedNode::new("http://e/a,b").unwrap();
    let integer = NamedNode::new("http://www.w3.org/2001/XMLSchema#integer").unwrap();
    let own = NamedNode::new("http://e/unit").unwrap();
    let direction = Literal::new_directional_language_tagged_literal(
        "\u{5e9}\u{5dc}\u{5d5}\u{5dd}",
        "he",
        BaseDirection::Rtl,
    );
    let greeting = Literal::new_language_tagged_literal("hi, \"you\"\n\tthere", "en").unwrap();
    let triple = |object: Term| Term::from(Triple::new(iri.clone(), own.clone(), object));
    vec![
        iri.clone().into(),
        Literal::new_simple_literal("").into(),
        Literal::new_simple_literal("a\\b, 'c'").into(),
        Literal::new_typed_literal("007", integer).into(),
        Literal::new_typed_literal("5 kg", own.clone()).into(),
        greeting.clone().into(),
        direction.unwrap().into(),
        triple(greeting.into()),
        triple(triple(Literal::from(1.5).into())),
    ]
}

fn held(terms: Vec<Term>) -> IndexedDataset {
    let own = |local: String| NamedNode::new(format!("http://e/{local}")).unwrap();
    let quads = terms.into_iter().enumerate().map(|(i, term)| {
        let quad = Quad::new(
            own(format!("s{i}")),
            own("p".into()),
            term,
            GraphName::DefaultGraph,
        );
        (quad, true)
    });
    IndexedDataset::from_quads(quads)
}

#[test]
fn a_query_computes_with_the_values_of_the_terms() {
    let mut terms = terms();
    let data = held(terms.clone());
    // The dataset does not have these.
    let others = [
        ("x", "integer"),
        ("300", "byte"),
        ("1.50", "decimal"),
        ("1", "boolean"),
        ("2026-12-23", "date"),
    ];
    terms.extend(others.map(|(text, datatype)| {
        let datatype = NamedNode::new(format!("http://www.w3.org/2001/XMLSchema#{datatype}"));
        Literal::new_typed_literal(text, datatype.unwrap()).into()
    }));
    let read = data.read(View::Live);
    for term in terms {
        let id = read.internalize_term(term.clone()).unwrap();
        let value = read.externalize_expression_term(id).unwrap();
        assert!(value == ExpressionTerm::from(term.clone()), "{term}");
    }
}

fn written(answered: &Answered, format: AnswerFormat) -> Result<Vec<u8>, WriteError> {
    let mut bytes = Vec::new();
    write_answer(answered, format, &mut bytes).map(|()| bytes)
}

#[test]
fn rows_keep_their_terms_in_each_format_that_can_carry_them() {
    let data = held(terms());
    let answered = all(
        &data,
        "SELECT ?s ?o ?none WHERE { ?s :p ?o OPTIONAL { ?s :none ?none } }",
    );
    let Answer::Rows(want) = &answered.answer else {
        panic!("a SELECT gives rows");
    };
    assert_eq!(want.rows.len(), terms().len());
    for format in [
        QueryResultsFormat::Json,
        QueryResultsFormat::Xml,
        QueryResultsFormat::Tsv,
    ] {
        let bytes = written(&answered, AnswerFormat::Results(format)).unwrap();
        let read = QueryResultsParser::from_format(format)
            .for_slice(&bytes)
            .unwrap();
        let SliceQueryResultsParserOutput::Solutions(solutions) = read else {
            panic!("{format} gives rows");
        };
        let got = Rows {
            variables: solutions.variables().to_vec(),
            rows: solutions
                .map(|solution| solution.unwrap().into_values())
                .collect::<Vec<_>>(),
        };
        assert_eq!(&got, want, "{format}");
    }
    let csv = written(&answered, AnswerFormat::Results(QueryResultsFormat::Csv)).unwrap();
    let csv = String::from_utf8(csv).unwrap();
    assert!(csv.starts_with("s,o,none\r\nhttp://e/s0,\"http://e/a,b\",\r\n"));
}

#[test]
fn a_graph_keeps_its_terms_in_each_format_that_can_carry_them() {
    let without_triples: Vec<_> = terms()
        .into_iter()
        .filter(|term| !matches!(term, Term::Triple(_)))
        .collect();
    let read = |format: RdfFormat, bytes: &[u8]| -> Dataset {
        crate::formats::parse::parse(format, bytes, None, ContextCache::new())
            .unwrap()
            .quads(View::Live)
            .collect()
    };
    let check = |terms: Vec<Term>, formats: &[RdfFormat]| {
        let data = held(terms);
        let answered = all(&data, "CONSTRUCT WHERE { ?s ?p ?o }");
        let want: Dataset = data.quads(View::Live).collect();
        for &format in formats {
            let bytes = written(&answered, AnswerFormat::Graph(format)).unwrap();
            assert_eq!(read(format, &bytes), want, "{format}");
        }
        answered
    };
    let streaming = RdfFormat::JsonLd {
        profile: JsonLdProfile::Streaming.into(),
    };
    let json_ld = RdfFormat::JsonLd {
        profile: Default::default(),
    };
    check(without_triples, &[json_ld, streaming]);
    let answered = check(
        terms(),
        &[
            RdfFormat::Turtle,
            RdfFormat::NTriples,
            RdfFormat::TriG,
            RdfFormat::NQuads,
            RdfFormat::RdfXml,
        ],
    );
    for format in [json_ld, streaming] {
        let error = written(&answered, AnswerFormat::Graph(format)).unwrap_err();
        assert!(matches!(error, WriteError::Io(_)), "{error}");
    }
}

#[test]
fn a_format_refuses_what_it_cannot_say() {
    let data = people();
    let refused = |query, format| {
        let error = written(&all(&data, query), format).unwrap_err();
        assert!(matches!(error, WriteError::Format { .. }));
        error.to_string()
    };
    let csv = AnswerFormat::Results(QueryResultsFormat::Csv);
    let turtle = AnswerFormat::Graph(RdfFormat::Turtle);
    assert_eq!(
        refused("ASK {}", csv),
        "SPARQL Results in CSV cannot hold a yes or no"
    );
    assert_eq!(refused(QUERIES[0], turtle), "Turtle cannot hold rows");
    assert_eq!(
        refused("CONSTRUCT WHERE { ?s :age ?a }", csv),
        "SPARQL Results in CSV cannot hold a graph"
    );
}

#[test]
fn an_answer_written_as_it_comes_is_the_same_document() {
    let data = people();
    for (query, format) in [
        (QUERIES[1], AnswerFormat::Results(QueryResultsFormat::Json)),
        ("ASK {}", AnswerFormat::Results(QueryResultsFormat::Xml)),
        (QUERIES[16], AnswerFormat::Graph(RdfFormat::NTriples)),
    ] {
        let start = || {
            let query = format!("PREFIX : <http://e/> {query}");
            data.read(View::Live)
                .query(&query, QueryOptions::default())
                .unwrap()
        };
        let mut streamed = Vec::new();
        let ended = start().write(format, &mut streamed).unwrap();
        assert_eq!(ended, Ended::Complete);
        let whole = written(&start().finish().unwrap(), format).unwrap();
        let lines = |bytes: &[u8]| {
            let text = String::from_utf8(bytes.to_vec()).unwrap();
            let mut lines: Vec<_> = text.lines().map(str::to_owned).collect();
            lines.sort();
            lines
        };
        assert_eq!(lines(&streamed), lines(&whole), "{query}");
    }
}

#[test]
fn an_answer_can_leave_the_thread_that_found_it() {
    fn sent<T: Send>() {}
    sent::<(IndexedDataset, QueryOptions, Answered, QueryError)>();
}
