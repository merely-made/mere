//! RDF/XML in pieces.

use oxrdfxml::RdfXmlParser;

use super::*;

mod made_up;

fn parser() -> RdfXmlParser {
    let parser = RdfXmlParser::new().with_base_iri(BASE);
    parser.expect("it is an IRI")
}

fn elements(text: &[u8], part: usize) -> Pieces<&[u8]> {
    Pieces::of_elements(text, parser(), part)
}

fn whole(text: &[u8]) -> Said {
    let triples = parser().for_reader(text);
    let quads = triples.map(|triple| triple.map(in_default_graph));
    said(load_statements(quads, &Watch::new(LoadOptions::default())))
}

const RDF: &str =
    "xmlns:r='http://www.w3.org/1999/02/22-rdf-syntax-ns#' xmlns='http://d.example/' xmlns:d='x:'";

#[test]
fn a_text_is_cut_after_each_outermost_element() {
    let before =
        "<?xml version='1.0'?><!DOCTYPE a [<!ENTITY e '>'><!-- ]> -->]> <!-- <a/> --> <?x <a/>?>";
    let shown = format!(
        "\u{FEFF}{before}<r:RDF {RDF} xml:base='e/'>\r\n<a/>¦ <a r:about='f' d:b='/>'></a >¦<!-- <a/> -->\n<a><b>&e;</b><b><a/></b><b/></a>¦\
         <?y </a>?><r:Description d:c=\">'\" r:nodeID='ID'><b><![CDATA[</a><]]></b></r:Description>¦ </r:RDF\n> <!-- <a> -->"
    );
    let text = shown.replace('¦', "");
    assert_eq!(cut(elements(text.as_bytes(), 1), true), shown);
    for part in 2..text.len() {
        cut(elements(text.as_bytes(), part), true);
        assert_eq!(
            in_pieces(elements(text.as_bytes(), part)),
            whole(text.as_bytes())
        );
    }
}

#[test]
fn some_texts_can_not_be_cut_to_their_end() {
    let long = "a".repeat(3_000);
    for shown in [
        // These have other things in them, or are longer
        format!("…<r:Description {RDF}><a/><b/></r:Description>"),
        format!("…<RDF {RDF}><a/><b/></RDF>"),
        format!("…<r:RDF {RDF} r:ID='a'><a/><b/></r:RDF>"),
        format!(
            "…<r:RDF {RDF} xmlns:b='x:{}'><a/><b/></r:RDF>",
            &long[..700]
        ),
        format!("<r:RDF {RDF}><a/>¦…<a><b>{long}</b></a><a/></r:RDF>"),
        // This isn't XML, and the reader takes it
        format!("<r:RDF {RDF}><a/>¦…</r:RDF><r:RDF {RDF}><a/></r:RDF>"),
        format!("<r:RDF {RDF}><a/>¦…<?xml version='1.1'?><a/></r:RDF>"),
        format!("<r:RDF {RDF}><a/>¦…<!DOCTYPE a [<!ENTITY e 'e'>]><a/></r:RDF>"),
    ] {
        let text = shown.replace(['¦', '…'], "");
        let expected = shown.split_inclusive('…').next();
        assert_eq!(Some(&*cut(elements(text.as_bytes(), 1), false)), expected);
        for part in 1..text.len().min(900) {
            assert_eq!(
                in_pieces(elements(text.as_bytes(), part)),
                whole(text.as_bytes()),
                "{text}"
            );
        }
    }
}

#[test]
fn a_mistake_is_told_as_one_core_tells_it() {
    for text in [
        "<a/><b></a><a/></r:RDF>",
        "<a/></a><a/></r:RDF>",
        "<a/>text<a/></r:RDF>",
        "<a/><a d:b='c' d:b='d'/><a/></r:RDF>",
        "<a/><a><b>&none;</b></a><a/></r:RDF>",
        "<a/><a><b>& c</b></a><a/></r:RDF>",
        "<a/><a><b/></a><a r:about='x y'/><a/></r:RDF>",
        "<a/><a><!-- -- > </a><a/></r:RDF>",
        "<a/><a/><a",
        "<a/><a/>",
        "<a/><a/></r:RDF",
        "<a/><a r:ID='b'/><a/><a r:ID='b'/></r:RDF>",
        "<a r:ID='b'><b r:ID='c'/><b r:ID='d'>e</b></a><a/><a><b r:ID='d'>e</b></a></r:RDF>",
        "<a xml:base='//c/d' r:ID='b'/><a/><a r:ID='b'/><a/><a xml:base='http://c/d' r:ID='b'/></r:RDF>",
        "<a r:ID='b'/><a/><a r:ID='c'/><!DOCTYPE a [<!ENTITY e 'b'>]><a/><a/><a r:ID='&e;'/></r:RDF>",
        "<a/></r:RDF><b/><b r:about='x y'/>",
        "<a/></r:RDF>text",
    ] {
        let text = format!("<r:RDF {RDF}>{text}");
        let expected = whole(text.as_bytes());
        assert!(expected.is_err(), "{text}");
        for part in 1..=text.len() {
            assert_eq!(
                in_pieces(elements(text.as_bytes(), part)),
                expected,
                "{text}"
            );
        }
    }
}

#[test]
fn pieces_say_what_the_whole_text_does() {
    compare(made_up::text, whole, elements);
}
