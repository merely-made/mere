//! JSON-LD in pieces.

use oxjsonld::JsonLdParser;

use super::*;
use crate::acquire::ingest::{ContextCache, offline_loader};

mod made_up;

const REMOTE: &str = r#"{"@context": {"a": "http://v/a", "p": "http://p/", "l": {"@id": "p:l", "@container": "@list"}}}"#;

fn contexts() -> ContextCache {
    ContextCache::new().with("http://c/", REMOTE)
}

fn parser() -> JsonLdParser {
    let parser = contexts().parser().with_base_iri(BASE);
    parser.expect("it is an IRI")
}

fn items(text: &[u8], part: usize) -> Pieces<&[u8]> {
    Pieces::of_items(text, parser(), contexts(), part)
}

fn whole(text: &[u8]) -> Said {
    let quads = parser()
        .for_reader(text)
        .with_load_document_callback(offline_loader(contexts()));
    let quads = quads.map(|q| {
        q.map_err(|e| {
            Failure::json(e, |offset, column| {
                text[(offset - column) as usize..offset as usize]
                    .iter()
                    .filter(|b| **b & 0xc0 != 0x80)
                    .count() as u64
            })
        })
    });
    said(load_statements(quads, &Watch::new(LoadOptions::default())))
}

fn assert_pieces_say_the_same(text: &str, most: usize) -> Said {
    let expected = whole(text.as_bytes());
    for part in 1..=text.len().min(most) {
        let found = in_pieces(items(text.as_bytes(), part));
        assert_eq!(found, expected, "pieces of {part}:\n{text}");
    }
    expected
}

