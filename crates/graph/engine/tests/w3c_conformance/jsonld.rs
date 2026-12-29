use std::path::{Path, PathBuf};

use oxrdf::{Dataset, Quad};

use crate::manifest::rel;
use crate::rdf::{Fmt, isomorphic, layers, parse_rdf};
use crate::report::{Outcome, Report};

pub(crate) const JLD_BASE: &str = "https://w3c.github.io/json-ld-api/";

pub(crate) fn jsonld_loader(
    tests_dir: PathBuf,
) -> impl Fn(
    &str,
    &oxjsonld::JsonLdLoadDocumentOptions,
) -> Result<oxjsonld::JsonLdRemoteDocument, Box<dyn std::error::Error + Send + Sync>>
+ Send
+ Sync
+ std::panic::UnwindSafe
+ std::panic::RefUnwindSafe
+ 'static {
    move |url, _opts| {
        let rest = url
            .strip_prefix(&format!("{JLD_BASE}tests/"))
            .ok_or_else(|| format!("remote context outside the suite: {url}"))?;
        let document = std::fs::read(tests_dir.join(rest)).map_err(|e| format!("{url}: {e}"))?;
        Ok(oxjsonld::JsonLdRemoteDocument {
            document,
            document_url: url.to_string(),
        })
    }
}

