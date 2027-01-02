//! The reader that loads files against the expansion: over documents by chance, the two find the same statements, or
//! both find a mistake.

mod made_up;

use made_up::{Json, Random};
use mere_jsonld::{ContextError, Options, RemoteDocument, expand};
use oxjsonld::JsonLdParser;
use oxrdf::vocab::{rdf, xsd};
use oxrdf::{
    BaseDirection, BlankNode, Dataset, GraphName, Literal, NamedNode, NamedOrBlankNode, Quad, Term,
};
use oxrdfcanon::CanonicalizationAlgorithm;
use serde_json::Value;

#[derive(Debug, PartialEq)]
struct Mistake;

/// The statements of an expanded document, as in "Deserialize JSON-LD to RDF"
#[derive(Default)]
struct Statements(Vec<Quad>);

fn items(value: &Value) -> &[Value] {
    value
        .as_array()
        .map_or(std::slice::from_ref(value), Vec::as_slice)
}

/// Relative IRIs name nothing.
fn name(id: &Value) -> Option<NamedOrBlankNode> {
    let id = id.as_str()?;
    match id.strip_prefix("_:") {
        Some(label) => BlankNode::new(label.to_owned()).ok().map(Into::into),
        None => NamedNode::new(id.to_owned()).ok().map(Into::into),
    }
}

impl Statements {
    fn push(
        &mut self,
        subject: Option<&NamedOrBlankNode>,
        predicate: &str,
        object: Option<Term>,
        graph: Option<&GraphName>,
    ) {
        if let (Some(subject), Ok(predicate), Some(object), Some(graph)) =
            (subject, NamedNode::new(predicate.to_owned()), object, graph)
        {
            let (subject, graph) = (subject.clone(), graph.clone());
            self.0.push(Quad::new(subject, predicate, object, graph));
        }
    }

    fn node(
        &mut self,
        node: &Value,
        graph: Option<&GraphName>,
    ) -> Result<Option<NamedOrBlankNode>, Mistake> {
        let subject = match node.get("@id") {
            Some(id) => name(id),
            None => Some(BlankNode::default().into()),
        };
        for (key, values) in node.as_object().ok_or(Mistake)? {
            match key.as_str() {
                "@id" | "@index" | "@language" | "@direction" => {},
                "@type" => {
                    for kind in items(values) {
                        let kind = name(kind).map(Into::into);
                        self.push(subject.as_ref(), rdf::TYPE.as_str(), kind, graph);
                    }
                },
                "@graph" => {
                    let named = subject.clone().map(Into::into);
                    self.graph(values, named.as_ref())?;
                },
                "@included" => {
                    for node in items(values) {
                        self.node(node, graph)?;
                    }
                },
                "@reverse" => {
                    for (property, nodes) in values.as_object().ok_or(Mistake)? {
                        for node in items(nodes) {
                            let from = self.node(node, graph)?;
                            let to = subject.clone().map(Into::into);
                            self.push(from.as_ref(), property, to, graph);
                        }
                    }
                },
                property => {
                    for value in items(values) {
                        let object = self.object(value, graph)?;
                        self.push(subject.as_ref(), property, object, graph);
                    }
                },
            }
        }
        Ok(subject)
    }

    /// Only nodes say something in it, also those of a list.
    fn graph(&mut self, values: &Value, graph: Option<&GraphName>) -> Result<(), Mistake> {
        for value in items(values) {
            if let Some(list) = value.get("@list") {
                self.graph(list, graph)?;
            } else if value.get("@value").is_none() {
                self.node(value, graph)?;
            }
        }
        Ok(())
    }

    fn object(
        &mut self,
        value: &Value,
        graph: Option<&GraphName>,
    ) -> Result<Option<Term>, Mistake> {
        if value.get("@value").is_some() {
            return literal(value);
        }
        let Some(list) = value.get("@list") else {
            return Ok(self.node(value, graph)?.map(Into::into));
        };
        has_only(value, &["@list", "@index"])?;
        let mut rest: Term = rdf::NIL.into();
        for item in items(list).iter().rev() {
            let place = BlankNode::default().into();
            let first = self.object(item, graph)?;
            self.push(Some(&place), rdf::FIRST.as_str(), first, graph);
            self.push(Some(&place), rdf::REST.as_str(), Some(rest), graph);
            rest = place.into();
        }
        Ok(Some(rest))
    }
}

/// The key of a map can give a literal or a list what only a node can have. The expansion doesn't see it.
fn has_only(value: &Value, allowed: &[&str]) -> Result<(), Mistake> {
    let mut keys = value.as_object().ok_or(Mistake)?.keys();
    let is_right = keys.all(|key| allowed.contains(&key.as_str()));
    is_right.then_some(()).ok_or(Mistake)
}

