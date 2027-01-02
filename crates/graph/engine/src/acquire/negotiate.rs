pub mod json_ld;
pub mod link;

use crate::acquire::ingest::{ContextCache, IngestError};
use crate::dataset::IndexedDataset;
use crate::formats::{RdfFormat, parse};
use oxrdfio::JsonLdProfileSet;

pub const PARSED_FORMATS: [RdfFormat; 6] = [
    RdfFormat::Turtle,
    RdfFormat::JsonLd {
        profile: JsonLdProfileSet::empty(),
    },
    RdfFormat::TriG,
    RdfFormat::NQuads,
    RdfFormat::NTriples,
    RdfFormat::RdfXml,
];

#[must_use]
pub fn format_for_media_type(media_type: &str) -> Option<RdfFormat> {
    let subtype = media_type
        .split(';')
        .next()?
        .split_once('/')?
        .1
        .trim()
        .to_ascii_lowercase();
    let subtype = subtype.strip_prefix("x-").unwrap_or(&subtype);
    if matches!(subtype, "json" | "plain" | "xml") {
        return None;
    }
    RdfFormat::from_media_type(media_type).filter(|format| !matches!(format, RdfFormat::N3))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AcceptEntry {
    pub format: RdfFormat,
    pub q_milli: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AcceptPolicy {
    pub entries: Vec<AcceptEntry>,
}

impl Default for AcceptPolicy {
    fn default() -> Self {
        const Q: [u16; 6] = [1000, 1000, 900, 900, 800, 500];
        AcceptPolicy {
            entries: PARSED_FORMATS
                .into_iter()
                .zip(Q)
                .map(|(format, q_milli)| AcceptEntry { format, q_milli })
                .collect(),
        }
    }
}

impl AcceptPolicy {
    #[must_use]
    pub fn narrowed_to(&self, formats: &[RdfFormat]) -> AcceptPolicy {
        AcceptPolicy {
            entries: self
                .entries
                .iter()
                .copied()
                .filter(|entry| formats.contains(&entry.format))
                .collect(),
        }
    }

    #[must_use]
    pub fn header_value(&self) -> String {
        self.entries
            .iter()
            .map(|entry| {
                let q = entry.q_milli.min(1000);
                if q == 1000 {
                    entry.format.media_type().into_owned()
                } else {
                    let text = format!("{q:03}");
                    format!(
                        "{};q=0.{}",
                        entry.format.media_type(),
                        text.trim_end_matches('0')
                    )
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[derive(Debug)]
pub enum NegotiateError {
    UnsupportedMediaType(String),
    Parse(IngestError),
}

impl std::fmt::Display for NegotiateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NegotiateError::UnsupportedMediaType(t) => write!(f, "unsupported media type: {t:?}"),
            NegotiateError::Parse(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for NegotiateError {}

pub fn parse_content_type(value: &str) -> Result<RdfFormat, NegotiateError> {
    format_for_media_type(value)
        .ok_or_else(|| NegotiateError::UnsupportedMediaType(value.trim().to_owned()))
}

pub fn parse_response(
    bytes: &[u8],
    content_type: &str,
    base_iri: Option<&str>,
    contexts: ContextCache,
) -> Result<IndexedDataset, NegotiateError> {
    parse::parse(parse_content_type(content_type)?, bytes, base_iri, contexts)
        .map_err(NegotiateError::Parse)
}

#[cfg(test)]
mod tests;
