//! What servers answer.

use std::collections::HashMap;

use sparesults::{QueryResultsFormat, QueryResultsParser, SliceQueryResultsParserOutput};

use super::{RemoteError, Request, Response, Wants};
use crate::ContextCache;
use crate::acquire::negotiate::{NegotiateError, format_for_media_type, parse_response};
use crate::query::{Answer, Rows, relabel};

/// Of what a server says about a failure.
const MOST_WORDS: usize = 300;

impl Request {
    /// The answer to a query, or the statements of a graph.
    pub fn answer(&self, response: &Response) -> Result<Answer, RemoteError> {
        response.check()?;
        let media_type = response.content_type.as_deref().unwrap_or_default();
        let graph = match self.wants {
            Wants::Results => false,
            Wants::Graph => true,
            _ => format_for_media_type(media_type).is_some(),
        };
        if !graph {
            return results(media_type, &response.body);
        }
        let contexts = ContextCache::full();
        parse_response(&response.body, media_type, Some(&self.url), contexts)
            .map(Answer::Graph)
            .map_err(|error| match error {
                NegotiateError::UnsupportedMediaType(media_type) => {
                    RemoteError::MediaType(media_type)
                },
                NegotiateError::Parse(error) => RemoteError::Unreadable(error.to_string()),
            })
    }
}

impl Response {
    /// Whether the server did what the request says.
    pub fn check(&self) -> Result<(), RemoteError> {
        if (200..300).contains(&self.status) {
            return Ok(());
        }
        let start = &self.body[..self.body.len().min(4 * MOST_WORDS)];
        let text = String::from_utf8_lossy(start);
        let text = text.trim().chars().take(MOST_WORDS).collect();
        Err(RemoteError::Status(self.status, text))
    }
}

fn results(media_type: &str, body: &[u8]) -> Result<Answer, RemoteError> {
    let format = QueryResultsFormat::from_media_type(media_type)
        .filter(|format| *format != QueryResultsFormat::Csv)
        .ok_or_else(|| RemoteError::MediaType(media_type.to_owned()))?;
    let unreadable = |reason: String| RemoteError::Unreadable(reason);
    let output = QueryResultsParser::from_format(format)
        .for_slice(body)
        .map_err(|error| unreadable(error.to_string()))?;
    let solutions = match output {
        SliceQueryResultsParserOutput::Boolean(value) => return Ok(Answer::Boolean(value)),
        SliceQueryResultsParserOutput::Solutions(solutions) => solutions,
    };
    let variables = solutions.variables().to_vec();
    // The server's names for blank nodes mean nothing outside of its answer.
    let mut labels = HashMap::new();
    let rows = solutions
        .map(|solution| {
            let values = solution.map_err(|error| unreadable(error.to_string()))?;
            Ok(values
                .values()
                .to_vec()
                .into_iter()
                .map(|value| Some(relabel(value?, &mut labels)))
                .collect())
        })
        .collect::<Result<_, _>>()?;
    Ok(Answer::Rows(Rows { variables, rows }))
}
