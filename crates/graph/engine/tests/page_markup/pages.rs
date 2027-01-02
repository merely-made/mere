use mere::ContextCache;
use mere::acquire::markup::{ReadOptions, read, vocabulary_expansion};
use mere::acquire::page_claims::{
    ClaimIssue, KeptPageClaims, Limits, PageClaimBlock, PageClaims, Syntax,
};
use oxrdf::{GraphName, Literal, NamedNode, Quad, Term};
use oxttl::TurtleParser;

use crate::tree::Tree;

const PAGE: &str = "https://example.test/notes/";

fn claims(source: &str) -> PageClaims {
    let options = ReadOptions::default();
    read(&Tree::html(source), PAGE, &ContextCache::new(), &options)
}

#[test]
fn one_page_states_things_in_three_syntaxes() {
    let source = r#"<!DOCTYPE html>
        <html prefix="ex: https://example.test/terms#">
        <script type="application/ld+json">
            {"@id": "", "https://example.test/terms#script": "in JSON-LD"}
        </script>
        <p property="ex:attribute">in RDFa</p>
        <div itemscope itemid="" itemtype="https://example.test/terms#Note">
            <b itemprop="item">in microdata</b>
        </div>"#;
    let tree = Tree::html(source);
    let claims = claims(source);
    assert!(claims.diagnostics.is_empty(), "{:?}", claims.diagnostics);
    let made: Vec<_> = claims
        .blocks
        .iter()
        .map(|block| (block.syntax, block.order))
        .collect();
    assert_eq!(
        made,
        [
            (Syntax::JsonLd, tree.order_of("script")),
            (Syntax::Rdfa, tree.order_of("p")),
            (Syntax::Microdata, tree.order_of("div")),
            (Syntax::Microdata, tree.order_of("b")),
        ]
    );

    let source = NamedNode::new_unchecked("urn:capture:1");
    let kept = KeptPageClaims::new(source.clone(), &claims);
    let restored = KeptPageClaims::from_facet(source, &kept.facet_value()).unwrap();
    assert_eq!(restored, kept);
    assert_eq!(kept.dataset().quads(mere::dataset::View::Live).count(), 4);
    let page = Term::from(NamedNode::new_unchecked(PAGE));
    for (term, syntax) in [
        ("script", Syntax::JsonLd),
        ("attribute", Syntax::Rdfa),
        ("item", Syntax::Microdata),
    ] {
        let term = NamedNode::new_unchecked(format!("https://example.test/terms#{term}"));
        let evidence = kept.evidence_for(&page, Some(&term));
        assert_eq!(evidence.len(), 1);
        assert_eq!(evidence[0].syntax, syntax);
    }
}

#[test]
fn a_page_that_states_too_much_is_refused_whole() {
    let source = "<p property='https://example.test/a'>one</p>".repeat(3);
    let options = ReadOptions {
        limits: Limits {
            statements: 2,
            ..Limits::default()
        },
        ..ReadOptions::default()
    };
    let contexts = ContextCache::new();
    let refused = read(&Tree::html(&source), PAGE, &contexts, &options);
    assert!(refused.blocks.is_empty());
    assert_eq!(refused.diagnostics.len(), 1);
    assert_eq!(refused.diagnostics[0].syntax, Syntax::Rdfa);
    let options = ReadOptions {
        limits: Limits {
            text: 100,
            ..Limits::default()
        },
        ..options
    };
    let refused = read(&Tree::html(&source), PAGE, &contexts, &options);
    assert!(refused.blocks.is_empty());
}

#[test]
fn a_page_names_its_language() {
    let source = r#"<meta http-equiv="Content-Language" content="nl">
        <p property="https://example.test/a">een</p>
        <p property="https://example.test/b" lang="">?</p>"#;
    let objects: Vec<_> = claims(source)
        .blocks
        .into_iter()
        .flat_map(|block| block.quads)
        .map(|quad| quad.object)
        .collect();
    let dutch = Literal::new_language_tagged("een", "nl").unwrap();
    assert_eq!(
        objects,
        [
            oxrdf::Term::from(dutch),
            oxrdf::Term::from(Literal::from("?"))
        ]
    );
}

#[test]
fn deep_pages_are_read_without_recursion() {
    let depth = 200_000;
    let source = format!(
        "{}<b property='https://example.test/a'>here</b>",
        "<x-y>".repeat(depth)
    );
    let claims = claims(&source);
    assert_eq!(claims.blocks.len(), 1);
    assert!(claims.blocks[0].order > depth as u64);
}

