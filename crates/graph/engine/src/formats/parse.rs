use std::io::Read;

pub use mere_jsonld::ProcessingMode;
use oxrdfio::RdfFormat;
use oxttl::{TriGParser, TurtleParser};

use crate::acquire::ingest::{ContextCache, IngestError, offline_loader};
use crate::dataset::load::{Watch, in_default_graph, load_lines, load_statements};
use crate::dataset::{IndexedDataset, LoadError, LoadOptions};

pub fn parse_ntriples(text: &str, base_iri: Option<&str>) -> Result<IndexedDataset, IngestError> {
    parse(
        RdfFormat::NTriples,
        text.as_bytes(),
        base_iri,
        ContextCache::new(),
    )
}

pub fn parse_nquads(text: &str, base_iri: Option<&str>) -> Result<IndexedDataset, IngestError> {
    parse(
        RdfFormat::NQuads,
        text.as_bytes(),
        base_iri,
        ContextCache::new(),
    )
}

pub fn parse_turtle(text: &str, base_iri: Option<&str>) -> Result<IndexedDataset, IngestError> {
    parse(
        RdfFormat::Turtle,
        text.as_bytes(),
        base_iri,
        ContextCache::new(),
    )
}

pub fn parse_trig(text: &str, base_iri: Option<&str>) -> Result<IndexedDataset, IngestError> {
    parse(
        RdfFormat::TriG,
        text.as_bytes(),
        base_iri,
        ContextCache::new(),
    )
}

