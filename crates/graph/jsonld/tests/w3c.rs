use std::path::PathBuf;
use std::sync::Arc;

use mere_jsonld::{
    ContextError, ContextSource, Document, Error, Framing, Options, ProcessingMode, RdfDirection,
    RemoteDocument, compact, expand, flatten, frame, from_rdf,
};
use oxrdf::{Dataset, Literal, Quad, Term};
use oxrdfcanon::CanonicalizationAlgorithm;
use serde_json::Value;

const BASE: &str = "https://w3c.github.io/json-ld-api/tests/";
const FRAMING_BASE: &str = "https://w3c.github.io/json-ld-framing/tests/";
const LAST_IS_ONLY_IN_1_0: [&str; 1] = ["frame#t0059"];
const RELATIVE_WITHOUT_A_BASE: [&str; 3] = ["expand#t0060", "toRdf#te060", "toRdf#tli14"];
const LOST_BY_THE_REQUIRED_RESULT: [&str; 2] = ["compact#t0080", "compact#t0083"];

struct Suite {
    tests: PathBuf,
    base: &'static str,
}

impl ContextSource for Suite {
    fn context(&self, iri: &str) -> Result<RemoteDocument, ContextError> {
        let path = iri
            .strip_prefix(self.base)
            .ok_or(ContextError::NotSupplied)?;
        let document = self.json(path).map_err(ContextError::Unreadable)?;
        Ok(RemoteDocument {
            url: iri.to_owned(),
            document: Arc::new(document),
        })
    }
}

impl Suite {
    fn bytes(&self, path: &str) -> Result<Vec<u8>, String> {
        std::fs::read(self.tests.join(path)).map_err(|error| format!("{path}: {error}"))
    }

    fn json(&self, path: &str) -> Result<Value, String> {
        serde_json::from_slice(&self.bytes(path)?).map_err(|error| format!("{path}: {error}"))
    }

    fn quads(&self, path: &str) -> Result<Vec<Quad>, String> {
        oxttl::NQuadsParser::new()
            .lenient()
            .for_slice(&self.bytes(path)?)
            .collect::<Result<_, _>>()
            .map_err(|error| format!("{path}: {error}"))
    }

    fn options(&self, test: &Value) -> Result<Options, String> {
        let option = &test["option"];
        let flag = |name: &str, otherwise: bool| option[name].as_bool().unwrap_or(otherwise);
        Ok(Options {
            base: option["base"].as_str().map(str::to_owned),
            compact_arrays: flag("compactArrays", true),
            compact_to_relative: flag("compactToRelative", true),
            expand_context: match option["expandContext"].as_str() {
                Some(path) => Some(self.json(path)?),
                None => None,
            },
            processing_mode: if option["processingMode"] == "json-ld-1.0" {
                ProcessingMode::JsonLd1_0
            } else {
                ProcessingMode::JsonLd1_1
            },
            rdf_direction: match option["rdfDirection"].as_str() {
                Some("i18n-datatype") => Some(RdfDirection::I18nDatatype),
                Some("compound-literal") => Some(RdfDirection::CompoundLiteral),
                _ => None,
            },
            use_native_types: flag("useNativeTypes", false),
            use_rdf_type: flag("useRdfType", false),
            ..Options::default()
        })
    }

    fn run(&self, operation: &str, test: &Value) -> Result<Result<Value, Error>, String> {
        let options = self.options(test)?;
        let input = test["input"].as_str().ok_or("no input")?;
        if operation == "fromRdf" {
            return Ok(from_rdf(&self.quads(input)?, &options));
        }
        let value = self.json(input)?;
        let url = format!("{}{input}", self.base);
        let document = located(&value, &url);
        if let Some(path) = test["frame"].as_str() {
            let pattern = self.json(path)?;
            let url = format!("{}{path}", self.base);
            let framing = Framing {
                omit_graph: test["option"]["omitGraph"].as_bool(),
                ..Framing::default()
            };
            let pattern = located(&pattern, &url);
            return Ok(frame(document, pattern, &framing, &options, self));
        }
        let context = match test["context"].as_str() {
            Some(path) => Some(self.json(path)?),
            None => None,
        };
        Ok(match operation {
            "compact" => compact(
                document,
                context.as_ref().unwrap_or(&Value::Null),
                &options,
                self,
            ),
            "flatten" => flatten(document, context.as_ref(), &options, self),
            _ => expand(document, &options, self),
        })
    }
}

