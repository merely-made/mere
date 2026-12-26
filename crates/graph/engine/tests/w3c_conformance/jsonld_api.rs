use std::path::Path;

use mere::acquire::markup::{EmbeddedJsonLd, Scripts, json_ld_document};
use mere::formats::jsonld::{
    Document, Error, Options, RdfDirection, compact, expand, flatten, from_rdf,
};
use mere::{ContextCache, JsonLdOptions, ProcessingMode, parse_jsonld};
use oxrdf::Quad;
use serde_json::Value;

use crate::jsonld::JLD_BASE;
use crate::rdf::{dataset_of, isomorphic};
use crate::report::{Outcome, Report};
use crate::tree::Tree;

struct Suite<'s> {
    tests: &'s Path,
    contexts: &'s ContextCache,
}

pub(crate) fn run(
    tests: &Path,
    contexts: &ContextCache,
    report: &mut Report,
) -> Result<(), String> {
    let suite = Suite { tests, contexts };
    for operation in ["expand", "compact", "flatten", "fromRdf"] {
        let row = format!("tests/{operation}-manifest.jsonld");
        let manifest = suite.json(&format!("{operation}-manifest.jsonld"))?;
        for test in manifest["sequence"].as_array().ok_or("no sequence")? {
            let id = test["@id"].as_str().unwrap_or("?");
            let outcome = if test["option"]["specVersion"] == "json-ld-1.0" {
                Outcome::Skip("json-ld-1.0 only: outside the 1.1 profile")
            } else {
                suite
                    .judge(operation, test)
                    .map_or_else(Outcome::Fail, |()| Outcome::Pass)
            };
            report.record("engine", &row, operation, id, outcome);
            for layer in ["parser", "adapter"] {
                let reason = Outcome::Skip("only the engine has this operation");
                report.record(layer, &row, operation, id, reason);
            }
        }
    }
    Ok(())
}

/// JSON-LD in the scripts of pages.
pub(crate) fn run_html(
    tests: &Path,
    contexts: &ContextCache,
    report: &mut Report,
) -> Result<(), String> {
    let suite = Suite { tests, contexts };
    let row = "tests/html-manifest.jsonld";
    let manifest = suite.json("html-manifest.jsonld")?;
    for test in manifest["sequence"].as_array().ok_or("no sequence")? {
        let id = test["@id"].as_str().unwrap_or("?");
        let outcome = suite
            .judge_page(test)
            .map_or_else(Outcome::Fail, |()| Outcome::Pass);
        report.record("engine", row, "html", id, outcome);
        for layer in ["parser", "adapter"] {
            let reason = Outcome::Skip("only the engine reads pages");
            report.record(layer, row, "html", id, reason);
        }
    }
    Ok(())
}

pub(crate) fn has_type(test: &Value, name: &str) -> bool {
    let kinds = test["@type"].as_array();
    kinds.is_some_and(|kinds| kinds.iter().any(|kind| kind == name))
}

/// Whether a negative test failed the way it should.
pub(crate) fn refused(result: Result<(), Error>, test: &Value) -> Result<(), String> {
    let wanted = test["expectErrorCode"].as_str().unwrap_or("?");
    match result {
        Err(error) if error.code().is_some_and(|code| code.as_str() == wanted) => Ok(()),
        Err(error) => Err(format!("wanted {wanted}, got {error}")),
        Ok(()) => Err(format!("wanted {wanted}, got a result")),
    }
}