pub fn parse_rdfxml(bytes: &[u8], base_iri: Option<&str>) -> Result<IndexedDataset, IngestError> {
    parse(RdfFormat::RdfXml, bytes, base_iri, ContextCache::new())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextDirection {
    #[default]
    DirectionalLanguageTag,
    I18nDatatype,
    CompoundLiteral,
    Dropped,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JsonLdOptions {
    pub processing_mode: ProcessingMode,
    pub text_direction: TextDirection,
    pub expand_context: Option<serde_json::Value>,
}

pub fn parse_jsonld(
    bytes: &[u8],
    contexts: ContextCache,
    base_iri: Option<&str>,
    options: JsonLdOptions,
) -> Result<IndexedDataset, IngestError> {
    let watch = Watch::new(LoadOptions::default());
    load_jsonld(bytes, contexts, base_iri, options, &watch).map_err(failed)
}

fn load_jsonld(
    from: impl Read + Send,
    contexts: ContextCache,
    base_iri: Option<&str>,
    options: JsonLdOptions,
    watch: &Watch<'_>,
) -> Result<IndexedDataset, LoadError> {
    let mut parser = oxjsonld::JsonLdParser::new()
        .with_processing_mode(match options.processing_mode {
            ProcessingMode::JsonLd1_0 => oxjsonld::JsonLdProcessingMode::JsonLd1_0,
            ProcessingMode::JsonLd1_1 => oxjsonld::JsonLdProcessingMode::JsonLd1_1,
        })
        .with_rdf_direction(match options.text_direction {
            TextDirection::DirectionalLanguageTag => oxjsonld::JsonLdRdfDirection::DirLangString,
            TextDirection::I18nDatatype => oxjsonld::JsonLdRdfDirection::I18nDatatype,
            TextDirection::CompoundLiteral => oxjsonld::JsonLdRdfDirection::CompoundLiteral,
            TextDirection::Dropped => oxjsonld::JsonLdRdfDirection::Drop,
        });
    if let Some(context) = options.expand_context {
        parser = parser.with_expand_context(context.to_string());
    }
    if let Some(base) = base_iri {
        parser = parser
            .with_base_iri(base)
            .map_err(|error| LoadError::Failed(format!("invalid JSON-LD base IRI: {error}")))?;
    }
    let quads = parser
        .for_reader(from)
        .with_load_document_callback(offline_loader(contexts));
    load_statements(quads, watch)
}

pub fn parse(
    format: RdfFormat,
    bytes: &[u8],
    base_iri: Option<&str>,
    contexts: ContextCache,
) -> Result<IndexedDataset, IngestError> {
    load(format, bytes, base_iri, contexts, LoadOptions::default()).map_err(failed)
}

fn failed(error: LoadError) -> IngestError {
    IngestError::Parse(error.to_string())
}

fn invalid_base(error: impl std::fmt::Display) -> LoadError {
    LoadError::Failed(error.to_string())
}

/// Loads a text of any length, on every core with the feature `parallel`.
///
/// A dataset that is there already stays as it is until the caller puts the new one in its place. The threads are
/// those of the rayon pool in which this is called.
///
/// # Errors
///
/// If the text can't be read or is not in the format, if it is over a limit, or if it was told to stop.
pub fn load(
    format: RdfFormat,
    from: impl Read + Send,
    base_iri: Option<&str>,
    contexts: ContextCache,
    options: LoadOptions<'_>,
) -> Result<IndexedDataset, LoadError> {
    use RdfFormat as F;
    let watch = Watch::new(options);
    let from = watch.reader(from);
    match format {
        F::NTriples => load_lines(from, false, &watch),
        F::NQuads => load_lines(from, true, &watch),
        F::Turtle => {
            let mut parser = TurtleParser::new();
            if let Some(base) = base_iri {
                parser = parser.with_base_iri(base).map_err(invalid_base)?;
            }
            let triples = parser.for_reader(from);
            load_statements(triples.map(|triple| triple.map(in_default_graph)), &watch)
        },
        F::TriG => {
            let mut parser = TriGParser::new();
            if let Some(base) = base_iri {
                parser = parser.with_base_iri(base).map_err(invalid_base)?;
            }
            load_statements(parser.for_reader(from), &watch)
        },
        F::RdfXml => {
            let mut parser = oxrdfxml::RdfXmlParser::new();
            if let Some(base) = base_iri {
                parser = parser.with_base_iri(base).map_err(invalid_base)?;
            }
            let triples = parser.for_reader(from);
            load_statements(triples.map(|triple| triple.map(in_default_graph)), &watch)
        },
        F::JsonLd { .. } => load_jsonld(from, contexts, base_iri, JsonLdOptions::default(), &watch),
        other => Err(LoadError::Failed(format!(
            "unsupported RDF format: {}",
            other.iri()
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dataset::View;

    fn rows(dataset: &IndexedDataset) -> usize {
        dataset.len()
    }

    #[test]
    fn base_iri_resolves_relative_iris_and_absence_rejects_them() {
        let text = "<a> <http://p/> <b> .
";
        assert_eq!(rows(&parse_turtle(text, Some("http://x/")).unwrap()), 1);
        assert!(parse_turtle(text, None).is_err());
        let trig = "<g> { <a> <http://p/> <b> . }
";
        assert_eq!(rows(&parse_trig(trig, Some("http://x/")).unwrap()), 1);
        assert!(parse_trig(trig, None).is_err());
        assert!(parse_turtle(text, Some("not an iri")).is_err());
    }

    #[test]
    fn line_formats_take_and_ignore_a_base() {
        let nt = "<http://a/> <http://p/> \"x\" .
";
        assert_eq!(rows(&parse_ntriples(nt, Some("http://x/")).unwrap()), 1);
        let nq = "<http://a/> <http://p/> \"x\" <http://g/> .
";
        assert_eq!(rows(&parse_nquads(nq, None).unwrap()), 1);
        assert!(parse_nquads("<a> <p>", None).is_err());
    }

    #[test]
    fn rdfxml_resolves_against_the_base() {
        let xml = br#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
            <rdf:Description rdf:about="a"><rdf:type rdf:resource="b"/></rdf:Description></rdf:RDF>"#;
        assert_eq!(rows(&parse_rdfxml(xml, Some("http://x/")).unwrap()), 1);
        assert!(parse_rdfxml(b"<not-xml", None).is_err());
    }

    #[test]
    fn jsonld_serves_contexts_from_the_cache_only() {
        let doc = br#"{"@context":"http://c.example/ctx","@id":"a","name":"n"}"#;
        let cache = ContextCache::new().with(
            "http://c.example/ctx",
            br#"{"@context":{"name":"http://schema.org/name"}}"#.to_vec(),
        );
        let options = JsonLdOptions::default();
        let ds = parse_jsonld(doc, cache, Some("http://x/"), options.clone()).unwrap();
        assert_eq!(rows(&ds), 1);
        let err = parse_jsonld(doc, ContextCache::new(), Some("http://x/"), options).unwrap_err();
        assert!(err.to_string().contains("refused remote @context"));
    }

    #[test]
    fn the_processing_mode_defaults_to_1_1_and_1_0_refuses_a_1_1_context() {
        let doc = br#"{"@context":{"@version":1.1,"name":"http://schema.org/name"},"@id":"http://a/","name":"n"}"#;
        let parse = |mode| {
            let options = JsonLdOptions {
                processing_mode: mode,
                ..JsonLdOptions::default()
            };
            parse_jsonld(doc, ContextCache::new(), None, options)
        };
        assert_eq!(rows(&parse(ProcessingMode::default()).unwrap()), 1);
        assert_eq!(
            JsonLdOptions::default().processing_mode,
            ProcessingMode::JsonLd1_1
        );
        assert!(parse(ProcessingMode::JsonLd1_0).is_err());
    }

    #[test]
    fn a_text_keeps_its_direction_unless_told_otherwise() {
        let doc = br#"{"@id":"http://a/","http://p/":{"@value":"n","@language":"en","@direction":"ltr"}}"#;
        let objects = |text_direction| {
            let options = JsonLdOptions {
                text_direction,
                ..JsonLdOptions::default()
            };
            let ds = parse_jsonld(doc, ContextCache::new(), None, options).unwrap();
            let mut objects: Vec<_> = ds
                .quads(View::Live)
                .map(|quad| quad.object.to_string())
                .collect();
            objects.sort();
            objects
        };
        assert_eq!(objects(TextDirection::default()), ["\"n\"@en--ltr"]);
        assert_eq!(objects(TextDirection::Dropped), ["\"n\"@en"]);
        assert_eq!(
            objects(TextDirection::I18nDatatype),
            ["\"n\"^^<https://www.w3.org/ns/i18n#en_ltr>"]
        );
        assert_eq!(objects(TextDirection::CompoundLiteral).len(), 4);
    }

    #[test]
    fn a_context_given_by_the_caller_applies_before_the_ones_of_the_document() {
        let doc = br#"{"@id":"http://a/","name":"n"}"#;
        let options = JsonLdOptions {
            expand_context: Some(
                serde_json::json!({"@context": {"name": "http://schema.org/name"}}),
            ),
            ..JsonLdOptions::default()
        };
        assert_eq!(
            rows(&parse_jsonld(doc, ContextCache::new(), None, options).unwrap()),
            1
        );
        let ds = parse_jsonld(doc, ContextCache::new(), None, JsonLdOptions::default()).unwrap();
        assert_eq!(rows(&ds), 0);
    }

    #[test]
    fn parsed_rows_are_held_and_read_back_without_the_evaluator() {
        let ds = parse_turtle("<http://a/> <http://p/> <http://b/> .", None).unwrap();
        let quads: Vec<_> = ds.quads(View::Live).collect();
        assert_eq!(quads.len(), 1);
        assert_eq!(quads[0].graph_name, oxrdf::GraphName::DefaultGraph);
    }

    #[cfg(feature = "query")]
    #[test]
    fn rows_are_held_and_the_default_graph_reads_live() {
        let ds = parse_turtle("<http://a/> <http://p/> <http://b/> .", None).unwrap();
        let answered = crate::query::sparql_on(
            &ds,
            "SELECT ?o WHERE { <http://a/> <http://p/> ?o }",
            View::Live,
            Default::default(),
        )
        .unwrap();
        assert_eq!(answered.table(crate::query::plain_text).1.len(), 1);
    }
}
