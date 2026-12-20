use oxttl::{NQuadsParser, NQuadsSerializer, TriGParser, TriGSerializer};

use crate::acquire::ingest::{GraphContribution, ImportEnvelope, IngestError, from_quads_envelope};
use crate::profile::vocab::is_vocabulary_quad;
use crate::{RdfSource, dataset_quads, dataset_quads_with_history, vocabulary_alignment_quads};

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
