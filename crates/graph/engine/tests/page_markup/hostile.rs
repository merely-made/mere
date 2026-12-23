//! Small pages that ask for much. A host reads pages that it does not trust.

use mere::ContextCache;
use mere::acquire::markup::{ReadOptions, read};
use mere::acquire::page_claims::{Limits, Syntax};

use crate::tree::Tree;

type Page = fn(usize) -> String;

const PAGES: [(&str, Syntax, Page); 11] = [
    ("a long base", Syntax::Rdfa, |size| {
        let about = "<x-y about='x'>".repeat(size);
        format!("<base href='{}'>{about}{PROPERTY}", long(size))
    }),
    ("a long prefix", Syntax::Rdfa, |size| {
        let about = "<x-y about='[a:x]'>".repeat(size);
        format!("<x-y prefix='a: {}'>{about}{PROPERTY}", long(size))
    }),
    ("a long vocabulary", Syntax::Rdfa, |size| {
        let typed = "<x-y typeof='x'>".repeat(size);
        format!("<x-y vocab='{}'>{typed}", long(size))
    }),
    ("names that cannot be addresses", Syntax::Rdfa, |size| {
        let names = "a:| ".repeat(size);
        format!(
            "<x-y prefix='a: {}' typeof='{names}'>{PROPERTY}",
            long(size)
        )
    }),
    ("many links to many things", Syntax::Rdfa, |size| {
        let things = "<i about='x'></i>".repeat(size);
        format!("<x-y rel='{}'>{things}", names(size))
    }),
    ("many lists of many things", Syntax::Rdfa, |size| {
        let things = "<i about='x'></i>".repeat(size);
        format!("<x-y rel='{}' inlist>{things}", names(size))
    }),
    ("many copies of a long pattern", Syntax::Rdfa, |size| {
        let copies = (0..size)
            .map(|n| format!("<x-y about='#{n}'><link property='rdfa:copy' href='#p'></x-y>"));
        format!(
            "<x-y about='#p' typeof='rdfa:Pattern'><i property='{}'>x</i></x-y>{}",
            names(size),
            copies.collect::<String>()
        )
    }),
    (
        "many XML literals with many prefixes",
        Syntax::Rdfa,
        |size| {
            let prefixes = (0..size).map(|n| format!("a{n}: https://example.test/ "));
            let literal = "<p property='rdfs:comment' datatype='rdf:XMLLiteral'><i></i></p>";
            format!(
                "<x-y prefix='{}'>{}",
                prefixes.collect::<String>(),
                literal.repeat(size)
            )
        },
    ),
    (
        "many references to many properties",
        Syntax::Microdata,
        |size| {
            let references = "all ".repeat(size * 50);
            let properties = "<i itemprop='a'>x</i>".repeat(size);
            format!("<x-y itemscope itemref='{references}'></x-y><p id='all'>{properties}")
        },
    ),
    (
        "many items with the same properties",
        Syntax::Microdata,
        |size| {
            let items = "<x-y itemscope itemref='all'></x-y>".repeat(size);
            let properties = "<i itemprop='a'>x</i>".repeat(size);
            format!("{items}<p id='all'>{properties}")
        },
    ),
    ("many items of a long type", Syntax::Microdata, |size| {
        let items = "<i itemprop='a' itemscope></i>".repeat(size);
        format!("<x-y itemscope itemtype='{}'>{items}", long(size))
    }),
];

const PROPERTY: &str = "<i property='rdfs:label'>x</i>";

fn long(size: usize) -> String {
    format!("https://example.test/{}/", "a".repeat(size * 50))
}

fn names(size: usize) -> String {
    let names = (0..size).map(|n| format!("https://example.test/{n} "));
    names.collect()
}

#[test]
fn a_small_page_cannot_ask_for_much() {
    let options = ReadOptions {
        limits: Limits {
            statements: 20_000,
            text: 4 * 1024 * 1024,
            work: 16 * 1024 * 1024,
        },
        ..ReadOptions::default()
    };
    for (name, syntax, page) in PAGES {
        let read = |size| {
            let tree = Tree::html(&page(size));
            read(
                &tree,
                "https://example.test/",
                &ContextCache::new(),
                &options,
            )
        };
        let little = read(10);
        assert!(little.diagnostics.is_empty(), "{name}");
        assert!(!little.blocks.is_empty(), "{name}");
        let much = read(2_000);
        assert!(much.blocks.is_empty(), "{name}");
        assert_eq!(much.diagnostics.len(), 1, "{name}");
        assert_eq!(much.diagnostics[0].syntax, syntax, "{name}");
    }
}

#[test]
fn nested_properties_do_not_reread_their_text() {
    let depth = 100_000;
    let source = "<x-y property='rdfs:label'>".repeat(depth) + "x";
    let options = ReadOptions::default();
    let claims = read(
        &Tree::html(&source),
        "https://example.test/",
        &ContextCache::new(),
        &options,
    );
    assert_eq!(claims.blocks.len(), depth);
}
