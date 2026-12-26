use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use mere_jsonld::{
    ContextError, Embed, Error, ErrorCode, Framing, Limits, Options, RemoteDocument, compact,
    expand, flatten, frame, from_rdf,
};
use oxrdf::vocab::rdf;
use oxrdf::{BlankNode, GraphName, NamedNode, Quad, Term};
use serde_json::{Map, Value, json};

fn no_contexts(_: &str) -> Result<RemoteDocument, ContextError> {
    Err(ContextError::NotSupplied)
}

fn holding(mut outer: Value, key: &str, inner: Value) -> Value {
    outer[key] = inner;
    outer
}

fn nodes(depth: usize) -> Value {
    (0..depth).fold(json!({ "@id": "http://e/leaf" }), |inner, at| {
        holding(
            json!({ "@id": format!("http://e/{at}") }),
            "http://e/p",
            inner,
        )
    })
}

fn lists(depth: usize) -> Value {
    let list = (0..depth).fold(json!("leaf"), |inner, _| {
        holding(json!({}), "@list", Value::Array(vec![inner]))
    });
    holding(json!({}), "http://e/p", list)
}

fn scoped(depth: usize) -> Value {
    (0..depth).fold(json!({}), |inner, _| {
        let context = json!({ "p": { "@id": "http://e/p", "@context": {} } });
        holding(json!({ "@context": context }), "p", inner)
    })
}

fn scopes_in_a_context(depth: usize) -> Value {
    let context = (0..depth).fold(json!({}), |inner, _| {
        let term = holding(json!({ "@id": "http://e/p" }), "@context", inner);
        holding(json!({}), "p", term)
    });
    holding(json!({ "@id": "http://e/a" }), "@context", context)
}

fn terms_that_need_the_next(count: usize) -> Value {
    let context: Map<String, Value> = (0..count)
        .map(|at| (format!("t{at:05}"), format!("t{:05}:x", at + 1).into()))
        .collect();
    holding(json!({ "@id": "http://e/a" }), "@context", context.into())
}

#[test]
fn a_document_at_the_limit_fits_an_ordinary_thread() {
    let options = Options::default();
    let deepest = |build: fn(usize) -> Value| {
        (1..=options.limits.depth)
            .take_while(|depth| expand(&build(*depth), &options, &no_contexts).is_ok())
            .last()
            .expect("one level fits")
    };
    let shapes = [
        nodes,
        lists,
        scoped,
        scopes_in_a_context,
        terms_that_need_the_next,
    ];
    for build in shapes {
        let depth = deepest(build);
        assert!(depth >= 60, "only {depth} levels");
        let document = build(depth);
        let context = json!({ "@vocab": "http://e/" });
        compact(&document, &context, &options, &no_contexts).unwrap();
        flatten(&document, Some(&context), &options, &no_contexts).unwrap();
    }
}

#[test]
fn a_document_past_the_limit_is_refused() {
    let options = Options::default();
    let shapes = [
        nodes,
        lists,
        scoped,
        scopes_in_a_context,
        terms_that_need_the_next,
    ];
    for build in shapes {
        for depth in [options.limits.depth + 1, 5_000] {
            let document = build(depth);
            let refused = Err(Error::TooDeep(options.limits.depth));
            assert_eq!(expand(&document, &options, &no_contexts), refused);
            std::mem::forget(document);
        }
    }
}

#[test]
fn lists_nested_past_the_limit_stay_as_statements() {
    let node = |name: String| BlankNode::new(name).unwrap();
    let predicate = NamedNode::new("http://e/p").unwrap();
    let mut quads = Vec::new();
    let mut state = |subject: BlankNode, predicate: NamedNode, object: Term| {
        quads.push(Quad::new(
            subject,
            predicate,
            object,
            GraphName::DefaultGraph,
        ));
    };
    state(node("holder".into()), predicate, node("l0".into()).into());
    for at in 0..20_000 {
        let next = node(format!("l{}", at + 1)).into();
        state(node(format!("l{at}")), rdf::FIRST.into_owned(), next);
        let end = rdf::NIL.into_owned().into();
        state(node(format!("l{at}")), rdf::REST.into_owned(), end);
    }
    let options = Options::default();
    let document = from_rdf(&quads, &options).unwrap();
    let text = serde_json::to_vec(&document).unwrap();
    let again: Value = serde_json::from_slice(&text).unwrap();
    let expanded = expand(&again, &options, &no_contexts).unwrap();
    assert_eq!(expanded, document);
    let count = move || {
        let quads = oxjsonld::JsonLdParser::new().for_slice(&text);
        quads.map(Result::unwrap).count()
    };
    let reader = std::thread::Builder::new().stack_size(64 << 20);
    let kept = reader.spawn(count).unwrap().join().unwrap();
    assert_eq!(kept, quads.len());
}

fn chain(length: usize) -> Value {
    let link = |at| json!({ "@id": format!("http://e/{at}"), "http://e/p": { "@id": format!("http://e/{}", at + 1) } });
    (0..length).map(link).collect()
}

/// Each node names the next one twice, so each step doubles what `@always` shows.
fn doubling(steps: usize) -> Value {
    let step = |at| {
        let next = json!({ "@id": format!("http://e/{}", at + 1) });
        json!({ "@id": format!("http://e/{at}"), "http://e/p": next, "http://e/q": next })
    };
    (0..steps).map(step).collect()
}