pub(crate) fn run_jsonld(suite: &Path, report: &mut Report) -> Result<(), String> {
    let tests = suite.join("tests");
    let manifest_json = |name: &str| -> Result<serde_json::Value, String> {
        let bytes = std::fs::read(tests.join(name)).map_err(|e| e.to_string())?;
        serde_json::from_slice(&bytes).map_err(|e| e.to_string())
    };

    let mut cache = mere::ContextCache::new();
    let mut stack = vec![tests.clone()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for f in rd.flatten() {
            let p = f.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "jsonld")
                && let Ok(b) = std::fs::read(&p)
            {
                let rel_path = rel(&tests, &p);
                cache = cache.with(format!("{JLD_BASE}tests/{rel_path}"), b);
            }
        }
    }

    let doc = manifest_json("toRdf-manifest.jsonld")?;
    for t in doc["sequence"].as_array().ok_or("no sequence")? {
        let id = t["@id"].as_str().unwrap_or("?").to_string();
        let kinds: Vec<&str> = t["@type"]
            .as_array()
            .map(|a| a.iter().filter_map(|k| k.as_str()).collect())
            .unwrap_or_default();
        let negative = kinds.contains(&"jld:NegativeEvaluationTest");
        let syntax_only = kinds.contains(&"jld:PositiveSyntaxTest");
        let opt = &t["option"];
        let skip = if opt["specVersion"] == "json-ld-1.0" {
            Some("json-ld-1.0 only: outside the 1.1 profile")
        } else {
            None
        };
        let manifest = "tests/toRdf-manifest.jsonld";
        if let Some(reason) = skip {
            for layer in layers() {
                report.record(layer, manifest, "toRdf", &id, Outcome::Skip(reason));
            }
            continue;
        }
        let input = tests.join(t["input"].as_str().unwrap_or(""));
        let bytes = std::fs::read(&input).map_err(|e| format!("{}: {e}", input.display()))?;
        let rel_in = t["input"].as_str().unwrap_or("");
        let base = opt["base"]
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| format!("{JLD_BASE}tests/{rel_in}"));
        let rdf_direction = opt["rdfDirection"].as_str();
        let expand_context = opt["expandContext"]
            .as_str()
            .map(|path| std::fs::read(tests.join(path)).map_err(|e| format!("{path}: {e}")))
            .transpose()?;
        let mut parser = oxjsonld::JsonLdParser::new().with_rdf_direction(match rdf_direction {
            None => oxjsonld::JsonLdRdfDirection::Drop,
            Some(id) => oxjsonld::JsonLdRdfDirection::from_id(id)
                .ok_or_else(|| format!("unknown rdfDirection {id}"))?,
        });
        if let Some(context) = &expand_context {
            parser = parser.with_expand_context(context.clone());
        }
        if opt["processingMode"] == "json-ld-1.0" {
            parser = parser.with_processing_mode(oxjsonld::JsonLdProcessingMode::JsonLd1_0);
        }
        let parser = match parser.with_base_iri(base.clone()) {
            Ok(p) => p,
            Err(e) => {
                report.record(
                    "parser",
                    manifest,
                    "toRdf",
                    &id,
                    Outcome::Fail(e.to_string()),
                );
                continue;
            },
        };
        let parsed: Result<Dataset, String> = parser
            .for_slice(&bytes)
            .with_load_document_callback(jsonld_loader(tests.clone()))
            .map(|q| q.map_err(|e| e.to_string()))
            .collect::<Result<Vec<Quad>, String>>()
            .map(|qs| qs.into_iter().collect());

        let out = if negative {
            match &parsed {
                Err(err) if err.contains("outside the suite") => {
                    Outcome::Skip("rejected only because a context lives outside the suite")
                },
                Err(_) => Outcome::Pass,
                Ok(_) => Outcome::Fail("accepted".into()),
            }
        } else {
            match (&parsed, syntax_only) {
                (Err(err), _) => Outcome::Fail(format!("rejected: {err}")),
                (Ok(_), true) => Outcome::Pass,
                (Ok(got), false) => {
                    let want = t["expect"].as_str().and_then(|p| {
                        let b = std::fs::read(tests.join(p)).ok()?;
                        parse_rdf(Fmt::NQuads, &b, "").ok()
                    });
                    match want {
                        Some(want) if isomorphic(got.clone(), want.clone()) => Outcome::Pass,
                        Some(_) => Outcome::Fail("not isomorphic to the expected dataset".into()),
                        None => Outcome::Skip("expected N-Quads unreadable"),
                    }
                },
            }
        };
        report.record("parser", manifest, "toRdf", &id, out);

        let adapter_out = if opt["processingMode"] == "json-ld-1.0" {
            Outcome::Skip("processingMode json-ld-1.0: the adapter always runs 1.1")
        } else if expand_context.is_some() {
            Outcome::Skip("expandContext: the adapter has no option for it")
        } else if rdf_direction.is_some() {
            Outcome::Skip("rdfDirection: the adapter always keeps RDF 1.2 directions")
        } else {
            let adapted =
                mere::from_jsonld_with_contexts_and_base_iri(&bytes, cache.clone(), Some(&base));
            match (adapted, negative) {
                (Err(err), true) if err.to_string().contains("refused remote @context") => {
                    Outcome::Skip("rejected only because a context lives outside the suite")
                },
                (Err(_), true) => Outcome::Pass,
                (Ok(_), true) => Outcome::Fail("accepted".into()),
                (Ok(_), false) => Outcome::Pass,
                (Err(err), false) => Outcome::Fail(format!("rejected: {err}")),
            }
        };
        report.record("adapter", manifest, "toRdf", &id, adapter_out);

        {
            let options = mere::JsonLdOptions {
                processing_mode: if opt["processingMode"] == "json-ld-1.0" {
                    mere::ProcessingMode::JsonLd1_0
                } else {
                    mere::ProcessingMode::JsonLd1_1
                },
                text_direction: match rdf_direction {
                    None => mere::TextDirection::Dropped,
                    Some("i18n-datatype") => mere::TextDirection::I18nDatatype,
                    Some("compound-literal") => mere::TextDirection::CompoundLiteral,
                    Some(other) => return Err(format!("unknown rdfDirection {other}")),
                },
                expand_context: expand_context
                    .as_deref()
                    .map(serde_json::from_slice)
                    .transpose()
                    .map_err(|e| e.to_string())?,
            };
            if opt["produceGeneralizedRdf"] == true
                || t["expectErrorCode"] == "loading remote context failed" && negative
            {
                let outcome = document_case(t, &bytes, &base, &cache, &tests, options)?;
                report.record("engine", manifest, "toRdf", &id, outcome);
                continue;
            }
            let got = mere::parse_jsonld(&bytes, cache.clone(), Some(&base), options)
                .map(|d| crate::rdf::dataset_of(&d));
            let out = if negative {
                match &got {
                    Err(err) if err.to_string().contains("refused remote @context") => {
                        Outcome::Skip("rejected only because a context lives outside the suite")
                    },
                    Err(_) => Outcome::Pass,
                    Ok(_) => Outcome::Fail("accepted".into()),
                }
            } else {
                match (&got, syntax_only) {
                    (Err(err), _) => Outcome::Fail(format!("rejected: {err}")),
                    (Ok(_), true) => Outcome::Pass,
                    (Ok(got), false) => {
                        let want = t["expect"].as_str().and_then(|p| {
                            let b = std::fs::read(tests.join(p)).ok()?;
                            parse_rdf(Fmt::NQuads, &b, "").ok()
                        });
                        match want {
                            Some(want) if isomorphic(got.clone(), want.clone()) => Outcome::Pass,
                            Some(_) => {
                                Outcome::Fail("not isomorphic to the expected dataset".into())
                            },
                            None => Outcome::Skip("expected N-Quads unreadable"),
                        }
                    },
                }
            };
            report.record("engine", manifest, "toRdf", &id, out);
        }
    }

    crate::jsonld_api::run(&tests, &cache, report)?;
    crate::jsonld_api::run_html(&tests, &cache, report)?;
    let manifest = manifest_json("remote-doc-manifest.jsonld")?;
    crate::remote_doc::run(&tests, &manifest, report)
}

