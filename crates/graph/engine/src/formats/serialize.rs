use std::io::{self, Write};

use oxrdf::Quad;
use oxrdfio::{JsonLdProfile, RdfFormat, RdfSerializer, WriterQuadSerializer};
use oxttl::{NQuadsParser, NQuadsSerializer, TriGParser, TriGSerializer};

use crate::acquire::ingest::{GraphContribution, ImportEnvelope, IngestError, from_quads_envelope};
use crate::dataset::{IndexedDataset, View};
use crate::profile::vocab::is_vocabulary_quad;
use crate::{RdfSource, dataset_quads, dataset_quads_with_history, vocabulary_alignment_quads};

/// Writes statements one at a time in an RDF format.
pub struct QuadWriter<W: Write>(Writing<W>);

enum Writing<W: Write> {
    AsTheyCome(WriterQuadSerializer<W>),
    /// The lists and the graphs of JSON-LD are only known at the end.
    JsonLd(W, Vec<Quad>),
}

impl<W: Write> QuadWriter<W> {
    /// JSON-LD is written in the expanded form, or statement by statement if the format asks for
    /// the streaming profile.
    pub fn new(format: RdfFormat, writer: W) -> Self {
        Self(match format {
            RdfFormat::JsonLd { profile } if !profile.contains(JsonLdProfile::Streaming) => {
                Writing::JsonLd(writer, Vec::new())
            },
            format => {
                Writing::AsTheyCome(RdfSerializer::from_format(format).for_writer(writer))
            },
        })
    }

    /// A format without named graphs refuses a statement in one.
    pub fn write(&mut self, quad: Quad) -> io::Result<()> {
        match &mut self.0 {
            Writing::AsTheyCome(writer) => writer.serialize_quad(&quad),
            Writing::JsonLd(_, quads) => {
                quads.push(quad);
                Ok(())
            },
        }
    }

    pub fn finish(self) -> io::Result<W> {
        match self.0 {
            Writing::AsTheyCome(writer) => writer.finish(),
            Writing::JsonLd(mut writer, quads) => {
                let document = mere_jsonld::from_rdf(&quads, &mere_jsonld::Options::default())
                    .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
                serde_json::to_writer(&mut writer, &document)?;
                Ok(writer)
            },
        }
    }
}

/// Writes the statements of a dataset, without Mere's own vocabulary.
pub fn write_dataset<W: Write>(
    dataset: &IndexedDataset,
    view: View,
    format: RdfFormat,
    writer: W,
) -> io::Result<W> {
    let mut writer = QuadWriter::new(format, writer);
    for quad in dataset.quads(view) {
        writer.write(quad)?;
    }
    writer.finish()
}

pub fn to_nquads<S: RdfSource + ?Sized>(graph: &S) -> String {
    to_nquads_from_quads(dataset_quads(graph))
}

pub fn to_nquads_with_history<S: RdfSource + ?Sized>(graph: &S) -> String {
    to_nquads_from_quads(dataset_quads_with_history(graph))
}

fn to_nquads_from_quads(quads: Vec<oxrdf::Quad>) -> String {
    let mut serializer = NQuadsSerializer::new().for_writer(Vec::<u8>::new());
    for quad in quads.iter().chain(vocabulary_alignment_quads().iter()) {
        serializer
            .serialize_quad(quad)
            .expect("writing N-Quads to an in-memory Vec is infallible");
    }
    String::from_utf8(serializer.finish()).expect("oxttl emits valid UTF-8")
}

pub fn to_trig<S: RdfSource + ?Sized>(graph: &S) -> Result<String, String> {
    to_trig_from_quads(dataset_quads(graph))
}

pub fn to_trig_with_history<S: RdfSource + ?Sized>(graph: &S) -> Result<String, String> {
    to_trig_from_quads(dataset_quads_with_history(graph))
}

fn to_trig_from_quads(quads: Vec<oxrdf::Quad>) -> Result<String, String> {
    let mut serializer = TriGSerializer::new().for_writer(Vec::<u8>::new());
    for quad in quads.iter().chain(vocabulary_alignment_quads().iter()) {
        serializer.serialize_quad(quad).map_err(|e| e.to_string())?;
    }
    let bytes = serializer.finish().map_err(|e| e.to_string())?;
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

pub fn from_nquads(text: &str, namespace: &str) -> Result<GraphContribution, IngestError> {
    from_nquads_envelope(text, namespace).map(ImportEnvelope::into_contribution)
}

pub fn from_nquads_envelope(text: &str, namespace: &str) -> Result<ImportEnvelope, IngestError> {
    let mut quads = Vec::new();
    for quad in NQuadsParser::new().for_slice(text.as_bytes()) {
        let quad = quad.map_err(|e| IngestError::Parse(e.to_string()))?;
        if !is_vocabulary_quad(&quad) {
            quads.push(quad);
        }
    }
    from_quads_envelope(quads, namespace)
}

pub fn from_trig(text: &str, namespace: &str) -> Result<GraphContribution, IngestError> {
    from_trig_envelope(text, namespace).map(ImportEnvelope::into_contribution)
}

pub fn from_trig_envelope(text: &str, namespace: &str) -> Result<ImportEnvelope, IngestError> {
    let mut quads = Vec::new();
    for quad in TriGParser::new().for_slice(text.as_bytes()) {
        let quad = quad.map_err(|e| IngestError::Parse(e.to_string()))?;
        if !is_vocabulary_quad(&quad) {
            quads.push(quad);
        }
    }
    from_quads_envelope(quads, namespace)
}