#[test]
fn a_framed_document_stays_within_its_limits() {
    let framed = |data: &Value, embed: Embed, limits: Limits| {
        let framing = Framing {
            embed,
            ..Framing::default()
        };
        let options = Options {
            limits,
            ..Options::default()
        };
        let first = json!({ "@id": "http://e/0" });
        frame(data, &first, &framing, &options, &no_contexts)
    };
    let limits = Limits::default();
    assert!(framed(&chain(limits.depth - 1), Embed::Once, limits).is_ok());
    for length in [limits.depth, 5_000] {
        let too_deep = Err(Error::TooDeep(limits.depth));
        assert_eq!(framed(&chain(length), Embed::Once, limits), too_deep);
        assert!(framed(&chain(length), Embed::Never, limits).is_ok());
    }
    let limits = Limits {
        framed_size: 10_000,
        ..limits
    };
    assert!(framed(&doubling(60), Embed::Once, limits).is_ok());
    assert!(framed(&doubling(10), Embed::Always, limits).is_ok());
    let too_large = Err(Error::TooLarge(10_000));
    assert_eq!(framed(&doubling(60), Embed::Always, limits), too_large);
}

#[test]
fn contexts_that_name_each_other_stop_at_the_limit() {
    let contexts: HashMap<String, Arc<Value>> = (0..200)
        .map(|at| {
            let next = json!({ "@context": format!("http://e/context/{}", at + 1) });
            (format!("http://e/context/{at}"), Arc::new(next))
        })
        .collect();
    let document = json!({ "@context": "http://e/context/0", "@id": "http://e/a" });
    let options = Options {
        limits: Limits {
            remote_contexts: 8,
            ..Limits::default()
        },
        ..Options::default()
    };
    let error = expand(&document, &options, &contexts).unwrap_err();
    assert_eq!(error.code(), Some(ErrorCode::ContextOverflow));
}

fn names(at: usize) -> String {
    format!("http://e/context/{at}")
}

/// Two terms, each with a context of its own.
fn twice(context: &Value) -> Value {
    let term = json!({ "@id": "http://e/p", "@context": context });
    json!({ "@context": { "a": term, "b": term } })
}

#[test]
fn a_small_context_cannot_ask_for_endless_work() {
    let options = Options {
        limits: Limits {
            context_terms: 10_000,
            ..Limits::default()
        },
        ..Options::default()
    };
    let document = json!({ "@context": names(0), "@id": "http://e/a" });
    let read = |contexts: Vec<Value>| {
        let contexts = contexts.into_iter().map(Arc::new).enumerate();
        let contexts: HashMap<String, Arc<Value>> =
            contexts.map(|(at, context)| (names(at), context)).collect();
        expand(&document, &options, &contexts).map_err(|error| error.to_string())
    };
    let itself = twice(&json!({ "@import": names(0) }));
    let error = read(vec![itself]).unwrap_err();
    assert_eq!(error, "the document nests more than 128 levels");
    // Each names the next one twice, and so the last one is processed 2^count times
    let doubling = |count: usize| {
        let steps = (1..=count).map(|at| twice(&json!(names(at))));
        steps.chain([json!({ "@context": {} })]).collect()
    };
    assert!(read(doubling(8)).is_ok());
    let error = read(doubling(30)).unwrap_err();
    assert!(error.contains("context overflow: a context defines more than 10000 terms"));
}

#[test]
fn each_use_of_a_context_has_the_limit_for_itself() {
    let document = |terms: usize| {
        let context: Map<String, Value> = (0..terms)
            .map(|at| (format!("t{at}"), format!("http://e/{at}").into()))
            .collect();
        let node = |at| json!({ "@context": [context, { "p": format!("http://e/p{at}") }] });
        (0..20).map(node).collect::<Value>()
    };
    let options = Options {
        limits: Limits {
            context_terms: 23,
            ..Limits::default()
        },
        ..Options::default()
    };
    // Two contexts, twenty terms and one more
    assert!(expand(&document(20), &options, &no_contexts).is_ok());
    let error = expand(&document(21), &options, &no_contexts).unwrap_err();
    assert_eq!(error.code(), Some(ErrorCode::ContextOverflow));
}

#[test]
fn a_context_that_is_not_supplied_is_named() {
    let document = json!({ "@context": "http://e/context", "@id": "http://e/a" });
    let needed = Err(Error::ContextNeeded("http://e/context".to_owned()));
    let options = Options::default();
    assert_eq!(expand(&document, &options, &no_contexts), needed);
}

#[test]
fn work_stops_when_it_is_interrupted() {
    let flag = Arc::new(AtomicBool::new(false));
    let options = Options {
        interrupt: Some(Arc::clone(&flag)),
        ..Options::default()
    };
    let document = nodes(3);
    let context = json!({});
    assert!(expand(&document, &options, &no_contexts).is_ok());
    flag.store(true, Ordering::Relaxed);
    let cancelled = Err(Error::Cancelled);
    assert_eq!(expand(&document, &options, &no_contexts), cancelled);
    assert_eq!(
        compact(&document, &context, &options, &no_contexts),
        cancelled
    );
    assert_eq!(flatten(&document, None, &options, &no_contexts), cancelled);
    let framing = Framing::default();
    assert_eq!(
        frame(&document, &context, &framing, &options, &no_contexts),
        cancelled
    );
}
