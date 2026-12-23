//! Rules of the specifications that no W3C test covers.
use mere::ContextCache;
use mere::acquire::markup::{ReadOptions, read};
use oxrdf::{Dataset, GraphName};
use oxttl::TurtleParser;

use crate::{canonical, tree::Tree};

const PAGE: &str = "https://example.test/";

/// Each with a page and what it states.
const RULES: [(&str, &str, &str); 11] = [
    (
        "The root element is about its own resource first, and then the page.",
        "<html resource='#a' typeof='ex:T'><p property='ex:p'>x",
        "<#a> a ex:T ; ex:p 'x' .",
    ),
    (
        "The head and the body are the other end of the root element's links.",
        "<html rel='ex:p'><p>x",
        "<> ex:p [] .",
    ),
    (
        "A new thing is the value of a property that stands beside a link.",
        "<p rel='ex:p' typeof='ex:T' property='ex:q'>x",
        "<> ex:p _:a ; ex:q _:a . _:a a ex:T .",
    ),
    (
        "The body does not become a new thing for its property.",
        "<body typeof='ex:T' property='ex:p' content='x'>",
        "<> a ex:T ; ex:p 'x' .",
    ),
    (
        "A datatype that is not known counts as an empty one.",
        "<p property='ex:p' datatype='unknown' resource='#a'>x",
        "<#a> ex:p 'x' .",
    ),
    (
        "A `meta` without content has an empty value.",
        "<div itemscope><meta itemprop='ex:p'></div>",
        "[] ex:p '' .",
    ),
    (
        "An item with a reversed property is not one of the page's own.",
        "<p itemscope itemprop-reverse='ex:p' itemtype='https://example.test/T'>x",
        "",
    ),
    (
        "An item is stated when a property leads to it.",
        "<p itemscope><b itemscope itemprop='' itemtype='https://example.test/T'>x",
        "",
    ),
    (
        "Numbers are written as in XML Schema.",
        "<p itemscope>
            <data itemprop='ex:p' value='+5'></data><data itemprop='ex:p' value='5.'></data>
            <data itemprop='ex:p' value='-INF'></data><data itemprop='ex:p' value='1e'></data>",
        "[] ex:p '+5'^^xsd:integer, '5.'^^xsd:double, '-INF'^^xsd:double, '1e' .",
    ),
    (
        "What a vocabulary says of a property holds however its name is written.",
        "<p itemscope itemtype='http://schema.org/Thing'>
            <a itemprop='http://schema.org/additionalType' href='#T'></a>",
        "[] a schema:Thing, <#T> ; schema:additionalType <#T> .",
    ),
    (
        "A thing that two others share has the names of both vocabularies.",
        "<p itemscope itemtype='https://a.test/T' itemref='x'></p>
        <p itemscope itemtype='https://b.test/T' itemref='x'></p>
        <p itemscope itemprop='ex:p' id='x'><b itemprop='name'>x</b></p>",
        "[] a <https://a.test/T> ; ex:p _:x . [] a <https://b.test/T> ; ex:p _:x .
        _:x <https://a.test/name> 'x' ; <https://b.test/name> 'x' .",
    ),
];

#[test]
fn rules_without_a_w3c_test() {
    for (rule, page, graph) in RULES {
        let page = page.replace("ex:", "https://example.test/terms#");
        let (contexts, options) = (ContextCache::new(), ReadOptions::default());
        let claims = read(&Tree::html(&page), PAGE, &contexts, &options);
        let stated = claims.blocks.into_iter().flat_map(|block| block.quads);
        let graph = format!(
            "@prefix ex: <https://example.test/terms#> .
            @prefix schema: <http://schema.org/> .
            @prefix xsd: <http://www.w3.org/2001/XMLSchema#> . {graph}"
        );
        let expected = TurtleParser::new()
            .with_base_iri(PAGE)
            .unwrap()
            .for_slice(&graph)
            .map(|triple| triple.unwrap().in_graph(GraphName::DefaultGraph));
        assert_eq!(
            canonical(stated.collect::<Dataset>()),
            canonical(expected.collect::<Dataset>()),
            "{rule}"
        );
    }
}