impl Suite<'_> {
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

    fn optional(&self, path: &Value) -> Result<Option<Value>, String> {
        path.as_str().map(|path| self.json(path)).transpose()
    }

    fn options(&self, option: &Value) -> Result<Options, String> {
        let flag = |name: &str, otherwise: bool| option[name].as_bool().unwrap_or(otherwise);
        Ok(Options {
            base: option["base"].as_str().map(str::to_owned),
            compact_arrays: flag("compactArrays", true),
            compact_to_relative: flag("compactToRelative", true),
            expand_context: self.optional(&option["expandContext"])?,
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

    fn result(&self, operation: &str, test: &Value) -> Result<Result<Value, Error>, String> {
        let options = self.options(&test["option"])?;
        let input = test["input"].as_str().ok_or("no input")?;
        if operation == "fromRdf" {
            return Ok(from_rdf(&self.quads(input)?, &options));
        }
        let value = self.json(input)?;
        let url = format!("{JLD_BASE}tests/{input}");
        self.operate(operation, test, &value, &url, &options)
    }

    fn operate(
        &self,
        operation: &str,
        test: &Value,
        value: &Value,
        url: &str,
        options: &Options,
    ) -> Result<Result<Value, Error>, String> {
        let document = Document {
            url: Some(url),
            ..Document::from(value)
        };
        let context = self.optional(&test["context"])?;
        Ok(match operation {
            "expand" => expand(document, options, self.contexts),
            "flatten" => flatten(document, context.as_ref(), options, self.contexts),
            _ => {
                let context = context.unwrap_or_default();
                compact(document, &context, options, self.contexts)
            },
        })
    }

    fn judge_page(&self, test: &Value) -> Result<(), String> {
        let option = &test["option"];
        let input = test["input"].as_str().ok_or("no input")?;
        let (path, fragment) = match input.split_once('#') {
            Some((path, fragment)) => (path, Some(fragment)),
            None => (input, None),
        };
        let source = String::from_utf8(self.bytes(path)?).map_err(|error| error.to_string())?;
        let page = match option["contentType"].as_str() {
            Some("application/xhtml+xml") => Tree::xml(&source)?,
            _ => Tree::html(&source),
        };
        let (operation, _) = [
            ("expand", "jld:ExpandTest"),
            ("compact", "jld:CompactTest"),
            ("flatten", "jld:FlattenTest"),
            ("toRdf", "jld:ToRDFTest"),
        ]
        .into_iter()
        .find(|(_, kind)| has_type(test, kind))
        .ok_or("no operation")?;
        let all = option["extractAllScripts"].as_bool();
        let scripts = match fragment {
            Some(fragment) => Scripts::Fragment(fragment),
            None if all.unwrap_or(operation == "toRdf") => Scripts::All,
            None => Scripts::First,
        };
        let file = format!("{JLD_BASE}tests/{path}");
        let address = option["base"].as_str().unwrap_or(&file);
        let read = json_ld_document(&page, address, scripts);
        if has_type(test, "jld:NegativeEvaluationTest") {
            return refused(read.map(|_| ()), test);
        }
        let EmbeddedJsonLd { document, base } = read.map_err(|error| error.to_string())?;
        let expected = test["expect"].as_str().ok_or("no expected result")?;
        if operation == "toRdf" {
            let bytes = document.to_string();
            let options = JsonLdOptions::default();
            let got = parse_jsonld(
                bytes.as_bytes(),
                self.contexts.clone(),
                Some(&base),
                options,
            )
            .map_err(|error| error.to_string())?;
            let wanted = self.quads(expected)?.into_iter().collect();
            return isomorphic(dataset_of(&got), wanted)
                .then_some(())
                .ok_or_else(|| "not isomorphic to the expected dataset".to_owned());
        }
        let options = Options {
            base: None,
            ..self.options(option)?
        };
        let got = self
            .operate(operation, test, &document, &base, &options)?
            .map_err(|error| error.to_string())?;
        let wanted = self.json(expected)?;
        if got == wanted {
            Ok(())
        } else {
            Err(format!("wanted {wanted}, got {got}"))
        }
    }

    fn judge(&self, operation: &str, test: &Value) -> Result<(), String> {
        let result = self.result(operation, test)?;
        if has_type(test, "jld:NegativeEvaluationTest") {
            return refused(result.map(|_| ()), test);
        }
        let got = result.map_err(|error| error.to_string())?;
        if has_type(test, "jld:PositiveSyntaxTest") {
            return Ok(());
        }
        let wanted = self.json(test["expect"].as_str().ok_or("no expected result")?)?;
        if alike(&got, &wanted, operation != "fromRdf") {
            Ok(())
        } else {
            Err(format!("wanted {wanted}, got {got}"))
        }
    }
}

fn alike(got: &Value, wanted: &Value, ordered: bool) -> bool {
    match (got, wanted) {
        _ if ordered => got == wanted,
        (Value::Array(got), Value::Array(wanted)) => {
            let mut rest: Vec<_> = wanted.iter().collect();
            got.len() == wanted.len()
                && got.iter().all(|value| {
                    let found = rest.iter().position(|other| alike(value, other, false));
                    found.map(|at| rest.swap_remove(at)).is_some()
                })
        },
        (Value::Object(got), Value::Object(wanted)) => {
            got.len() == wanted.len()
                && got.iter().all(|(key, value)| {
                    let other = wanted.get(key);
                    other.is_some_and(|other| match (key.as_str(), value, other) {
                        ("@list", Value::Array(value), Value::Array(other)) => {
                            value.len() == other.len()
                                && value
                                    .iter()
                                    .zip(other)
                                    .all(|(value, other)| alike(value, other, false))
                        },
                        _ => alike(value, other, false),
                    })
                })
        },
        _ => got == wanted,
    }
}
