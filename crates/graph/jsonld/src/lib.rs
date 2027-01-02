mod compact;
mod context;
mod error;
mod expand;
mod flatten;
mod frame;
mod from_rdf;
mod generalized;
pub use generalized::{GeneralizedQuad, generalized_rdf, omit_null_references};
mod iri;
mod keyword;
mod nodes;
mod processor;
mod value;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use serde_json::Value;

use self::compact::Listed;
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
    /// The terms that one use of a context may define. A small one can ask for any number, because
    /// contexts name and import each other.
    pub context_terms: usize,
    /// The nodes and values that a framed document may show, with one more for every 64 bytes of
    /// text. A small document can ask for a huge one: `@always` repeats a node wherever it is named.
    pub framed_size: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            remote_contexts: 32,
            depth: 128,
            context_terms: 1 << 20,
            framed_size: 1 << 20,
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

/// Where a property refers to a node, whether the node is shown there or only named.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Embed {
    Always,
    #[default]
    Once,
    Never,
}

/// What W3C's framing API takes beside a frame. The frame's own keywords go before it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Framing {
    pub embed: Embed,
    pub explicit: bool,
    pub omit_default: bool,
    /// Without a choice, `@graph` is left out unless there are several results, and in JSON-LD 1.0
    /// it never is.
    pub omit_graph: Option<bool>,
    pub require_all: bool,
    pub frame_default: bool,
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
    /// Look up a context in the caller's source.
    ///
    /// # Errors
    /// Return [`ContextError::NotSupplied`] for an absent document or
    /// [`ContextError::Unreadable`] if it could not be read.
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

/// Expand a JSON-LD document with the supplied contexts.
///
/// # Errors
/// Returns an error for invalid input, an unavailable context, a nesting
/// limit or cancellation.
pub fn expand<'d>(
    document: impl Into<Document<'d>>,
    options: &Options,
    contexts: &dyn ContextSource,
) -> Result<Value, Error> {
    let mut processor = processor::Processor::new(options, contexts);
    processor.expand_document(document.into())
}

/// Expand the document and express it in the requested context.
///
/// # Errors
/// Returns the [`expand`] error or an error interpreting the output context
/// or compacting a value.
pub fn compact<'d>(
    document: impl Into<Document<'d>>,
    context: &Value,
    options: &Options,
    contexts: &dyn ContextSource,
) -> Result<Value, Error> {
    let mut processor = processor::Processor::new(options, contexts);
    let document = document.into();
    let expanded = processor.expand_document(document)?;
    let url = document.url;
    processor.compact_document(&expanded, context, url, url, Listed::IfSeveral)
}

/// With a context, `@graph` holds the nodes even when there is only one. JSON-LD 1.0 says so and
/// W3C's tests of 1.1 expect it, though the text of 1.1 no longer has the sentence.
///
/// # Errors
/// Returns an error if expansion, collecting the nodes or optional compaction fails.
pub fn flatten<'d>(
    document: impl Into<Document<'d>>,
    context: Option<&Value>,
    options: &Options,
    contexts: &dyn ContextSource,
) -> Result<Value, Error> {
    let mut processor = processor::Processor::new(options, contexts);
    let document = document.into();
    let expanded = processor.expand_document(document)?;
    let flattened = processor.flatten_expanded(expanded)?;
    let url = document.url;
    match context {
        Some(context) => processor.compact_document(&flattened, context, url, url, Listed::IfAny),
        None => Ok(flattened),
    }
}

/// Lays the nodes of a document out as the frame asks, in the frame's own context.
///
/// # Errors
/// Returns an error if the document or frame is invalid, a required context
/// is unavailable, processing is cancelled or the result exceeds its limits.
pub fn frame<'d, 'f>(
    document: impl Into<Document<'d>>,
    frame: impl Into<Document<'f>>,
    framing: &Framing,
    options: &Options,
    contexts: &dyn ContextSource,
) -> Result<Value, Error> {
    let mut processor = processor::Processor::new(options, contexts);
    processor.frame_document(document.into(), frame.into(), framing)
}
