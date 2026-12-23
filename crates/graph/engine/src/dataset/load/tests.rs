use std::fmt::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use oxrdfio::RdfFormat;
use oxttl::NQuadsParser;
use quadstore::{Graphs, View};

use super::*;
use crate::acquire::ingest::ContextCache;
use crate::dataset::ReadView;
use crate::dataset::terms::tests::Random;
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
            let expected = one
                .find_map(Result::err)
                .expect("it is not valid")
                .to_string();
            let error = from_bytes(RdfFormat::NQuads, &text, LoadOptions::default()).unwrap_err();
            assert_eq!(error, LoadError::Failed(expected));
        }
    }
}

#[test]
fn a_load_ends_wherever_it_is_told_to() {
    let quads = quads(&mut Random(13), 120);
    let trig: String = quads.iter().map(trig).collect();
    for (format, text) in [(RdfFormat::NQuads, text(&quads)), (RdfFormat::TriG, trig)] {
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
        assert!(times > 60, "asked {times} times");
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
    let text = text(&quads(&mut Random(15), 500));
    let told = Mutex::new(Vec::new());
    let options = LoadOptions {
        progress: Some(&|progress| told.lock().expect("no panic").push(progress)),
        ..LoadOptions::default()
    };
    from_bytes(RdfFormat::NQuads, &text, options).expect("it is valid");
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

#[test]
fn a_reader_that_fails_fails_the_load() {
    struct Broken;
    impl Read for Broken {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::other("the disk is gone"))
        }
    }
    let text = "<http://e/a> <http://e/b> <http://e/c> .\n".repeat(40);
    for format in [RdfFormat::NTriples, RdfFormat::Turtle] {
        let from = text.as_bytes().chain(Broken);
        let error = load(
            format,
            from,
            None,
            ContextCache::new(),
            LoadOptions::default(),
        )
        .unwrap_err();
        assert_eq!(error, LoadError::Failed("the disk is gone".into()));
    }
}
