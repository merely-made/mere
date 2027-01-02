use std::fmt::Write;

use oxrdf::{GraphName, NamedNode, NamedOrBlankNode, Quad, Term};

pub fn write_canonical_quad(quad: &Quad, out: &mut String) {
    write_triple(&quad.subject, &quad.predicate, &quad.object, out);
    match &quad.graph_name {
        GraphName::DefaultGraph => (),
        GraphName::NamedNode(node) => {
            write_canonical_iri([node.as_str()], out);
            out.push(' ');
        },
        GraphName::BlankNode(node) => {
            out.push_str("_:");
            out.push_str(node.as_str());
            out.push(' ');
        },
    }
    out.push_str(".\n");
}

fn write_triple(
    subject: &NamedOrBlankNode,
    predicate: &NamedNode,
    object: &Term,
    out: &mut String,
) {
    match subject {
        NamedOrBlankNode::NamedNode(node) => write_canonical_iri([node.as_str()], out),
        NamedOrBlankNode::BlankNode(node) => {
            out.push_str("_:");
            out.push_str(node.as_str());
        },
    }
    out.push(' ');
    write_canonical_iri([predicate.as_str()], out);
    out.push(' ');
    write_canonical_term(object, out);
    out.push(' ');
}

/// Writes a term as it stands in a canonical line. A blank node keeps its label.
pub fn write_canonical_term(term: &Term, out: &mut String) {
    match term {
        Term::NamedNode(node) => write_canonical_iri([node.as_str()], out),
        Term::BlankNode(node) => {
            out.push_str("_:");
            out.push_str(node.as_str());
        },
        Term::Literal(value) => write_canonical_literal(
            value.value(),
            value.datatype().as_str(),
            value.language(),
            value.direction(),
            out,
        ),
        Term::Triple(triple) => {
            out.push_str("<<( ");
            write_triple(&triple.subject, &triple.predicate, &triple.object, out);
            out.push_str(")>>");
        },
    }
}

pub fn write_canonical_literal(
    value: &str,
    datatype: &str,
    language: Option<&str>,
    direction: Option<oxrdf::BaseDirection>,
    out: &mut String,
) {
    out.push('"');
    for c in value.chars() {
        match c {
            '\u{8}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{C}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\0'..='\u{1F}' | '\u{7F}' | '\u{FFFE}' | '\u{FFFF}' => escaped(c, out),
            _ => out.push(c),
        }
    }
    out.push('"');
    if let Some(language) = language {
        out.push('@');
        out.extend(language.chars().map(|c| c.to_ascii_lowercase()));
        if let Some(direction) = direction {
            let _ = write!(out, "--{direction}");
        }
    } else if datatype != oxrdf::vocab::xsd::STRING.as_str() {
        out.push_str("^^");
        write_canonical_iri([datatype], out);
    }
}

/// Writes an IRI, which is given in parts, with its brackets.
pub fn write_canonical_iri<'a>(parts: impl IntoIterator<Item = &'a str>, out: &mut String) {
    out.push('<');
    for c in parts.into_iter().flat_map(str::chars) {
        match c {
            '\0'..=' ' | '<' | '>' | '"' | '{' | '}' | '|' | '^' | '`' | '\\' => escaped(c, out),
            _ => out.push(c),
        }
    }
    out.push('>');
}

fn escaped(c: char, out: &mut String) {
    let _ = write!(out, "\\u{:04X}", u32::from(c));
}

#[cfg(test)]
mod tests {
    use oxrdf::{BlankNode, GraphName, Literal, NamedNode, Quad, Term, Triple};

    use super::*;

    fn line(quad: &Quad) -> String {
        let mut out = String::new();
        write_canonical_quad(quad, &mut out);
        out
    }

    fn with_object(object: impl Into<Term>) -> Quad {
        let node = NamedNode::new_unchecked("urn:x");
        Quad::new(node.clone(), node, object, GraphName::DefaultGraph)
    }

    #[test]
    fn each_character_has_one_spelling() {
        let text = "\0\u{7}\u{8}\t\n\u{B}\u{C}\r\u{E}\u{1F} \"'\\\u{7F}\u{80}é\u{FFFD}\u{FFFE}\u{FFFF}\u{1F600}";
        assert_eq!(
            line(&with_object(Literal::from(text))),
            "<urn:x> <urn:x> \"\\u0000\\u0007\\b\\t\\n\\u000B\\f\\r\\u000E\\u001F \\\"'\\\\\\u007F\u{80}é\u{FFFD}\\uFFFE\\uFFFF\u{1F600}\" .\n"
        );
    }

    #[test]
    fn literals_name_only_what_they_need_to() {
        let string = oxrdf::vocab::xsd::STRING;
        for (literal, printed) in [
            (Literal::new_typed_unchecked("a", string), "\"a\""),
            (
                Literal::new_typed_unchecked("1", NamedNode::new_unchecked("urn:d")),
                "\"1\"^^<urn:d>",
            ),
            (
                Literal::new_language_tagged_unchecked("a", "En-GB"),
                "\"a\"@en-gb",
            ),
            (
                Literal::new_directional_language_tagged_unchecked(
                    "a",
                    "EN",
                    oxrdf::BaseDirection::Rtl,
                ),
                "\"a\"@en--rtl",
            ),
        ] {
            assert_eq!(
                line(&with_object(literal)),
                format!("<urn:x> <urn:x> {printed} .\n")
            );
        }
    }

    #[test]
    fn an_unchecked_iri_cannot_end_its_line() {
        let iri = NamedNode::new_unchecked("urn:a> <urn:p> <urn:b> .\n<urn:c");
        let printed = line(&with_object(iri));
        assert_eq!(printed.lines().count(), 1);
        assert_eq!(
            printed,
            "<urn:x> <urn:x> <urn:a\\u003E\\u0020\\u003Curn:p\\u003E\\u0020\\u003Curn:b\\u003E\\u0020.\\u000A\\u003Curn:c> .\n"
        );
    }

    #[test]
    fn it_prints_what_oxrdf_prints_for_valid_terms() {
        let blank = BlankNode::new_unchecked("b");
        let node = NamedNode::new_unchecked("http://example.com/é?q=%20#f");
        let inner = Triple::new(blank.clone(), node.clone(), Literal::from(1.5));
        let outer = Triple::new(node.clone(), node.clone(), Term::from(inner));
        for quad in [
            with_object(outer),
            Quad::new(blank.clone(), node.clone(), blank.clone(), blank),
            Quad::new(node.clone(), node.clone(), Literal::from(true), node),
        ] {
            assert_eq!(line(&quad), format!("{quad} .\n"));
        }
    }
}