#[test]
fn a_list_belongs_to_the_thing_that_its_items_are_about() {
    let claims = claims(
        "<div prefix='ex: https://example.test/terms#' about='#river' rel='ex:map' resource='#map'>
            <p rel='ex:places' inlist resource='#spring'></p>
            <p rel='ex:places' inlist resource='#mouth'></p>
        </div>",
    );
    let quads: Vec<_> = claims.blocks.iter().flat_map(|b| &b.quads).collect();
    let places: Vec<_> = quads
        .iter()
        .filter(|quad| quad.predicate.as_str() == "https://example.test/terms#places")
        .map(|quad| quad.subject.to_string())
        .collect();
    assert_eq!(places, [format!("<{PAGE}#map>")]);
    assert_eq!(quads.len(), 6);
}

#[test]
fn a_vocabulary_adds_the_wider_properties_and_types() {
    let claims = claims(
        "<p vocab='https://example.test/terms#' about='#tom' typeof='Cat'>
            <b property='name'>Tom</b>
        </p>",
    );
    let vocabulary = "
        @prefix : <https://example.test/terms#> .
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
        :Cat rdfs:subClassOf :Animal, [ a owl:Restriction ] .
        :Beast owl:equivalentClass :Animal ; rdfs:subClassOf :Cat .
        :name rdfs:subPropertyOf rdfs:label .";
    let vocabulary: Vec<Quad> = TurtleParser::new()
        .for_slice(vocabulary)
        .map(|triple| triple.unwrap().in_graph(GraphName::DefaultGraph))
        .collect();
    let expand = |limits| vocabulary_expansion(&claims, vocabulary.clone(), limits);
    let added = expand(Limits::default()).unwrap();
    let orders = |blocks: &[PageClaimBlock]| blocks.iter().map(|b| b.order).collect::<Vec<_>>();
    assert_eq!(orders(&added), orders(&claims.blocks));
    let stated: Vec<_> = added
        .iter()
        .flat_map(|block| &block.quads)
        .map(|quad| (quad.predicate.as_str(), quad.object.to_string()))
        .collect();
    let kind = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
    let term = |name: &str| format!("<https://example.test/terms#{name}>");
    let label = "http://www.w3.org/2000/01/rdf-schema#label";
    assert_eq!(
        stated,
        [
            (kind, term("Animal")),
            (kind, term("Beast")),
            (label, "\"Tom\"".to_owned())
        ]
    );
    let few = Limits {
        statements: 2,
        ..Limits::default()
    };
    assert!(expand(few).is_none());
}

#[test]
fn a_language_string_without_a_language_does_no_harm() {
    let language_string = "http://www.w3.org/1999/02/22-rdf-syntax-ns#langString";
    let claims = claims(&format!(
        r#"<!DOCTYPE html>
        <script type="application/ld+json">
            {{"@id": "", "https://a.test/#right": "text", "https://a.test/#wrong":
                {{"@value": "text", "@type": "{language_string}"}}}}
        </script>
        <p property="https://a.test/#rdfa" datatype="{language_string}">text</p>"#
    ));
    let source = NamedNode::new_unchecked("urn:capture:1");
    let kept = KeptPageClaims::new(source.clone(), &claims);
    let restored = KeptPageClaims::from_facet(source, &kept.facet_value()).unwrap();
    assert_eq!(restored, kept);
    let blocks = claims.blocks.iter().flat_map(|block| &block.quads);
    let found: Vec<_> = blocks
        .map(|quad| (quad.predicate.as_str(), quad.object.clone()))
        .collect();
    let text = Term::from(Literal::from("text"));
    assert_eq!(
        found,
        [
            ("https://a.test/#right", text.clone()),
            ("https://a.test/#rdfa", text)
        ]
    );
}

#[test]
fn claims_kept_before_there_were_syntaxes_are_json_ld() {
    let stored = serde_json::json!({
        "blocks": [{"order": 3, "nquads": "<https://a.test/> <https://b.test/> \"c\" .\n"}],
        "diagnostics": [{"order": 5, "message": "Not JSON."}],
    });
    let source = NamedNode::new_unchecked("urn:capture:1");
    let kept = KeptPageClaims::from_facet(source, &stored).unwrap();
    assert_eq!(kept.claims.blocks[0].syntax, Syntax::JsonLd);
    assert_eq!(kept.claims.diagnostics[0].issue, ClaimIssue::Error);
    assert_eq!(kept.facet_value(), stored);
}
