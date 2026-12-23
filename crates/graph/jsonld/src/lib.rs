mod compact;
mod context;
mod error;
mod expand;
mod flatten;
mod from_rdf;
mod iri;
mod keyword;
mod nodes;
mod processor;
mod value;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use serde_json::Value;

pub use error::{Error, ErrorCode};
pub use from_rdf::from_rdf;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ProcessingMode {
    JsonLd1_0,
    #[default]
    JsonLd1_1,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RdfDirection {
    I18nDatatype,
    CompoundLiteral,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub remote_contexts: usize,
    pub depth: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            remote_contexts: 32,
            depth: 128,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Options {
    pub base: Option<String>,
    pub compact_arrays: bool,
    pub compact_to_relative: bool,
    pub expand_context: Option<Value>,
    pub processing_mode: ProcessingMode,
    pub rdf_direction: Option<RdfDirection>,
    pub use_native_types: bool,
    pub use_rdf_type: bool,
    pub limits: Limits,
    pub interrupt: Option<Arc<AtomicBool>>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            base: None,
            compact_arrays: true,
            compact_to_relative: true,
            expand_context: None,
            processing_mode: ProcessingMode::default(),
            rdf_direction: None,
            use_native_types: false,
            use_rdf_type: false,
            limits: Limits::default(),
            interrupt: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RemoteDocument {
    pub url: String,
    pub document: Arc<Value>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContextError {
    NotSupplied,
    Unreadable(String),
}

pub trait ContextSource {
    fn context(&self, iri: &str) -> Result<RemoteDocument, ContextError>;
}

impl<F> ContextSource for F
where
    F: Fn(&str) -> Result<RemoteDocument, ContextError>,
{
    fn context(&self, iri: &str) -> Result<RemoteDocument, ContextError> {
        self(iri)
    }
}

impl ContextSource for HashMap<String, Arc<Value>> {
    fn context(&self, iri: &str) -> Result<RemoteDocument, ContextError> {
        let document = self.get(iri).ok_or(ContextError::NotSupplied)?;
        Ok(RemoteDocument {
            url: iri.to_owned(),
            document: Arc::clone(document),
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Document<'d> {
    pub value: &'d Value,
    pub url: Option<&'d str>,
    pub context_url: Option<&'d str>,
}

impl<'d> From<&'d Value> for Document<'d> {
    fn from(value: &'d Value) -> Self {
        Self {
            value,
            url: None,
            context_url: None,
        }
    }
}

pub fn expand<'d>(
    document: impl Into<Document<'d>>,
    options: &Options,
    contexts: &dyn ContextSource,
) -> Result<Value, Error> {
    let mut processor = processor::Processor::new(options, contexts);
    processor.expand_document(document.into(), false)
}

pub fn compact<'d>(
    document: impl Into<Document<'d>>,
    context: &Value,
    options: &Options,
    contexts: &dyn ContextSource,
) -> Result<Value, Error> {
    let mut processor = processor::Processor::new(options, contexts);
    let document = document.into();
    let expanded = processor.expand_document(document, false)?;
    processor.compact_document(&expanded, context, document.url, false)
}

/// With a context, `@graph` holds the nodes even when there is only one. JSON-LD 1.0 says so and
/// W3C's tests of 1.1 expect it, though the text of 1.1 no longer has the sentence.
pub fn flatten<'d>(
    document: impl Into<Document<'d>>,
    context: Option<&Value>,
    options: &Options,
    contexts: &dyn ContextSource,
) -> Result<Value, Error> {
    let mut processor = processor::Processor::new(options, contexts);
    let document = document.into();
    let expanded = processor.expand_document(document, false)?;
    let flattened = processor.flatten_expanded(expanded)?;
    match context {
        Some(context) => processor.compact_document(&flattened, context, document.url, true),
        None => Ok(flattened),
    }
}
