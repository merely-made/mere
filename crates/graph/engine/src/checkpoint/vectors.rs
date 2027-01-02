//! Fixed encodings of kept context. A change here breaks every retained version.
use super::*;
use oxrdf::{BaseDirection, Literal, Triple};

const CONTEXT: &str = include_str!("vectors/context-v1.hex");
const QUADS: &str = include_str!("vectors/context-v1.nq");
const EMPTY: &str = include_str!("vectors/empty-v1.hex");

fn iri(text: &str) -> NamedNode {
    NamedNode::new_unchecked(text.to_owned())
}

fn scope() -> Scope {
    Scope {
        domain: "personal".into(),
        revision: "session/1/digest".into(),
        selection: "file:///note.md".into(),
        history: false,
        vocabularies: BTreeSet::from(["urn:vocabulary:1".into()]),
    }
}

/// Every term kind, both graph name kinds, an empty graph and an attributed statement.
fn sample() -> Context {
    let blank = BlankNode::new_unchecked("b0");
    let named = GraphName::NamedNode(iri("urn:ctx"));
    let held = Triple::new(iri("urn:doc"), iri("urn:cites"), iri("urn:peer"));
    let nested = Triple::new(blank.clone(), iri("urn:sees"), held.clone());
    let quad =
        |s: NamedOrBlankNode, p: &str, o: Term, g: &GraphName| Quad::new(s, iri(p), o, g.clone());
    let statement: NamedOrBlankNode = iri("urn:mere:statement:a").into();
    let doc: NamedOrBlankNode = iri("urn:doc").into();
    let inner = GraphName::BlankNode(blank.clone());
    let rows = [
        quad(doc.clone(), "urn:cites", iri("urn:peer").into(), &named),
        quad(statement.clone(), RDF_REIFIES, held.into(), &named),
        quad(
            statement,
            PROV_WAS_ATTRIBUTED_TO,
            iri("urn:alice").into(),
            &named,
        ),
        quad(
            doc.clone(),
            "urn:claims",
            nested.into(),
            &GraphName::DefaultGraph,
        ),
        quad(
            doc.clone(),
            "urn:count",
            Literal::new_typed_unchecked("01", iri("http://www.w3.org/2001/XMLSchema#integer"))
                .into(),
            &GraphName::DefaultGraph,
        ),
        quad(
            doc.clone(),
            "urn:title",
            Literal::new_directional_language_tagged("été", "fr", BaseDirection::Ltr)
                .unwrap()
                .into(),
            &inner,
        ),
        quad(
            doc,
            "urn:title",
            Literal::new_language_tagged("summer", "en").unwrap().into(),
            &inner,
        ),
    ];
    Context::new(scope(), [GraphName::NamedNode(iri("urn:empty"))], rows).unwrap()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn bytes(hex: &str) -> Vec<u8> {
    let hex = hex.trim();
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn version_one_contexts_keep_their_exact_bytes() {
    let empty = Context::new(scope(), [], []).unwrap();
    for (context, vector) in [(sample(), CONTEXT), (empty, EMPTY)] {
        assert_eq!(hex(&context.encode().unwrap()), vector.trim());
        assert_eq!(Context::decode(&bytes(vector)).unwrap(), context);
    }
    let rows: Vec<_> = sample().quads().iter().map(|q| format!("{q} .")).collect();
    assert_eq!(rows, QUADS.lines().collect::<Vec<_>>());
}

#[test]
fn damaged_or_foreign_context_bytes_are_refused() {
    let good = bytes(CONTEXT);
    for end in 0..good.len() {
        assert!(Context::decode(&good[..end]).is_err(), "truncated at {end}");
    }
    let mut trailing = good.clone();
    trailing.push(0);
    assert!(Context::decode(&trailing).is_err());
    let marker = b"gversion\x01";
    let at = good
        .windows(marker.len())
        .position(|w| w == marker)
        .unwrap();
    let mut later = good;
    later[at + marker.len() - 1] = 2;
    assert!(Context::decode(&later).unwrap_err().contains("unsupported"));
}
