//! SPARQL servers and graph stores of other people. Nothing here opens a connection: a [`Grant`] makes a
//! [`Request`], and the host carries it out.

use std::collections::BTreeSet;
use std::fmt;

use oxrdf::{NamedNode, Variable};
use url::Url;

mod graphs;
mod protocol;
mod read;

pub use graphs::{GraphChange, StoredGraph};
pub use protocol::{RemoteDataset, Via};

/// What a person allows for one server. Without one, nothing can be asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grant {
    endpoint: NamedNode,
    url: Url,
    values: BTreeSet<Variable>,
    writing: bool,
    via: Via,
}

impl Grant {
    /// The server may be asked. The text of a query goes there, and no value from the person's own graph.
    pub fn new(endpoint: NamedNode) -> Result<Self, RemoteError> {
        let mut url = Url::parse(endpoint.as_str())
            .ok()
            .filter(|url| matches!(url.scheme(), "http" | "https"))
            .ok_or_else(|| RemoteError::Address(endpoint.clone()))?;
        url.set_fragment(None);
        Ok(Self {
            endpoint,
            url,
            values: BTreeSet::new(),
            writing: false,
            via: Via::default(),
        })
    }

    /// Where a `SERVICE` clause asks the server about these variables, their values may go there too.
    #[must_use]
    pub fn with_values(mut self, variables: impl IntoIterator<Item = Variable>) -> Self {
        self.values.extend(variables);
        self
    }

    /// The server may be told to change what it holds.
    #[must_use]
    pub fn with_writing(mut self) -> Self {
        self.writing = true;
        self
    }

    #[must_use]
    pub fn with_via(mut self, via: Via) -> Self {
        self.via = via;
        self
    }

    #[must_use]
    pub fn endpoint(&self) -> &NamedNode {
        &self.endpoint
    }

    pub(crate) fn values(&self) -> &BTreeSet<Variable> {
        &self.values
    }

    /// The granted address with more parameters.
    fn address(&self, added: &str) -> String {
        let mut url = self.url.clone();
        if !added.is_empty() {
            let query = match url.query().filter(|query| !query.is_empty()) {
                Some(query) => format!("{query}&{added}"),
                None => added.to_owned(),
            };
            url.set_query(Some(&query));
        }
        url.into()
    }

    fn check_writing(&self) -> Result<(), RemoteError> {
        if self.writing {
            Ok(())
        } else {
            Err(RemoteError::ReadOnly(self.endpoint.clone()))
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Get,
    Head,
    Post,
    Put,
    Delete,
}

impl Method {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Head => "HEAD",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Delete => "DELETE",
        }
    }
}

/// One HTTP request. The grant is for its address alone: a host follows no redirect to another one, and sends no
/// cookies and no referrer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    /// The server as the grant names it.
    pub endpoint: NamedNode,
    pub method: Method,
    pub url: String,
    pub accept: Option<String>,
    pub content_type: Option<&'static str>,
    pub body: Vec<u8>,
    wants: Wants,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wants {
    /// `SELECT` and `ASK`
    Results,
    /// `CONSTRUCT`, `DESCRIBE`, and the graph of a store
    Graph,
    /// The query is in words that we don't know.
    Either,
    Nothing,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub content_type: Option<String>,
    /// Where a store has put a new graph.
    pub location: Option<String>,
    pub body: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RemoteError {
    /// Requests only go to `http` and `https`.
    Address(NamedNode),
    /// The person did not allow a change.
    ReadOnly(NamedNode),
    /// The text of an update names its graphs, and so does the request.
    DatasetTwice,
    /// The server did not do it. With the start of what it says about that.
    Status(u16, String),
    MediaType(String),
    Unreadable(String),
}

impl fmt::Display for RemoteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Address(address) => write!(f, "{address} is not an http or https address"),
            Self::ReadOnly(endpoint) => write!(f, "no permission to change {endpoint}"),
            Self::DatasetTwice => f.write_str("both the update and the request name its graphs"),
            Self::Status(status, text) if text.is_empty() => write!(f, "HTTP status {status}"),
            Self::Status(status, text) => write!(f, "HTTP status {status}: {text}"),
            Self::MediaType(media_type) => write!(f, "can't read an answer in {media_type:?}"),
            Self::Unreadable(reason) => write!(f, "the answer can't be read: {reason}"),
        }
    }
}

impl std::error::Error for RemoteError {}

#[cfg(test)]
mod tests;