#[test]
fn a_text_is_cut_between_the_items() {
    let list = r#"{"@id": "a", "p:b": "]},{\"[\\"}¦, [{"@id": "é", "p:b": [1, [2, "x"]]}, 5] ¦,null¦,"x, y"¦, {}¦,
        {"@id": "_:b", "p:b": {"@id": "_:b", "@graph": [{"@id": "c", "p:b": "x"}, {"@id": "d", "p:b": -1.5e3}]}} "#;
    for shown in [
        format!("\u{FEFF} [{list}]\r\n "),
        format!(r#"{{"@graph": [{list}¦] }} "#),
        format!("{{\t\"@context\": \"http://c/\", \"@graph\"\t:\r\n[{list}¦]\t}}"),
        format!(
            r#"{{"@context": [{{"p:b": {{"@type": "@id"}}}}, null, {{"@version": 1.1}}], "@id": "g", "@graph": [{list}¦]}}"#
        ),
        format!(r#"{{"@id": "g", "@graph":[{list}¦] , "@context" : "http://c/"}}"#),
        format!(r#"{{"@context":null,"@id":"g","@graph":[{list}¦]}}"#),
        format!(r#"{{"@context":[null],"@graph":[{list}¦]}}"#),
        r#"{"@graph": [¦]}"#.to_owned(),
    ] {
        let text = shown.replace('¦', "");
        assert_eq!(cut(items(text.as_bytes(), 1), true), shown);
        let (terms, _) = assert_pieces_say_the_same(&text, text.len()).expect("it is right");
        assert_eq!(terms.len() > 8, text.len() > 100, "{terms:?}");
    }
}

#[test]
fn what_stands_behind_the_items_holds_for_all() {
    let nodes =
        r#"{"@id": "a", "p:b": "x"}, {"@id": "p:b", "a": {"l": [1, 2]}}, {"@id": "c", "a": "é"}"#;
    let mut said = Vec::new();
    for (before, after) in [
        ("", ""),
        ("", r#", "@id": "g""#),
        ("", r#","@context":"http://c/""#),
        ("", r#" , "@context" : "http://c/" , "@id" : "p:g""#),
        (
            "",
            r#", "@id": "p:g", "@context": {"@base": "http://c/", "p": "http://q/", "a": "p:]},{["}"#,
        ),
        (
            r#""@id": "g", "#,
            r#", "@context": ["http://c/", null, {"a": "http://v/"}]"#,
        ),
        (r#""@context": "http://c/", "#, r#", "@id": "p:g""#),
    ] {
        let text = format!("\u{FEFF}\r\n {{{before}\"@graph\": [{nodes}]{after}}}\n");
        said.push(assert_pieces_say_the_same(&text, text.len()).expect("it is right"));
        for part in 1..text.len() {
            assert!(!needs_one_core(items(text.as_bytes(), part)), "{text}");
        }
    }
    said.dedup();
    assert_eq!(said.len(), 7);
}

#[test]
fn some_texts_can_not_be_cut_to_their_end() {
    let long = "a".repeat(3_000);
    let node = r#"{"@id": "a", "p:b": "x"}"#;
    for shown in [
        format!(r#"…{{"@graph": {node}, "@id": "g"}}"#),
        format!(r#"…{{"@type": "p:t", "@graph": [{node}, {node}]}}"#),
        format!(r#"…{{"\u0040graph": [{node}, {node}]}}"#),
        format!(r#"…{{"@context": {{"g": "@graph"}}, "g": [{node}, {node}]}}"#),
        format!(
            r#"…{{"@context": {{"g": "p:{}"}}, "@graph": [{node}, {node}]}}"#,
            &long[..400]
        ),
        format!(r#"[{node}¦…, {{"@id": "a", "p:b": "{long}"}}, {node}, {node}]"#),
        // This says something about their graph
        format!(r#"{{"@graph": [{node}¦, {node}¦…], "p:c": 5}}"#),
        format!(r#"{{"@graph": [{node}¦, {node}¦…], "\u0040id": "g"}}"#),
        format!(
            r#"{{"@graph": [{node}¦, {node}¦…], "@context": {{"g": "p:{}"}}}}"#,
            &long[..400]
        ),
    ] {
        let text = shown.replace(['¦', '…'], "");
        let expected = shown.split_inclusive('…').next();
        assert_eq!(Some(&*cut(items(text.as_bytes(), 1), false)), expected);
        assert_pieces_say_the_same(&text, 900).expect("it is right");
    }
}

#[test]
fn a_mistake_is_told_as_one_core_tells_it() {
    let node = r#"{"@id": "é", "p:b": "x"}"#;
    for wrong in [
        format!("{node}, {node}"),
        format!("{node}, {node}] {node}"),
        format!("{node},\r\n {node}],"),
        format!("{node}, {node}]]"),
        format!("{node}, {node}}}"),
        format!("{node}, {node}}}}}"),
        format!("{node}, , {node}]"),
        format!(", {node}]"),
        format!("\r\n , {node}]"),
        format!("{node},, {node}]"),
        format!("{node},\n]"),
        format!("{node} {node}, {node}]"),
        format!("{node}, {{\"@id\": \"a\", \"p:b\": \"é\n\"}}, {node}]"),
        format!("{node},\r{node}, é, {node}]"),
        format!("{node}, {{\"@id\": 5}}, {node}]"),
        format!("{node}, {{\"@id\": 5}}, {{\"@id\": \"a\" \"p:b\": 5}}, {node}]"),
        format!("{node}, {{\"@id\": \"a\", \"p:b\": \"\\x\"}}, {node}]"),
        format!("{node}, {{\"@context\": \"http://d/\"}}, {node}]"),
        format!("{node}, {node}], \"@id\": 5}}"),
        format!("{node}, {node}], \"@id\": ]}}"),
        format!("{node}, {node}], \"@id\", \"g\"}}"),
        format!("{node}, {node}], \"@id\": \"g\""),
        format!("{node}, {node}], \"@context\": 5}}"),
        format!("{node}, {node}], \"@context\": {{\"a\" 5}}}}"),
        format!("{node}, {node}], \"@context\": {{}}}} {{}}"),
        format!("{node}, {node}], \"@id\": \"g\", \"@id\": \"g\"}}"),
        format!("{node}, {{\"@id\": 5}}], \"@id\": \"g\"}}"),
        format!("{node},\n{{\"@id\" 5}}, {node}],\n\n\"@id\":\n\"g\"}}"),
        format!("{node}, {node}], \"@graph\": [{node}]}}"),
    ] {
        for before in [
            "[",
            r#"{"@context": "http://c/", "@graph": ["#,
            "{\"@graph\":\n[",
        ] {
            let text = format!("{before}{wrong}");
            assert_pieces_say_the_same(&text, text.len()).expect_err(&text);
        }
    }
    for wrong in [
        r#"{"@graph", ["#,
        r#"{"@id", "g", "@graph": ["#,
        r#"{"@id": "g": "@graph": ["#,
        r#"{"@id": ], "@graph": ["#,
        r#"{"@context": {"@version": 1.1"a": "b"}, "@graph": ["#,
        r#"{"@context": {}} "@graph": ["#,
    ] {
        let text = format!("{wrong}{node}, {node}]}}");
        assert_pieces_say_the_same(&text, text.len()).expect_err(&text);
    }
    let found = in_pieces(items(b"", 1));
    assert!(found.is_err());
    assert_eq!(found, whole(b""));
}

#[test]
fn a_mistake_behind_many_items_is_told_as_one_core_tells_it() {
    // More than the cores take before they see that something is wrong
    let nodes = "{\"@id\": \"a\"},\n".repeat(5 * crate::cores::count() + 5);
    for (before, wrong) in [
        (r#""@context": {}, "#, r#"{"@id" 5}], "@context": {}}"#),
        ("", r#"{}], "@context": {"a" 5}}"#),
    ] {
        let text = format!("{{{before}\"@graph\": [{nodes}{wrong}");
        assert_pieces_say_the_same(&text, 1).expect_err(&text);
    }
}

#[test]
fn only_what_has_no_context_waits_for_the_end() {
    let node = r#"{"@id": "a", "p:b": "x"}"#;
    for (before, waits) in [
        ("", true),
        (r#""@id": "g", "#, true),
        (r#""@context": {}, "#, false),
        (r#""@context": {}, "@id": "g", "#, false),
    ] {
        let text = format!("{{{before}\"@graph\": [{node}, {node}]}}");
        let pieces = |part| items(text.as_bytes(), part).map(|it| it.expect("nothing fails"));
        let wait: Vec<_> = pieces(1).map(|piece| piece.waits).collect();
        // The last one has nothing but the end
        assert_eq!(wait, [waits, waits, false], "{text}");
        // What is all in one piece doesn't have to
        let whole: Vec<_> = pieces(text.len() + 1).collect();
        assert!(matches!(&*whole, [piece] if piece.alone && !piece.waits && piece.keys.is_none()));
    }
}

#[test]
fn one_core_can_be_told_to_stop_before_it_finds_a_statement() {
    let node = r#"{"@id": "a", "p:b": "x"}, "#.repeat(20);
    let text = format!(r#"{{"@graph": [{node}null]}}"#);
    let (asked, options) = (
        std::sync::atomic::AtomicUsize::new(0),
        LoadOptions::default(),
    );
    let stop = || asked.fetch_add(1, std::sync::atomic::Ordering::Relaxed) == 5;
    let watch = Watch::new(LoadOptions {
        stop: Some(&stop),
        ..options
    });
    let pieces = items(text.as_bytes(), 10);
    let first = super::super::one_core(pieces, HashSet::new(), &watch).next();
    assert!(matches!(first, Some(Err(_))));
}

#[test]
fn what_may_be_read_again_counts_as_memory() {
    let node = r#"{"@id": "a", "p:b": "x"}, "#.repeat(200);
    let load = |text: String, memory| {
        let limits = LoadLimits {
            statements: None,
            memory: Some(memory),
        };
        let watch = Watch::new(LoadOptions {
            limits,
            ..LoadOptions::default()
        });
        load_pieces(items(text.as_bytes(), 100), &watch).map(|loaded| loaded.len())
    };
    let list = format!("[{node}null]");
    let few = 200 * 40 + list.len() / 2;
    assert_eq!(load(list, few), Ok(1));
    for (before, after) in [
        ("\"@context\": {}, ", ""),
        ("", ""),
        ("", ", \"@context\": {}"),
    ] {
        let object = format!("{{{before}\"@graph\": [{node}null]{after}}}");
        let enough = few + object.len();
        assert_eq!(load(object.clone(), enough), Ok(1));
        let refused = load(object, few);
        assert!(matches!(refused, Err(LoadError::Refused(_))), "{refused:?}");
    }
}

#[test]
fn pieces_say_what_the_whole_text_does() {
    compare(made_up::text, whole, items);
}
