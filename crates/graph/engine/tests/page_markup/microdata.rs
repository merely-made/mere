use std::collections::BTreeMap;

use mere::ContextCache;
use mere::acquire::markup::{ReadOptions, Vocabularies, read};
use mere::acquire::page_claims::Syntax;
use oxrdf::{GraphName, NamedNodeRef, Term};

use crate::tree::Tree;
use crate::{canonical, check, manifest, suite, turtle};

const ROOT: &str = "https://w3c.github.io/microdata-rdf/tests/";

/// An address that test sdo_eg_md_11 expects, although the page's own address makes it `https:`.
const WRONG: NamedNodeRef<'_> =
    NamedNodeRef::new_unchecked("http://w3c.github.io/author/jd_salinger.html");
const RIGHT: NamedNodeRef<'_> =
    NamedNodeRef::new_unchecked("https://w3c.github.io/author/jd_salinger.html");

/// <https://github.com/w3c/microdata-rdf/tree/main/tests>
#[test]
#[ignore = "needs the microdata test suite"]
fn w3c_microdata() {
    let Some(folder) = suite("microdata-rdf") else {
        return;
    };
    let read_file = |path: &str| {
        let path = folder.join(path);
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    };
    let artificial = Vocabularies::from_json(&read_file("tests/test-registry.json")).unwrap();
    let public = Vocabularies::from_json(&read_file("ns/md.json")).unwrap();
    assert_eq!(public, Vocabularies::default());
    let mut results = BTreeMap::<String, Vec<_>>::new();
    for (name, entry) in manifest(&folder.join("tests/manifest.ttl"), ROOT) {
        let address = |property: &str| match entry.get(property)?.as_slice() {
            [Term::NamedNode(address)] => Some(address.as_str()),
            other => panic!("{property}: {other:?}"),
        };
        let page = address("action").unwrap();
        let file = |address: &str| {
            let name = address.strip_prefix(ROOT).expect("a file of the suite");
            format!("tests/{name}")
        };
        let options = ReadOptions {
            syntaxes: vec![Syntax::Microdata],
            vocabularies: if entry.contains_key("registry") {
                public.clone()
            } else {
                artificial.clone()
            },
            ..ReadOptions::default()
        };
        let tree = Tree::html(&read_file(&file(page)));
        let claims = read(&tree, page, &ContextCache::new(), &options);
        let result = if let Some(expected) = address("result") {
            let quads = claims.blocks.into_iter().flat_map(|block| block.quads);
            let actual = canonical(quads.collect());
            let expected = turtle(&folder.join(file(expected)), page)
                .unwrap()
                .into_iter();
            let expected = expected.map(|mut triple| {
                if triple.object == Term::from(WRONG) {
                    triple.object = RIGHT.into();
                }
                triple.in_graph(GraphName::DefaultGraph)
            });
            let expected = canonical(expected.collect());
            if actual == expected && claims.diagnostics.is_empty() {
                Ok(())
            } else {
                let issues = claims.diagnostics;
                Err(format!("{issues:?}\n{actual}\ninstead of\n{expected}\n"))
            }
        } else if claims.diagnostics.is_empty() {
            Err("no error is reported".to_owned())
        } else {
            Ok(())
        };
        let kind = entry["type"].iter().find_map(|kind| match kind {
            Term::NamedNode(kind) if !kind.as_str().ends_with("ManifestEntry") => {
                Some(crate::local(kind))
            },
            _ => None,
        });
        results
            .entry(kind.unwrap_or_default())
            .or_default()
            .push((name, result));
    }
    check("microdata", results);
}
