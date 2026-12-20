use std::sync::LazyLock;

use eidetic::pack::{OWL_EQUIVALENT_PROPERTY, PackHeader, RDFS_SUB_PROPERTY_OF, Triple};
use oxrdf::{GraphName, NamedNode, Quad};

use super::core::{self, ids};
use super::intern::TermId;

pub const GRAPH_VOCABULARY: &str = "https://mere.computer/ns/graph#vocabulary";

pub const ALIGNMENT_PACK_ID: &str = "https://mere.computer/packs/alignment";

pub static ALIGNMENT_PACK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/alignment_pack.cbor"));

static TRIPLES: LazyLock<Vec<Triple>> =
    LazyLock::new(|| triples_of(ALIGNMENT_PACK).expect("the embedded alignment pack reads"));

fn triples_of(canonical: &[u8]) -> Result<Vec<Triple>, String> {
    let header = PackHeader::from_canonical(canonical).map_err(|e| e.to_string())?;
    let body = header.vocabulary().map_err(|e| e.to_string())?;
    Ok(body.and_then(|v| v.triples).unwrap_or_default())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alignment {
    Exact(&'static str),
    Approximate(&'static str),
    MereOnly,
}

pub fn alignment(predicate: TermId) -> Option<Alignment> {
    alignment_in(&TRIPLES, predicate)
}

fn alignment_in(triples: &'static [Triple], predicate: TermId) -> Option<Alignment> {
    let terms = core::terms();
    if terms.family_of(predicate) != Some(ids::FAMILY_SEMANTIC) {
        return None;
    }
    let iri = terms.iri(predicate)?;
    Some(
        triples
            .iter()
            .find(|t| t.subject == iri)
            .map_or(Alignment::MereOnly, |t| match t.predicate.as_str() {
                OWL_EQUIVALENT_PROPERTY => Alignment::Exact(&t.object),
                _ => Alignment::Approximate(&t.object),
            }),
    )
}

pub fn vocabulary_alignment_quads() -> Vec<Quad> {
    quads_in(&TRIPLES)
}

fn quads_in(triples: &'static [Triple]) -> Vec<Quad> {
    let Ok(graph) = NamedNode::new(GRAPH_VOCABULARY) else {
        return Vec::new();
    };
    let graph = GraphName::from(graph);
    let mut quads = Vec::new();
    for (_, id) in ids::TERMS {
        let (alignment_predicate, standard) = match alignment_in(triples, id) {
            Some(Alignment::Exact(iri)) => (OWL_EQUIVALENT_PROPERTY, iri),
            Some(Alignment::Approximate(iri)) => (RDFS_SUB_PROPERTY_OF, iri),
            Some(Alignment::MereOnly) | None => continue,
        };
        if let (Ok(subject), Ok(predicate), Ok(object)) = (
            NamedNode::new(core::iri(id)),
            NamedNode::new(alignment_predicate),
            NamedNode::new(standard),
        ) {
            quads.push(Quad::new(subject, predicate, object, graph.clone()));
        }
    }
    quads
}

pub fn is_vocabulary_quad(quad: &Quad) -> bool {
    matches!(&quad.graph_name, GraphName::NamedNode(g) if g.as_str() == GRAPH_VOCABULARY)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn semantic_predicates() -> impl Iterator<Item = TermId> {
        ids::TERMS
            .into_iter()
            .map(|(_, id)| id)
            .filter(|id| core::terms().family_of(*id) == Some(ids::FAMILY_SEMANTIC))
    }

    #[test]
    fn every_core_semantic_predicate_is_categorized_and_maps_to_a_valid_iri() {
        assert_eq!(semantic_predicates().count(), 17);
        for id in semantic_predicates() {
            match alignment(id) {
                Some(Alignment::Exact(iri) | Alignment::Approximate(iri)) => {
                    assert!(NamedNode::new(iri).is_ok(), "{id:?} maps to a valid IRI");
                },
                Some(Alignment::MereOnly) => {},
                None => panic!("{} is not categorized", core::iri(id)),
            }
        }
        assert_eq!(alignment(ids::REL_CONTAINMENT_USER_FOLDER), None);
    }

    #[test]
    fn alignment_quads_use_the_right_predicate_per_category() {
        let quads = vocabulary_alignment_quads();
        let quad_of = |id: TermId| {
            let subject = format!("<{}>", core::iri(id));
            quads.iter().find(move |q| q.subject.to_string() == subject)
        };
        let cites_quad = quad_of(ids::REL_CITES).expect("cites has an alignment quad");
        assert_eq!(cites_quad.predicate.as_str(), OWL_EQUIVALENT_PROPERTY);
        assert_eq!(
            cites_quad.object.to_string(),
            "<http://purl.org/spar/cito/cites>"
        );
        assert!(
            is_vocabulary_quad(cites_quad),
            "alignment lives in the vocab graph"
        );
        for (id, iri) in [
            (ids::REL_SUPPORTS, "<http://purl.org/spar/cito/supports>"),
            (ids::REL_CONTRADICTS, "<http://purl.org/spar/cito/disputes>"),
            (ids::REL_ELABORATES, "<http://purl.org/spar/cito/extends>"),
            (ids::REL_HYPERLINK, "<http://purl.org/spar/cito/linksTo>"),
        ] {
            let quad = quad_of(id).unwrap_or_else(|| panic!("{id:?} has an alignment quad"));
            assert_eq!(quad.predicate.as_str(), OWL_EQUIVALENT_PROPERTY);
            assert_eq!(quad.object.to_string(), iri);
        }
        let summarizes = quad_of(ids::REL_SUMMARIZES).expect("summarizes is aligned");
        assert_eq!(summarizes.predicate.as_str(), RDFS_SUB_PROPERTY_OF);
        assert!(quad_of(ids::REL_BLOCKS).is_none(), "Blocks is Mere-only");
        assert_eq!(quads.len(), 10);
    }

    #[test]
    fn the_exported_alignment_quads_are_pinned() {
        const REL: &str = "https://mere.computer/ns/rel#";
        const CITO: &str = "http://purl.org/spar/cito/";
        let expected = [
            ("cites", OWL_EQUIVALENT_PROPERTY, format!("{CITO}cites")),
            (
                "quotes",
                OWL_EQUIVALENT_PROPERTY,
                format!("{CITO}includesQuotationFrom"),
            ),
            (
                "supports",
                OWL_EQUIVALENT_PROPERTY,
                format!("{CITO}supports"),
            ),
            (
                "contradicts",
                OWL_EQUIVALENT_PROPERTY,
                format!("{CITO}disputes"),
            ),
            (
                "elaborates",
                OWL_EQUIVALENT_PROPERTY,
                format!("{CITO}extends"),
            ),
            (
                "hyperlink",
                OWL_EQUIVALENT_PROPERTY,
                format!("{CITO}linksTo"),
            ),
            (
                "same-entity-as",
                OWL_EQUIVALENT_PROPERTY,
                "http://www.w3.org/2002/07/owl#sameAs".to_string(),
            ),
            ("summarizes", RDFS_SUB_PROPERTY_OF, format!("{CITO}cites")),
            ("questions", RDFS_SUB_PROPERTY_OF, format!("{CITO}cites")),
            (
                "depends-on",
                RDFS_SUB_PROPERTY_OF,
                "http://purl.org/dc/terms/requires".to_string(),
            ),
        ];
        let mut want: Vec<String> = expected
            .iter()
            .map(|(local, p, o)| format!("<{REL}{local}> <{p}> <{o}> <{GRAPH_VOCABULARY}> ."))
            .collect();
        want.sort();
        let mut got: Vec<String> = vocabulary_alignment_quads()
            .iter()
            .map(|q| format!("{q} ."))
            .collect();
        got.sort();
        assert_eq!(got, want);
    }

    #[test]
    fn dropping_a_triple_changes_the_exported_quads() {
        let text = include_str!("alignment/pack.toml").replace("\r\n", "\n");
        let hyperlink = "[[vocabulary.triples]]\nsubject = \"rel:hyperlink\"\npredicate = \"owl:equivalentProperty\"\nobject = \"cito:linksTo\"\n";
        assert_eq!(text.matches(hyperlink).count(), 1);
        let compile = |text: &str| {
            let (_, bytes) = eidetic::pack::compile_authored(text).unwrap();
            let triples: &'static [Triple] =
                Box::leak(triples_of(&bytes).unwrap().into_boxed_slice());
            quads_in(triples)
        };
        assert_eq!(
            compile(&text),
            vocabulary_alignment_quads(),
            "control: the pack as embedded"
        );
        let dropped = compile(&text.replace(hyperlink, ""));
        assert_eq!(dropped.len(), 9);
        assert_ne!(dropped, vocabulary_alignment_quads());
        assert!(
            !dropped
                .iter()
                .any(|q| q.subject.to_string() == format!("<{}>", core::iri(ids::REL_HYPERLINK)))
        );
    }

    #[test]
    fn every_triple_is_about_a_core_semantic_predicate() {
        let terms = core::terms();
        for t in TRIPLES.iter() {
            let id = terms
                .id(&t.subject)
                .unwrap_or_else(|| panic!("{} is not core", t.subject));
            assert_eq!(
                terms.family_of(id),
                Some(ids::FAMILY_SEMANTIC),
                "{}",
                t.subject
            );
        }
        assert_eq!(TRIPLES.len(), 10);
    }

    #[test]
    fn alignment_is_deterministic() {
        assert_eq!(vocabulary_alignment_quads(), vocabulary_alignment_quads());
    }
}
