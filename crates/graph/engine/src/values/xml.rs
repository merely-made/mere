//! XML content, compared as DOM's `isEqualNode` compares its nodes.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt::{Arguments, Write};
use std::mem::take;

use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesStart, Event};
use quick_xml::name::ResolveResult;
use quick_xml::{NsReader, XmlVersion};

use super::text::name_without_colon;

const SPACE: [char; 3] = [' ', '\t', '\n'];

/// One text for each list of nodes, or `None` if the source can't stand between two tags.
pub(super) fn read(source: &str) -> Option<String> {
    if source.contains(restricted) {
        return None;
    }
    let source = line_ends(source);
    let mut read = Read::default();
    // The reader would drop this character in front, where it can mark a file's byte order.
    let rest = source.trim_start_matches('\u{FEFF}');
    read.text.push_str(&source[..source.len() - rest.len()]);
    let mut reader = NsReader::from_str(rest);
    reader.config_mut().check_comments = true;
    let mut open = 0_usize;
    loop {
        match reader.read_event().ok()? {
            Event::Text(text) if text.contains("]]>") => return None,
            Event::Text(text) => read.text.push_str(&text),
            Event::GeneralRef(name) => match name.resolve_char_ref().ok()? {
                Some(c) if character(c) => read.text.push(c),
                Some(_) => return None,
                None => read.text.push_str(resolve_predefined_entity(&name)?),
            },
            Event::Start(tag) => {
                read.start(&reader, &tag)?;
                open += 1;
            },
            Event::Empty(tag) => {
                read.start(&reader, &tag)?;
                read.node(format_args!("</>"));
            },
            Event::End(_) => {
                read.node(format_args!("</>"));
                open -= 1;
            },
            Event::CData(text) => read.node(format_args!("[{:?}]", &*text)),
            Event::Comment(text) if text.ends_with('-') => return None,
            Event::Comment(text) => read.node(format_args!("<!{:?}>", &*text)),
            Event::PI(instruction) => {
                let target = instruction.target();
                if !name_without_colon(target) || target.eq_ignore_ascii_case("xml") {
                    return None;
                }
                let content = instruction.content().trim_start_matches(SPACE);
                read.node(format_args!("<?{target} {content:?}>"));
            },
            Event::Decl(_) | Event::DocType(_) => return None,
            Event::Eof if open > 0 => return None,
            Event::Eof => {
                read.node(format_args!(""));
                return Some(read.nodes);
            },
        }
    }
}

#[derive(Default)]
struct Read {
    nodes: String,
    /// The text that the next node ends.
    text: String,
}

impl Read {
    fn node(&mut self, node: Arguments<'_>) {
        if !self.text.is_empty() {
            let _ = write!(self.nodes, "{:?}", take(&mut self.text));
        }
        let _ = self.nodes.write_fmt(node);
    }

    fn start(&mut self, reader: &NsReader<&[u8]>, tag: &BytesStart<'_>) -> Option<()> {
        let tag_name = tag.name().into_inner();
        let (namespace, _) = reader.resolver().resolve_element(tag.name());
        let namespace = bound(tag_name, namespace)?;
        if tag_name.starts_with("xmlns:") || !apart(tag.attributes_raw()) {
            return None;
        }
        let mut attributes = BTreeMap::new();
        for attribute in tag.attributes() {
            let attribute = attribute.ok()?;
            let name = attribute.key.into_inner();
            let (namespace, local) = reader.resolver().resolve_attribute(attribute.key);
            let key = (bound(name, namespace)?, local.into_inner().to_owned());
            let value = attribute.normalized_value(XmlVersion::Explicit1_1).ok()?;
            let undeclares = name.starts_with("xmlns:") && value.is_empty();
            if undeclares || attribute.value.contains('<') || !value.chars().all(character) {
                return None;
            }
            if attributes.insert(key, value.into_owned()).is_some() {
                return None;
            }
        }
        self.node(format_args!("<{tag_name} {namespace:?} {attributes:?}>"));
        Some(())
    }
}

/// The namespace of a name, or `None` if the name or its prefix is none.
fn bound(name: &str, namespace: ResolveResult<'_>) -> Option<String> {
    let (prefix, local) = name.split_once(':').unwrap_or(("x", name));
    if !name_without_colon(prefix) || !name_without_colon(local) {
        return None;
    }
    match namespace {
        ResolveResult::Bound(namespace) => Some(namespace.into_inner().to_owned()),
        ResolveResult::Unbound => Some(String::new()),
        ResolveResult::Unknown(_) => None,
    }
}

/// Whether each attribute has space in front, which the reader does not ask for.
fn apart(attributes: &str) -> bool {
    let mut quote = None;
    let mut closed = false;
    attributes.chars().all(|c| {
        let space = SPACE.contains(&c);
        let right = !closed || space;
        closed = quote == Some(c);
        quote = match quote {
            Some(_) if closed => None,
            None => matches!(c, '"' | '\'').then_some(c),
            open => open,
        };
        right
    })
}

/// XML 1.1 reads five ways to end a line as one.
fn line_ends(source: &str) -> Cow<'_, str> {
    if !source.contains(['\r', '\u{85}', '\u{2028}']) {
        return source.into();
    }
    let read = source.replace("\r\n", "\n").replace("\r\u{85}", "\n");
    read.replace(['\r', '\u{85}', '\u{2028}'], "\n").into()
}

fn character(c: char) -> bool {
    !matches!(c, '\0' | '\u{FFFE}' | '\u{FFFF}')
}

/// Characters that XML 1.1 has only as references.
fn restricted(c: char) -> bool {
    !character(c)
        || matches!(c, '\u{1}'..='\u{8}' | '\u{B}'..='\u{C}' | '\u{E}'..='\u{1F}'
            | '\u{7F}'..='\u{84}' | '\u{86}'..='\u{9F}')
}