fn suite() -> Suite {
    let tests = mere_test_suites::suite("json-ld-api").join("tests");
    Suite { tests, base: BASE }
}

fn framing_suite() -> Suite {
    Suite {
        tests: mere_test_suites::suite("json-ld-framing").join("tests"),
        base: FRAMING_BASE,
    }
}

fn kinds(test: &Value) -> Vec<&str> {
    test["@type"]
        .as_array()
        .map(|kinds| kinds.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}

fn alike(left: &Value, right: &Value, ordered: bool) -> bool {
    match (left, right) {
        (Value::Array(left), Value::Array(right)) if left.len() != right.len() => false,
        (Value::Array(left), Value::Array(right)) if ordered => left
            .iter()
            .zip(right)
            .all(|(left, right)| alike(left, right, false)),
        (Value::Array(left), Value::Array(right)) => {
            let mut rest: Vec<_> = right.iter().collect();
            left.iter().all(|value| {
                let found = rest.iter().position(|other| alike(value, other, false));
                found.is_some_and(|at| {
                    rest.swap_remove(at);
                    true
                })
            })
        },
        (Value::Object(left), Value::Object(right)) => {
            left.len() == right.len()
                && left.iter().all(|(key, value)| {
                    right.get(key).is_some_and(|other| match (value, other) {
                        (Value::String(left), Value::String(right)) if key == "@language" => {
                            left.eq_ignore_ascii_case(right)
                        },
                        _ => alike(value, other, key == "@list"),
                    })
                })
        },
        _ => left == right,
    }
}

fn undirected(quads: Vec<Quad>) -> Dataset {
    canonical(quads.into_iter().map(|mut quad| {
        if let Term::Literal(literal) = &quad.object
            && let (Some(_), Some(language)) = (literal.direction(), literal.language())
        {
            let text = literal.value().to_owned();
            quad.object = Literal::new_language_tagged_unchecked(text, language.to_owned()).into();
        }
        quad
    }))
}

fn statements(document: &Value) -> Result<Dataset, String> {
    let text = serde_json::to_vec(document).expect("JSON");
    let quads: Result<Vec<Quad>, _> = oxjsonld::JsonLdParser::new().for_slice(&text).collect();
    quads.map(canonical).map_err(|error| error.to_string())
}

fn canonical(quads: impl IntoIterator<Item = Quad>) -> Dataset {
    let mut dataset: Dataset = quads.into_iter().collect();
    dataset = oxrdfcanon::RdfCanonicalizer::new(CanonicalizationAlgorithm::Unstable)
        .canonicalize_dataset(dataset.iter())
        .expect("unstable canonicalization")
        .collect();
    dataset
}

struct Tally {
    passed: usize,
    skipped: usize,
    failed: Vec<String>,
}

fn run(suite: &Suite, operation: &str) -> Tally {
    let manifest = suite
        .json(&format!("{operation}-manifest.jsonld"))
        .expect("the manifest is readable");
    let mut tally = Tally {
        passed: 0,
        skipped: 0,
        failed: Vec::new(),
    };
    for test in manifest["sequence"].as_array().expect("a sequence") {
        let id = format!("{operation}{}", test["@id"].as_str().unwrap_or("?"));
        let of_1_0 = test["option"]["specVersion"] == "json-ld-1.0";
        if of_1_0 || LAST_IS_ONLY_IN_1_0.contains(&&*id) {
            tally.skipped += 1;
            continue;
        }
        let name = format!("{id} {}", test["name"].as_str().unwrap_or("?"));
        match judge(suite, operation, test) {
            Ok(()) => tally.passed += 1,
            Err(reason) => tally.failed.push(format!("{name}\n    {reason}")),
        }
    }
    tally
}

fn judge(suite: &Suite, operation: &str, test: &Value) -> Result<(), String> {
    let result = suite.run(operation, test)?;
    let kinds = kinds(test);
    if kinds.contains(&"jld:NegativeEvaluationTest") {
        let wanted = test["expectErrorCode"].as_str().unwrap_or("?");
        return match result {
            Ok(value) => Err(format!("wanted {wanted}, got {value}")),
            Err(error) if error.code().is_some_and(|code| code.as_str() == wanted) => Ok(()),
            Err(error) => Err(format!("wanted {wanted}, got {error}")),
        };
    }
    let value = result.map_err(|error| error.to_string())?;
    if kinds.contains(&"jld:PositiveSyntaxTest") {
        return Ok(());
    }
    let wanted = suite.json(test["expect"].as_str().ok_or("no expected result")?)?;
    let same = match operation {
        "fromRdf" => alike(&value, &wanted, false),
        "frame" => {
            let options = suite.options(test)?;
            let expanded = |value: &Value| {
                expand(value, &options, suite).map_err(|error| format!("{error} in {value}"))
            };
            alike(&value, &wanted, false) && alike(&expanded(&value)?, &expanded(&wanted)?, false)
        },
        _ => value == wanted,
    };
    if same {
        Ok(())
    } else {
        Err(format!("wanted {wanted}\n    got    {value}"))
    }
}

fn check(operation: &str) {
    let suite = if operation == "frame" {
        framing_suite()
    } else {
        suite()
    };
    let tally = run(&suite, operation);
    println!(
        "{operation}: {} passed, {} failed, {} skipped as JSON-LD 1.0 only",
        tally.passed,
        tally.failed.len(),
        tally.skipped
    );
    for failure in &tally.failed {
        println!("{failure}");
    }
    assert!(tally.passed > 0, "the harness is not reading the suite");
    assert!(tally.failed.is_empty(), "{} failed", tally.failed.len());
}

#[test]
#[ignore = "needs the W3C suites in paredros"]
fn expansion() {
    check("expand");
}

#[test]
#[ignore = "needs the W3C suites in paredros"]
fn compaction() {
    check("compact");
}

#[test]
#[ignore = "needs the W3C suites in paredros"]
fn flattening() {
    check("flatten");
}

#[test]
#[ignore = "needs W3C's json-ld-framing"]
fn framing() {
    check("frame");
}

#[test]
#[ignore = "needs the W3C suites in paredros"]
fn serialization_from_rdf() {
    check("fromRdf");
}

#[test]
#[ignore = "needs the W3C suites in paredros"]
fn expansion_keeps_the_statements() {
    let suite = suite();
    let manifest = suite.json("toRdf-manifest.jsonld").expect("a manifest");
    let mut compared = 0;
    let mut null_reference = false;
    let mut failed = Vec::new();
    for test in manifest["sequence"].as_array().expect("a sequence") {
        let evaluated = kinds(test).contains(&"jld:PositiveEvaluationTest");
        let direction = test["option"].get("rdfDirection").is_some();
        if !evaluated || direction || test["option"]["specVersion"] == "json-ld-1.0" {
            continue;
        }
        let name = test["@id"].as_str().unwrap_or("?");
        let outcome = suite
            .run("expand", test)
            .and_then(|result| result.map_err(|error| error.to_string()));
        let wanted = test["expect"].as_str().map(|path| suite.quads(path));
        let (Ok(value), Some(Ok(wanted))) = (&outcome, wanted) else {
            if let Err(error) = outcome {
                failed.push(format!("{name}: {error}"));
            }
            continue;
        };
        let input = test["input"].as_str().unwrap();
        let source = suite.json(input).unwrap();
        let url = format!("{BASE}{input}");
        let rows = mere_jsonld::generalized_rdf(
            located(&source, &url),
            &suite.options(test).unwrap(),
            &suite,
        );
        match rows {
            Ok(rows) => {
                let ordinary = rows
                    .into_iter()
                    .filter_map(|row| {
                        Some(Quad::new(
                            row.subject,
                            match row.predicate {
                                oxrdf::NamedOrBlankNode::NamedNode(p) => p,
                                _ => return None,
                            },
                            row.object,
                            row.graph_name,
                        ))
                    })
                    .collect();
                if undirected(ordinary) != canonical(wanted.clone()) {
                    failed.push(format!("{name}: generalized projection differs"));
                }
            },
            Err(e) => failed.push(format!("{name}: generalized {e}")),
        }
        let mut expanded = value.clone();
        mere_jsonld::omit_null_references(&mut expanded);
        let expanded = serde_json::to_vec(&expanded).expect("JSON");
        let quads: Result<Vec<Quad>, _> =
            oxjsonld::JsonLdParser::new().for_slice(&expanded).collect();
        compared += 1;
        null_reference |= name == "#te122";
        match quads {
            Ok(quads) if undirected(quads.clone()) == canonical(wanted) => {},
            Ok(_) => failed.push(format!("{name}: other statements from {value}")),
            Err(error) => failed.push(format!("{name}: {error}")),
        }
    }
    println!(
        "toRdf over our expansion: {compared} compared, {} failed",
        failed.len()
    );
    for failure in &failed {
        println!("{failure}");
    }
    assert_eq!(compared, 335);
    assert!(null_reference);
    assert!(failed.is_empty(), "{} failed", failed.len());
}

fn located<'d>(value: &'d Value, url: &'d str) -> Document<'d> {
    Document {
        value,
        url: Some(url),
        context_url: None,
    }
}

struct Trip {
    compared: usize,
    failed: Vec<String>,
}

impl Trip {
    fn new() -> Self {
        Self {
            compared: 0,
            failed: Vec::new(),
        }
    }

    fn record(&mut self, name: &str, before: &Value, after: Result<Value, String>) {
        let Ok(wanted) = statements(before) else {
            return;
        };
        self.compared += 1;
        let outcome = after.and_then(|after| {
            let kept = statements(&after)? == wanted;
            kept.then_some(())
                .ok_or_else(|| format!("{before}\n    became {after}"))
        });
        if let Err(error) = outcome {
            self.failed.push(format!("{name}: {error}"));
        }
    }

    fn finish(self, title: &str) {
        println!(
            "{title}: {} compared, {} failed",
            self.compared,
            self.failed.len()
        );
        for failure in &self.failed {
            println!("{failure}");
        }
        assert!(self.compared > 0, "the harness is not reading the suite");
        assert!(self.failed.is_empty(), "{} failed", self.failed.len());
    }
}

#[test]
#[ignore = "needs the W3C suites in paredros"]
fn compaction_keeps_the_statements() {
    let suite = suite();
    let mut trip = Trip::new();
    for operation in ["expand", "compact", "toRdf"] {
        let manifest = suite
            .json(&format!("{operation}-manifest.jsonld"))
            .expect("a manifest");
        for test in manifest["sequence"].as_array().expect("a sequence") {
            let evaluated = kinds(test).contains(&"jld:PositiveEvaluationTest");
            if !evaluated || test["option"]["specVersion"] == "json-ld-1.0" {
                continue;
            }
            let name = format!("{operation}{}", test["@id"].as_str().unwrap_or("?"));
            if RELATIVE_WITHOUT_A_BASE.contains(&name.as_str()) {
                continue;
            }
            let input = suite.json(test["input"].as_str().expect("an input"));
            let context = match test["context"].as_str() {
                Some(path) => suite.json(path),
                None => input.clone(),
            };
            let (Ok(input), Ok(context)) = (input, context) else {
                continue;
            };
            let options = suite.options(test).expect("options");
            let url = format!("{BASE}{}", test["input"].as_str().unwrap_or(""));
            let Ok(before) = expand(located(&input, &url), &options, &suite) else {
                continue;
            };
            let context = context.get("@context").cloned().unwrap_or(Value::Null);
            let after = compact(located(&before, &url), &context, &options, &suite)
                .and_then(|compacted| expand(located(&compacted, &url), &options, &suite))
                .map_err(|error| error.to_string());
            trip.record(&name, &before, after);
        }
    }
    let required = |failure: &str| {
        LOST_BY_THE_REQUIRED_RESULT
            .iter()
            .any(|name| failure.starts_with(&format!("{name}:")))
    };
    let failed = trip.failed.len();
    trip.failed.retain(|failure| !required(failure));
    assert_eq!(
        failed - trip.failed.len(),
        LOST_BY_THE_REQUIRED_RESULT.len(),
        "an exception no longer holds"
    );
    trip.finish("expansion after compaction");
}

#[test]
#[ignore = "needs the W3C suites in paredros"]
fn serialization_keeps_the_statements() {
    let suite = suite();
    let mut trip = Trip::new();
    let manifest = suite.json("toRdf-manifest.jsonld").expect("a manifest");
    for test in manifest["sequence"].as_array().expect("a sequence") {
        let Some(Ok(quads)) = test["expect"].as_str().map(|path| suite.quads(path)) else {
            continue;
        };
        let name = test["@id"].as_str().unwrap_or("?");
        let options = Options::default();
        let wanted = canonical(quads.clone());
        trip.compared += 1;
        match from_rdf(&quads, &options).map_err(|error| error.to_string()) {
            Ok(document) => match statements(&document) {
                Ok(kept) if kept == wanted => {},
                Ok(_) => trip.failed.push(format!("{name}: became {document}")),
                Err(error) => trip.failed.push(format!("{name}: {error}")),
            },
            Err(error) => trip.failed.push(format!("{name}: {error}")),
        }
    }
    trip.finish("statements after serialization");
}
