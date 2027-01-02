use std::fmt::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use oxrdfio::{JsonLdProfileSet, RdfFormat};
use oxttl::{NQuadsParser, NTriplesParser};
use quadstore::Graphs;

use super::pieces::tests::{damage, number, said};
use super::*;
use crate::acquire::ingest::ContextCache;
use crate::dataset::terms::tests::Random;
use crate::dataset::{ReadView, View};
use crate::formats::parse::load;

fn quads(random: &mut Random, count: usize) -> Vec<oxrdf::Quad> {
    let mut quads: Vec<oxrdf::Quad> = Vec::new();
    for _ in 0..count {
        let mut quad = random.quad();
        // Terms come back, near and far.
        if let Some(old) = quads.len().checked_sub(1 + random.below(60) as usize) {
            quad.subject = quads[old].subject.clone();
            if random.below(3) == 0 {
                quad.object = quads[old].object.clone();
            }
        }
        quads.push(quad);
    }
    quads
}

fn text(quads: &[oxrdf::Quad]) -> String {
    let mut text = String::new();
    for (at, quad) in quads.iter().enumerate() {
        let more = ["", "\n", "# a comment\n", "\r\n"][at % 4];
        writeln!(text, "{quad} .{more}").expect("a string takes everything");
    }
    text
}

const JSON_LD: RdfFormat = RdfFormat::JsonLd {
    profile: JsonLdProfileSet::empty(),
};