fn document_case(
    t: &serde_json::Value,
    bytes: &[u8],
    base: &str,
    cache: &mere::ContextCache,
    tests: &Path,
    options: mere::JsonLdOptions,
) -> Result<Outcome, String> {
    use mere::formats::jsonld::{
        ContextError, ContextSource, Document, Error, ErrorCode, Options, generalized_rdf,
    };
    let value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let document = Document {
        value: &value,
        url: Some(base),
        context_url: None,
    };
    if t["option"]["produceGeneralizedRdf"] == true {
        let ordinary = mere::parse_jsonld(bytes, cache.clone(), Some(base), options.clone())
            .map_err(|e| e.to_string())?;
        if ordinary.quads(mere::dataset::View::Live).next().is_some() {
            return Ok(Outcome::Fail(
                "ordinary RDF retained a blank-only predicate".into(),
            ));
        }
    }
    let options = Options {
        processing_mode: match options.processing_mode {
            mere::ProcessingMode::JsonLd1_0 => mere::formats::jsonld::ProcessingMode::JsonLd1_0,
            _ => mere::formats::jsonld::ProcessingMode::JsonLd1_1,
        },
        expand_context: options.expand_context,
        ..Options::default()
    };
    if t["expectErrorCode"] == "loading remote context failed"
        && !matches!(
            generalized_rdf(
                Document {
                    value: &value,
                    url: Some(base),
                    context_url: None
                },
                &options,
                cache
            ),
            Err(Error::ContextNeeded(_))
        )
    {
        return Ok(Outcome::Fail(
            "a missing context must still request a grant".into(),
        ));
    }
    let requested = std::cell::RefCell::new(Vec::new());
    let offline = |url: &str| match cache.context(url) {
        Err(ContextError::NotSupplied) if url.starts_with("tag:") => {
            requested.borrow_mut().push(url.to_owned());
            Err(ContextError::Unreadable(
                "offline dereference failed".into(),
            ))
        },
        result => result,
    };
    let got = generalized_rdf(document, &options, &offline);
    if t["expectErrorCode"] == "loading remote context failed" {
        return Ok(match got {
            Err(Error::Invalid {
                code: ErrorCode::LoadingRemoteContextFailed,
                detail,
            }) if requested.borrow().iter().any(|url| detail.starts_with(url)) => Outcome::Pass,
            other => Outcome::Fail(format!("expected a failed context load, got {other:?}")),
        });
    }
    let got = got.map_err(|e| e.to_string())?;
    let expected = std::fs::read_to_string(tests.join(t["expect"].as_str().ok_or("no output")?))
        .map_err(|e| e.to_string())?;
    // Generalized N-Triples fixtures use one space between terms. Compare the incidence
    // graphs, so a shared blank in any position must have one consistent correspondence.
    let mut wanted = Vec::new();
    for line in expected.lines().filter(|line| !line.trim().is_empty()) {
        let mut fields = line
            .trim()
            .strip_suffix(" .")
            .ok_or("not a triple")?
            .splitn(3, ' ');
        wanted.push(mere::formats::jsonld::GeneralizedQuad {
            subject: fields
                .next()
                .ok_or("subject")?
                .parse::<oxrdf::Term>()
                .map_err(|_| "bad term")?
                .try_into()
                .map_err(|_| "bad subject")?,
            predicate: fields
                .next()
                .ok_or("predicate")?
                .parse::<oxrdf::Term>()
                .map_err(|_| "bad term")?
                .try_into()
                .map_err(|_| "bad predicate")?,
            object: fields
                .next()
                .ok_or("object")?
                .parse()
                .map_err(|_| "bad object")?,
            graph_name: oxrdf::GraphName::DefaultGraph,
        });
    }
    Ok(
        if got.len() == wanted.len() && isomorphic(incidence(got), incidence(wanted)) {
            Outcome::Pass
        } else {
            Outcome::Fail("generalized graph differs".into())
        },
    )
}

fn incidence(rows: Vec<mere::formats::jsonld::GeneralizedQuad>) -> Dataset {
    use oxrdf::{BlankNode, Term, vocab::rdf};
    rows.into_iter()
        .flat_map(|q| {
            let id = BlankNode::default();
            [
                (rdf::SUBJECT, Term::from(q.subject)),
                (rdf::PREDICATE, q.predicate.into()),
                (rdf::OBJECT, q.object),
            ]
            .map(|(p, v)| Quad::new(id.clone(), p, v, q.graph_name.clone()))
        })
        .collect()
}

#[test]
#[ignore = "needs the JSON-LD API suite"]
fn document_engine_score() {
    let mut report = Report::default();
    run_jsonld(&mere_test_suites::suite("json-ld-api"), &mut report).unwrap();
    let row = &report.leaf[&(
        "engine".into(),
        "tests/toRdf-manifest.jsonld".into(),
        "toRdf".into(),
    )];
    assert_eq!(
        (row.pass, row.fail, row.skip),
        (457, 0, 11),
        "{:?}",
        row.fails
    );
}