fn literal(value: &Value) -> Result<Option<Term>, Mistake> {
    let kinds = value.get("@type").map_or(&[][..], items);
    let is_iri = |kind| matches!(name(kind), Some(NamedOrBlankNode::NamedNode(_)));
    if let [kind, ..] = kinds
        && !kinds.contains(&"@json".into())
        && !is_iri(kind)
    {
        return Ok(None);
    }
    has_only(
        value,
        match kinds {
            [] => &["@value", "@language", "@direction", "@index"],
            [_] => &["@value", "@type", "@index"],
            _ => &[],
        },
    )?;
    let content = &value["@value"];
    if kinds == ["@json"] {
        let json = rdf::JSON;
        return Ok(Some(
            Literal::new_typed_unchecked(content.to_string(), json).into(),
        ));
    }
    let (text, datatype) = match content {
        Value::String(text) => (text.clone(), xsd::STRING),
        Value::Number(number) if number.is_f64() => {
            (format!("{:E}", number.as_f64().unwrap()), xsd::DOUBLE)
        },
        Value::Number(number) => (number.to_string(), xsd::INTEGER),
        Value::Bool(value) => (value.to_string(), xsd::BOOLEAN),
        _ => return Err(Mistake),
    };
    Ok(match (kinds, value.get("@language")) {
        ([kind], _) => match name(kind) {
            Some(NamedOrBlankNode::NamedNode(kind)) => {
                Some(Literal::new_typed_unchecked(text, kind).into())
            },
            _ => None,
        },
        (_, Some(language)) => {
            let language = language.as_str().ok_or(Mistake)?.to_ascii_lowercase();
            // RDF 1.2 has literals with both
            let direction = match value.get("@direction").and_then(Value::as_str) {
                Some("ltr") => Some(BaseDirection::Ltr),
                Some("rtl") => Some(BaseDirection::Rtl),
                _ => None,
            };
            let literal = match direction {
                Some(direction) => {
                    Literal::new_directional_language_tagged(text, language, direction)
                },
                None => Literal::new_language_tagged(text, language),
            };
            literal.ok().map(Into::into)
        },
        _ => Some(Literal::new_typed_unchecked(text, datatype).into()),
    })
}

fn canonical(quads: Vec<Quad>) -> Dataset {
    let mut dataset: Dataset = quads.into_iter().collect();
    dataset = oxrdfcanon::RdfCanonicalizer::new(CanonicalizationAlgorithm::Unstable)
        .canonicalize_dataset(dataset.iter())
        .expect("unstable canonicalization")
        .collect();
    dataset
}

fn by_expansion(document: &str, options: &Options) -> Result<Vec<Quad>, Mistake> {
    let document: Value = serde_json::from_str(document).map_err(|_| Mistake)?;
    let none = |_: &str| -> Result<RemoteDocument, ContextError> { Err(ContextError::NotSupplied) };
    let expanded = expand(&document, options, &none).map_err(|_| Mistake)?;
    let mut statements = Statements::default();
    for node in items(&expanded) {
        statements.node(node, Some(&GraphName::DefaultGraph))?;
    }
    Ok(statements.0)
}

fn by_reader(document: &str, options: &Options) -> Result<Vec<Quad>, Mistake> {
    let mut parser = JsonLdParser::new();
    if let Some(base) = &options.base {
        parser = parser.with_base_iri(base).expect("an IRI");
    }
    if let Some(context) = &options.expand_context {
        parser = parser.with_expand_context(context.to_string());
    }
    let quads: Result<Vec<_>, _> = parser.for_slice(document).collect();
    quads.map_err(|_| Mistake)
}

/// How many statements both find, `None` if both find a mistake
fn compare(document: &str, options: &Options) -> Result<Option<usize>, String> {
    let found = by_reader(document, options);
    let expected = by_expansion(document, options);
    let shown = |quads: &Result<Vec<Quad>, Mistake>| match quads {
        Ok(quads) => quads.iter().map(|quad| format!("  {quad}\n")).collect(),
        Err(Mistake) => "  a mistake\n".to_owned(),
    };
    let said = format!(
        "{document}\nwith the base {:?} and the context {:?}\nthe reader:\n{}the expansion:\n{}",
        options.base,
        options.expand_context,
        shown(&found),
        shown(&expected)
    );
    match (found, expected) {
        (Err(Mistake), Err(Mistake)) => Ok(None),
        (Ok(found), Ok(expected)) => {
            let count = found.len();
            let is_same = canonical(found) == canonical(expected);
            is_same.then_some(Some(count)).ok_or(said)
        },
        _ => Err(said),
    }
}