/// So many nodes in JSON-LD, with a statement for each.
fn nodes(count: usize) -> String {
    let node = |at| format!(r#"{{"@id": "http://e/{at}", "http://e/p": "{at:90}"}}"#);
    let nodes: Vec<String> = (0..count).map(node).collect();
    nodes.join(", ")
}

fn from_bytes(
    format: RdfFormat,
    text: &str,
    options: LoadOptions<'_>,
) -> Result<IndexedDataset, LoadError> {
    load(format, text.as_bytes(), None, ContextCache::new(), options)
}

/// Not only do both say the same, but each term has the same number too.
fn assert_same(loaded: &IndexedDataset, expected: &IndexedDataset) {
    assert_eq!(loaded.terms.len(), expected.terms.len());
    for number in 1..=expected.terms.len() as u32 {
        let id = TermId::from_u32(number).expect("numbers begin at 1");
        assert_eq!(loaded.terms.term(id), expected.terms.term(id));
    }
    let rows = |dataset: &IndexedDataset| -> Vec<Quad> {
        let view = ReadView::Asserted(View::Live);
        dataset
            .pattern(None, None, None, Graphs::All, view)
            .collect()
    };
    assert_eq!(rows(loaded), rows(expected));
}

#[test]
fn many_cores_load_what_one_does() {
    let mut random = Random(11);
    for count in [0, 1, 5, 400, 3_000] {
        let quads = quads(&mut random, count);
        let expected = IndexedDataset::from_quads(quads.iter().cloned().map(|quad| (quad, true)));
        let text = text(&quads);
        for format in [RdfFormat::NQuads, RdfFormat::TriG] {
            // TriG has no VERSION line, and it names graphs in another way.
            let text = match format {
                RdfFormat::NQuads => text.clone(),
                _ => quads.iter().map(trig).collect(),
            };
            let loaded = from_bytes(format, &text, LoadOptions::default()).expect("it is valid");
            assert_same(&loaded, &expected);
        }
        // Without a line end after the last statement.
        let loaded = from_bytes(RdfFormat::NQuads, text.trim_end(), LoadOptions::default());
        assert_same(&loaded.expect("it is valid"), &expected);
    }
}

fn trig(quad: &oxrdf::Quad) -> String {
    let triple = format!("{} {} {}", quad.subject, quad.predicate, quad.object);
    match &quad.graph_name {
        GraphName::DefaultGraph => format!("{triple} .\n"),
        name => format!("{name} {{ {triple} }}\n"),
    }
}

#[test]
fn an_error_is_the_one_that_a_single_core_finds_first() {
    let mut random = Random(12);
    let quads = quads(&mut random, 300);
    let good = text(&quads);
    let lines: Vec<_> = good.lines().collect();
    for bad in [
        "<http://e/a> <http://e/b> .",
        "<http://e/a> <http://e/b>",
        "<http://e/a> <http://e/b> \"open",
        "<http://e/a> <http://e/é b> <http://e/c> .",
        "\"text\" <http://e/b> <http://e/c> .",
        "<http://e/a> <http://e/b> <http://e/c> <http://e/d> <http://e/e> .",
        "<http://e/a> <http://e/b> \"\\u12\" .",
    ] {
        for _ in 0..8 {
            let mut lines = lines.clone();
            for _ in 0..2 {
                lines.insert(random.below(lines.len() as u64) as usize, bad);
            }
            // What the parser says about a string without an end depends on whether a quote follows.
            lines.push("<http://e/a> <http://e/b> \"c\" .");
            let text = lines.join("\n");
            let mut one = NQuadsParser::new().for_slice(&text);
            let expected = one.find_map(Result::err).expect("it is not valid");
            let error = from_bytes(RdfFormat::NQuads, &text, LoadOptions::default()).unwrap_err();
            assert_eq!(error, LoadError::from(Failure::from(expected)));
        }
    }
}

/// `PROPTEST_CASES` asks for more cases, and `SEED` for other ones.
#[test]
fn lines_say_what_the_whole_text_does() {
    let (cases, seed) = (number("PROPTEST_CASES", 200), number("SEED", 16));
    let (mut right, mut wrong) = (0, 0);
    for case in 0..cases {
        let mut random = Random(seed << 32 | case);
        let count = random.below(40) as usize;
        let graphs = random.below(2) == 0;
        let mut quads = quads(&mut random, count);
        if !graphs {
            for quad in &mut quads {
                quad.graph_name = GraphName::DefaultGraph;
            }
        }
        let mut text = text(&quads);
        if random.below(4) == 0 {
            text = text.replace('\n', "\r");
        }
        let mut text = text.into_bytes();
        for _ in 0..random.below(3) {
            damage(&mut random, &mut text);
        }
        let watch = Watch::new(LoadOptions::default());
        let expected = said(if graphs {
            load_statements(NQuadsParser::new().for_slice(&text), &watch)
        } else {
            let triples = NTriplesParser::new().for_slice(&text);
            load_statements(triples.map(|triple| triple.map(in_default_graph)), &watch)
        });
        match expected {
            Ok(_) => right += 1,
            Err(_) => wrong += 1,
        }
        let found = said(load_lines(&*text, graphs, &watch));
        let text = String::from_utf8_lossy(&text);
        assert_eq!(found, expected, "case {case}, graphs {graphs}:\n{text}");
    }
    println!("{cases} texts in lines, {right} of them right");
    assert!(right > cases / 5 && wrong > cases / 5);
}

#[test]
fn a_load_ends_wherever_it_is_told_to() {
    let mut quads = quads(&mut Random(13), 120);
    quads.retain(|quad| trig(quad).len() < 1_000);
    let parts = quads
        .chunks(60)
        .map(|quads| quads.iter().map(trig).collect());
    let parts: Vec<String> = parts.collect();
    // From something as long as this on, only one core reads.
    let long = format!("# {}\n", "c ".repeat(1_600));
    let nodes = nodes(quads.len());
    for (format, text) in [
        (RdfFormat::NQuads, text(&quads)),
        (RdfFormat::TriG, parts.concat()),
        (RdfFormat::TriG, parts.join(&long)),
        (JSON_LD, format!("[{nodes}]")),
        (
            JSON_LD,
            format!(r#"{{"@context": {{}}, "@graph": [{nodes}]}}"#),
        ),
        (
            JSON_LD,
            format!(r#"{{"@graph": [{nodes}], "@id": "http://e/g"}}"#),
        ),
        (
            JSON_LD,
            format!(r#"{{"@graph": [{nodes}], "it says nothing": 5}}"#),
        ),
    ] {
        let asked = AtomicUsize::new(0);
        let count = || {
            asked.fetch_add(1, Relaxed);
            false
        };
        let load = |stop: &(dyn Fn() -> bool + Sync)| {
            let options = LoadOptions {
                stop: Some(stop),
                ..LoadOptions::default()
            };
            from_bytes(format, &text, options)
        };
        assert_eq!(load(&count).expect("nothing stops it").len(), quads.len());
        let times = asked.load(Relaxed);
        assert!(times > 100, "asked {times} times");
        for most in 0..times {
            let asked = AtomicUsize::new(0);
            let error = load(&|| asked.fetch_add(1, Relaxed) == most).unwrap_err();
            assert_eq!(error, LoadError::Cancelled, "{most} of {times}");
        }
    }
}

#[test]
fn a_load_over_a_limit_is_refused_and_says_which() {
    let quads = quads(&mut Random(14), 500);
    let text = text(&quads);
    let limits = |statements, memory| LoadLimits { statements, memory };
    for (given, over) in [
        (limits(Some(500), None), None),
        (
            limits(Some(499), Some(usize::MAX)),
            Some(limits(Some(499), None)),
        ),
        (
            limits(Some(500), Some(20_000)),
            Some(limits(None, Some(20_000))),
        ),
    ] {
        let options = LoadOptions {
            limits: given,
            ..LoadOptions::default()
        };
        let loaded = from_bytes(RdfFormat::NQuads, &text, options);
        assert_eq!(loaded.err(), over.map(LoadError::Refused));
    }
}

#[test]
fn progress_counts_up_to_the_end() {
    let nodes = nodes(500);
    for (format, text) in [
        (RdfFormat::NQuads, text(&quads(&mut Random(15), 500))),
        (JSON_LD, format!("[{nodes}]")),
        // Nothing is read twice, not even here
        (
            JSON_LD,
            format!(r#"{{"@context": {{}}, "@graph": [{nodes}]}}"#),
        ),
        (
            JSON_LD,
            format!(r#"{{"@graph": [{nodes}], "@context": {{}}}}"#),
        ),
        (JSON_LD, format!(r#"{{"@graph": [{nodes}]}}"#)),
    ] {
        let told = Mutex::new(Vec::new());
        let options = LoadOptions {
            progress: Some(&|progress| told.lock().expect("no panic").push(progress)),
            ..LoadOptions::default()
        };
        from_bytes(format, &text, options).expect("it is valid");
        let mut told = told.into_inner().expect("no panic");
        assert_eq!(told.pop(), Some(Progress::Sorting { statements: 500 }));
        let reading = |progress: &Progress| match *progress {
            Progress::Reading { bytes, statements } => (bytes, statements),
            Progress::Sorting { .. } => panic!("it comes once"),
        };
        assert!(told.len() > 3);
        assert!(told.is_sorted_by_key(reading));
        assert_eq!(told.last().map(reading), Some((text.len() as u64, 500)));
    }
}

#[test]
fn a_reader_that_fails_fails_the_load() {
    struct Broken;
    impl Read for Broken {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::other("the disk is gone"))
        }
    }
    let good = "<http://e/a> <http://e/b> <http://e/c> .\n".repeat(40);
    // It can fail within a statement. A mistake before that is told first.
    for (end, reason) in [
        ("", "the disk is gone"),
        ("<http://e/a> <http://e/b> \"c", "the disk is gone"),
        ("<http://e/a> . <http://e/a>", "Syntax error at line 41 "),
    ] {
        for format in [RdfFormat::NTriples, RdfFormat::Turtle] {
            let text = format!("{good}{end}");
            let from = text.as_bytes().chain(Broken);
            let options = LoadOptions::default();
            let error = load(format, from, None, ContextCache::new(), options).unwrap_err();
            assert!(error.to_string().starts_with(reason), "{error}");
        }
    }
    // Or when everything is said
    let nodes = nodes(9);
    for text in [
        format!("[{nodes}]"),
        format!(r#"{{"@graph": [{nodes}]}}"#),
        format!(r#"{{"@graph": [{nodes}], "@id": "http://e/g"}}"#),
    ] {
        let from = text.as_bytes().chain(Broken);
        let error = load(
            JSON_LD,
            from,
            None,
            ContextCache::new(),
            LoadOptions::default(),
        );
        assert_eq!(error.unwrap_err().to_string(), "the disk is gone");
    }
}

#[test]
fn positions_measure_bytes_and_characters_in_the_original_input() {
    for newline in ["\n", "\r", "\r\n"] {
        let prefix = format!("<urn:s> <urn:p> \"𝄞é\" .{newline}").repeat(60);
        let column = "<urn:é𝄞> <urn:p> ";
        let text = format!("{prefix}{column}.");
        for format in [
            RdfFormat::NQuads,
            RdfFormat::NTriples,
            RdfFormat::Turtle,
            RdfFormat::TriG,
        ] {
            let problem = from_bytes(format, &text, LoadOptions::default()).unwrap_err();
            let LoadError::Syntax(problem) = problem else {
                panic!("{problem}")
            };
            let at = problem.range.as_ref().unwrap();
            assert_eq!(
                at.start,
                SourcePosition {
                    line: 60,
                    offset: (prefix.len() + column.len()) as u64,
                    byte_column: column.len() as u64,
                    character_column: column.chars().count() as u64
                },
                "{format:?}: {problem}"
            );
            assert_eq!(at.end.offset, at.start.offset + 1);
            assert_eq!(at.end.character_column, at.start.character_column + 1);
            assert!(
                problem
                    .to_string()
                    .contains(&format!("line 61 column {}:", column.chars().count() + 1)),
                "{problem}"
            );
        }
        let nodes = format!("{{\"@id\":\"urn:é𝄞\"}},{newline}").repeat(50);
        let text = format!("[{nodes}{{\"@id\":\"urn:é𝄞\", !}}]");
        let LoadError::Syntax(problem) =
            from_bytes(JSON_LD, &text, LoadOptions::default()).unwrap_err()
        else {
            panic!()
        };
        let at = problem.range.as_ref().unwrap();
        assert_eq!(
            at.start,
            SourcePosition::end_of(&text.as_bytes()[..text.find('!').unwrap()]),
            "{problem}"
        );
        assert_eq!(
            at.end,
            SourcePosition::end_of(&text.as_bytes()[..at.end.offset as usize])
        );
    }
}
