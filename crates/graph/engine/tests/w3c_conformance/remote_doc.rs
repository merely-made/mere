//! JSON-LD's tests for documents that a server gives. The files of the suite stand in for the server.

use std::path::Path;

use mere::acquire::markup::{EmbeddedJsonLd, Scripts, json_ld_document};
use mere::acquire::negotiate::json_ld::{JsonLdSource, Retrieved, json_ld_source};
use mere::acquire::negotiate::link::JSON_LD_CONTEXT_REL;
use mere::formats::jsonld::{
    ContextError, Document, Error, ErrorCode, Options, RemoteDocument, expand,
};
use serde_json::Value;

use crate::jsonld::JLD_BASE;
use crate::jsonld_api::{has_type, refused};
use crate::report::{Outcome, Report};
use crate::tree::Tree;

/// A document with its address, and the address of the context that its server names.
struct Loaded {
    value: Value,
    url: String,
    context: Option<String>,
}

/// The server, which treats one of its files as a test asks.
struct Server<'t> {
    tests: &'t Path,
    file: &'t str,
    option: &'t Value,
}

impl Server<'_> {
    /// Follows what the engine says as a host would.
    fn load(&self, address: &str, scripts: Scripts<'_>) -> Result<Loaded, Error> {
        let mut address = address.to_owned();
        for _ in 0..5 {
            let mut path = address.strip_prefix(JLD_BASE).unwrap_or_default();
            path = path.strip_prefix("tests/").unwrap_or_default();
            let option = if path == self.file {
                self.option
            } else {
                &Value::Null
            };
            let path = option["redirectTo"].as_str().unwrap_or(path);
            let url = format!("{JLD_BASE}tests/{path}");
            let body = std::fs::read(self.tests.join(path));
            let by_name = match path.rsplit_once('.') {
                Some((_, "jsonld")) => "application/ld+json",
                Some((_, "json")) => "application/json",
                Some((_, "html")) => "text/html",
                _ => "application/octet-stream",
            };
            let links = match &option["httpLink"] {
                Value::String(link) => vec![link.as_str()],
                Value::Array(links) => links.iter().filter_map(Value::as_str).collect(),
                _ => Vec::new(),
            };
            let answer = Retrieved {
                status: if body.is_ok() { 200 } else { 404 },
                url: &url,
                content_type: option["contentType"].as_str().unwrap_or(by_name),
                links: &links,
            };
            let (value, url, context) = match json_ld_source(&answer)? {
                JsonLdSource::At(next) => {
                    address = next;
                    continue;
                },
                JsonLdSource::Body { context } => {
                    let value = serde_json::from_slice(&body.unwrap());
                    (
                        value.map_err(|error| failed(error.to_string()))?,
                        url,
                        context,
                    )
                },
                JsonLdSource::Page => {
                    let page = Tree::html(&String::from_utf8(body.unwrap()).unwrap());
                    let EmbeddedJsonLd { document, base } = json_ld_document(&page, &url, scripts)?;
                    (document, base, None)
                },
            };
            return Ok(Loaded {
                value,
                url,
                context,
            });
        }
        Err(failed("one address leads to the next".to_owned()))
    }

    fn expanded(&self, address: &str) -> Result<Value, Error> {
        let Loaded {
            value,
            url,
            context,
        } = self.load(address, Scripts::First)?;
        let document = Document {
            value: &value,
            url: Some(&url),
            context_url: context.as_deref(),
        };
        let contexts = |address: &str| {
            let loaded = self.load(address, Scripts::Profile(JSON_LD_CONTEXT_REL));
            let loaded = loaded.map_err(|error| ContextError::Unreadable(error.to_string()))?;
            Ok(RemoteDocument {
                url: loaded.url,
                document: loaded.value.into(),
            })
        };
        expand(document, &Options::default(), &contexts)
    }
}

fn failed(detail: String) -> Error {
    Error::Invalid {
        code: ErrorCode::LoadingDocumentFailed,
        detail,
    }
}

pub(crate) fn run(tests: &Path, manifest: &Value, report: &mut Report) -> Result<(), String> {
    for test in manifest["sequence"].as_array().ok_or("no sequence")? {
        let id = test["@id"].as_str().unwrap_or("?");
        let file = test["input"].as_str().ok_or("no input")?;
        let server = Server {
            tests,
            file,
            option: &test["option"],
        };
        let got = server.expanded(&format!("{JLD_BASE}tests/{file}"));
        let judge = || {
            if has_type(test, "jld:NegativeEvaluationTest") {
                return refused(got.map(|_| ()), test);
            }
            let got = got.map_err(|error| error.to_string())?;
            let wanted = test["expect"].as_str().ok_or("no expected result")?;
            let wanted = std::fs::read(tests.join(wanted)).map_err(|error| error.to_string())?;
            let wanted: Value =
                serde_json::from_slice(&wanted).map_err(|error| error.to_string())?;
            if got == wanted {
                Ok(())
            } else {
                Err(format!("wanted {wanted}, got {got}"))
            }
        };
        let row = "tests/remote-doc-manifest.jsonld";
        let outcome = judge().map_or_else(Outcome::Fail, |()| Outcome::Pass);
        report.record("engine", row, "remote-doc", id, outcome);
        for layer in ["parser", "adapter"] {
            let reason = Outcome::Skip("only the engine reads a server's answer");
            report.record(layer, row, "remote-doc", id, reason);
        }
    }
    Ok(())
}
