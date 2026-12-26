use std::fmt::Write;

use oxrdf::{GraphNameRef, LiteralRef, QuadRef, TermRef};

pub fn write_canonical_quad(quad: QuadRef<'_>, out: &mut String) {
    let graph = match quad.graph_name {
        GraphNameRef::DefaultGraph => None,
        GraphNameRef::NamedNode(node) => Some(node.into()),
        GraphNameRef::BlankNode(node) => Some(node.into()),
    };
    let triple = [quad.subject.into(), quad.predicate.into(), quad.object];
    for term in triple.into_iter().chain(graph) {
        write_canonical_term(term, out);
        out.push(' ');
    }
    out.push_str(".\n");
}

/// Writes a term as it stands in a canonical line. A blank node keeps its label.
pub fn write_canonical_term(term: TermRef<'_>, out: &mut String) {
    match term {
        TermRef::NamedNode(node) => write_canonical_iri([node.as_str()], out),
        TermRef::BlankNode(node) => {
            out.push_str("_:");
            out.push_str(node.as_str());
        },
        TermRef::Literal(value) => literal(value, out),
        TermRef::Triple(triple) => {
            out.push_str("<<( ");
            let (subject, predicate) = (triple.subject.as_ref(), triple.predicate.as_ref());
            for term in [subject.into(), predicate.into(), triple.object.as_ref()] {
                write_canonical_term(term, out);
                out.push(' ');
            }
            out.push_str(")>>");
        },
    }
}

fn literal(value: LiteralRef<'_>, out: &mut String) {
    out.push('"');
    for c in value.value().chars() {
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
    if let Some(language) = value.language() {
        out.push('@');
        out.extend(language.chars().map(|c| c.to_ascii_lowercase()));
        if let Some(direction) = value.direction() {
            let _ = write!(out, "--{direction}");
        }
    } else if value.datatype() != oxrdf::vocab::xsd::STRING {
        out.push_str("^^");
        write_canonical_iri([value.datatype().as_str()], out);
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
        write_canonical_quad(quad.as_ref(), &mut out);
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
            line(&with_object(Literal::new_simple_literal(text))),
            "<urn:x> <urn:x> \"\\u0000\\u0007\\b\\t\\n\\u000B\\f\\r\\u000E\\u001F \\\"'\\\\\\u007F\u{80}é\u{FFFD}\\uFFFE\\uFFFF\u{1F600}\" .\n"
        );
    }

    #[test]
    fn literals_name_only_what_they_need_to() {
        let string = NamedNode::from(oxrdf::vocab::xsd::STRING);
        for (literal, printed) in [
            (Literal::new_typed_literal("a", string), "\"a\""),
            (
                Literal::new_typed_literal("1", NamedNode::new_unchecked("urn:d")),
                "\"1\"^^<urn:d>",
            ),
            (
                Literal::new_language_tagged_literal_unchecked("a", "En-GB"),
                "\"a\"@en-gb",
            ),
            (
                Literal::new_directional_language_tagged_literal_unchecked(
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