fn number(name: &str, other: u64) -> u64 {
    std::env::var(name).map_or(other, |it| it.parse().expect("a number"))
}

/// Chance found them, and W3C's suites have nothing like them.
#[test]
fn documents_that_differed_once() {
    for (document, count) in [
        // Expansion unwraps the root set, then unwraps an isolated graph.
        (r#"{"@set":{"@graph":{"http://v/d":1}}}"#, Some(1)),
        // An array around the same object keeps the named graph.
        (r#"{"@set":[{"@graph":{"http://v/d":1}}]}"#, Some(1)),
        (r#"{"@nest":{"@graph":{"http://v/d":1}}}"#, Some(1)),
        (
            r#"{"@graph":{"http://v/d":1},"@reverse":{"unknown":1}}"#,
            Some(1),
        ),
        (
            r#"{"@graph":{"http://v/d":1},"http://v/p":{"@language":"de"}}"#,
            Some(1),
        ),
        // The context of a type that is `null` ends with the node.
        (
            r#"{"@context":{"a":"http://v/a","T":{"@id":"http://v/T","@context":null}},
                "@type":"T","http://v/b":{"a":1}}"#,
            Some(3),
        ),
        // A text doesn't open protected terms, as a node does.
        (
            r#"{"@context":{"b":{"@id":"http://v/b","@protected":true},
                    "a":{"@id":"http://v/a","@context":{"b":"http://w/b"}}},
                "a":"x"}"#,
            None,
        ),
        // An identifier that means nothing keeps its place.
        (
            r#"{"@context":{"a":{"@id":"http://v/a","@container":"@id"}},
                "a":{"@foo":{"http://v/b":1},"http://e/o":{"http://v/b":2}}}"#,
            Some(2),
        ),
        (
            r#"{"@context":{"a":{"@id":"http://v/a","@type":"@id","@container":"@graph"}},
                "a":"@foo"}"#,
            Some(1),
        ),
        // The context of a property says what an array in its array is.
        (
            r#"{"@context":{"a":{"@id":"http://v/a","@container":"@graph",
                    "@context":{"a":{"@id":"http://v/a","@container":"@list"}}}},
                "a":{"@set":[[{"@id":"http://e/s","http://v/b":1},{}]]}}"#,
            Some(2),
        ),
        // The type makes the property one with JSON, for which `null` is a value.
        (
            r#"{"@context":{"T":{"@id":"http://v/T",
                    "@context":{"a":{"@id":"http://v/a","@type":"@json"}}}},
                "@type":"T","a":null}"#,
            Some(2),
        ),
        // The context of the type takes the meaning of `type`.
        (
            r#"{"@context":{"type":"@type","T":{"@id":"http://v/T","@context":null}},
                "http://v/a":{"@value":"x","type":"T"}}"#,
            Some(1),
        ),
    ] {
        assert_eq!(compare(document, &Options::default()), Ok(count));
    }
}

/// `PROPTEST_CASES` asks for more cases, and `SEED` for other ones.
#[test]
fn the_reader_finds_what_the_expansion_does() {
    let (cases, seed) = (number("PROPTEST_CASES", 400), number("SEED", 1));
    let (mut right, mut wrong, mut statements) = (0, 0, 0);
    for case in 0..cases {
        let mut random = Random(((seed << 32 | case) + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut options = Options::default();
        options.base = [None, Some("http://d/1/x"), Some("http://e/")][random.below(3) as usize]
            .map(Into::into);
        if random.below(8) == 0 {
            let context = random.context(1).text();
            options.expand_context = Some(serde_json::from_str(&context).expect("JSON"));
        }
        let mut document = random.document();
        // Most have several mistakes. With each part that they lose there are fewer.
        loop {
            match compare(&document.text(), &options) {
                Ok(None) => wrong += 1,
                Ok(Some(count)) => {
                    right += 1;
                    statements += count;
                    break;
                },
                Err(said) => {
                    let small = smallest(document, &mut random, &options).unwrap_or(said);
                    panic!("case {case}: {small}");
                },
            }
            if !document.lose_a_part(&mut random) {
                break;
            }
        }
    }
    println!("{right} documents with {statements} statements, {wrong} with a mistake");
    assert!(right > cases / 2 && statements > cases as usize / 2 && wrong > cases);
}

/// What the two say about the least of the document in which they still differ
fn smallest(mut document: Json, random: &mut Random, options: &Options) -> Option<String> {
    let mut said = None;
    for _ in 0..1_000 {
        let mut less = document.clone();
        if less.lose_a_part(random)
            && let Err(other) = compare(&less.text(), options)
        {
            (document, said) = (less, Some(other));
        }
    }
    said
}
