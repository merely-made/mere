//! RDF/XML can be cut behind each element that is directly in `rdf:RDF`.
//!
//! What a reader knows there is what the text before the first of them says: entities, prefixes, the base, the
//! language. So each piece begins with this text. Besides, no two `rdf:ID` may be the same, and that is seen when the
//! pieces are put together.

use oxrdfxml::RdfXmlParser;
use quick_xml::Reader as Xml;
use quick_xml::events::{BytesStart, Event};

use super::{Cut, Look, Reader, Unsure};

/// If there is more than this before the first element, nothing is cut.
const OPENING: usize = if cfg!(test) { 700 } else { 1 << 16 };

pub(super) struct Elements {
    parser: RdfXmlParser,
    /// Everything before is looked at.
    at: usize,
    /// How many elements are open.
    depth: usize,
    /// All up to `<rdf:RDF …>`, and `</rdf:RDF>`.
    opening: Vec<u8>,
    closing: Vec<u8>,
}

impl Elements {
    pub(super) fn new(parser: RdfXmlParser) -> Self {
        Self {
            parser,
            at: 0,
            depth: 0,
            opening: Vec::new(),
            closing: Vec::new(),
        }
    }

    /// Here begins the outermost element.
    fn open(&mut self, text: &[u8], tag: &BytesStart<'_>) -> Result<(), Unsure> {
        let name = tag.name();
        if !self.opening.is_empty() || name.local_name().as_ref() != "RDF" || text.len() > OPENING {
            return Err(Unsure);
        }
        self.opening = text.to_vec();
        self.closing = format!("</{}>", name.as_ref()).into_bytes();
        // `rdf:RDF` says nothing alone. An `RDF` of another vocabulary would be a type
        let nothing = [&self.opening[..], &self.closing].concat();
        let mut nothing = self.parser.clone().for_slice(&nothing);
        if nothing.next().is_some() || !nothing.into_known_ids().is_empty() {
            return Err(Unsure);
        }
        Ok(())
    }
}

impl Look for Elements {
    fn go_on(&mut self, text: &[u8]) -> Result<Option<Cut>, Unsure> {
        let begin = self.at;
        let mut xml = Xml::from_reader(&text[begin..]);
        // Its elements can have begun before the text does
        xml.config_mut().allow_unmatched_ends = true;
        let mut cut = None;
        // It fails at a mistake, and at the end of a text that goes on
        while let Ok(event) = xml.read_event() {
            let at = begin + xml.buffer_position() as usize;
            match &event {
                Event::Eof => break,
                Event::Start(tag) => {
                    if self.depth == 0 {
                        self.open(&text[..at], tag)?;
                    }
                    self.depth += 1;
                },
                Event::End(_) => self.depth = self.depth.saturating_sub(1),
                Event::Decl(_) | Event::DocType(_) if !self.opening.is_empty() => {
                    return Err(Unsure);
                },
                _ => {},
            }
            self.at = at;
            if self.depth == 1 && matches!(event, Event::Empty(_) | Event::End(_)) {
                cut = Some(Cut { at, inside: true });
            }
        }
        Ok(cut)
    }

    fn opening(&self) -> &[u8] {
        &self.opening
    }

    fn closing(&self, _: Cut) -> &[u8] {
        &self.closing
    }

    fn moved(&mut self, from: usize, to: usize) {
        self.at = self.at - from + to;
    }

    fn reader(&mut self) -> Option<Reader> {
        None
    }
}
