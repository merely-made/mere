use std::cell::RefCell;
use std::io::{self, Write};

use oxrdf::Quad;
use oxrdfio::{JsonLdProfile, RdfFormat, RdfSerializer, WriterQuadSerializer};
use oxttl::{NQuadsParser, NQuadsSerializer, TriGParser, TriGSerializer};

use crate::acquire::ingest::{GraphContribution, ImportEnvelope, IngestError, from_quads_envelope};
use crate::cores;
use crate::dataset::{self, Graphs, IndexedDataset, ReadView, View};
use crate::profile::vocab::is_vocabulary_quad;
use crate::{RdfSource, dataset_quads, dataset_quads_with_history, vocabulary_alignment_quads};

/// The statements that one core writes before it takes more.
const PIECE: usize = if cfg!(test) { 3 } else { 1 << 12 };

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
        Self(match is_known_at_the_end(format) {
            true => Writing::JsonLd(writer, Vec::new()),
            false => Writing::AsTheyCome(RdfSerializer::from_format(format).for_writer(writer)),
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

fn is_known_at_the_end(format: RdfFormat) -> bool {
    matches!(format, RdfFormat::JsonLd { profile } if !profile.contains(JsonLdProfile::Streaming))
}

/// Writes the statements of a dataset, without Mere's own vocabulary. It is what a [`QuadWriter`] writes.
pub fn write_dataset<W: Write>(
    dataset: &IndexedDataset,
    view: View,
    format: RdfFormat,
    mut writer: W,
) -> io::Result<W> {
    if is_known_at_the_end(format) {
        let mut writer = QuadWriter::new(format, writer);
        for quad in dataset.quads(view) {
            writer.write(quad)?;
        }
        return writer.finish();
    }
    let mut rows = dataset.pattern(None, None, None, Graphs::All, ReadView::Asserted(view));
    let mut before = None;
    loop {
        let now: Vec<_> = rows.by_ref().take(PIECE * 4 * cores::count()).collect();
        let mut pieces = Vec::new();
        for rows in now.chunks(PIECE) {
            pieces.push(Piece { before, rows });
            before = Some(what_counts_after(before, rows));
        }
        let is_end = pieces.is_empty();
        if is_end {
            pieces.push(Piece { before, rows: &[] });
        }
        for text in cores::each(pieces, |piece| piece.text(dataset, format)) {
            writer.write_all(&text?)?;
        }
        if is_end {
            return Ok(writer);
        }
    }
}

/// Statements one after another, which one core writes. One without statements is the end of the text.
struct Piece<'a> {
    before: Option<[dataset::Quad; 2]>,
    rows: &'a [dataset::Quad],
}

/// All that a writer remembers of the statements that it has written: the first one after the last change of the
/// subject or the graph, and the last one.
fn what_counts_after(
    before: Option<[dataset::Quad; 2]>,
    rows: &[dataset::Quad],
) -> [dataset::Quad; 2] {
    let last = rows[rows.len() - 1];
    let is_other = |row: &dataset::Quad| (row.graph, row.subject) != (last.graph, last.subject);
    let first = match (rows.iter().rposition(is_other), before) {
        (Some(other), _) => rows[other + 1],
        (None, Some([first, _])) if !is_other(&first) => first,
        (None, _) => rows[0],
    };
    [first, last]
}

impl Piece<'_> {
    fn text(self, dataset: &IndexedDataset, format: RdfFormat) -> io::Result<Vec<u8>> {
        let text = RefCell::default();
        let mut writer = RdfSerializer::from_format(format).for_writer(Text(&text));
        if let Some([first, last]) = &self.before {
            writer.serialize_quad(&dataset.externalize_quad(first))?;
            if last != first {
                writer.serialize_quad(&dataset.externalize_quad(last))?;
            }
            // That is in the piece before.
            text.borrow_mut().clear();
        }
        for row in self.rows {
            writer.serialize_quad(&dataset.externalize_quad(row))?;
        }
        if self.rows.is_empty() {
            writer.finish()?;
        }
        Ok(text.take())
    }
}

struct Text<'a>(&'a RefCell<Vec<u8>>);

impl Write for Text<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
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

#[cfg(all(test, feature = "query"))]
#[path = "serialize_tests.rs"]
mod tests;
