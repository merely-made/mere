use oxrdf::vocab::rdf;
use oxrdf::{GraphName, NamedNode, Term};
use oxrdfio::JsonLdProfileSet;

use super::*;
use crate::ContextCache;
use crate::dataset::Random;

fn one_after_another(
    dataset: &IndexedDataset,
    view: View,
    format: RdfFormat,
) -> io::Result<Vec<u8>> {
    let mut writer = QuadWriter::new(format, Vec::new());
    for quad in dataset.quads(view) {
        writer.write(quad)?;
    }
    writer.finish()
}

/// Few subjects, properties and graphs, so that some have many statements and others one.
fn quads(random: &mut Random, count: u64, in_graphs: bool) -> Vec<(Quad, bool)> {
    let name = |kind: &str, number| NamedNode::new_unchecked(format!("http://e/{kind}{number}"));
    let subjects = 1 + random.below(9);
    let quads = (0..count).map(|_| {
        let mut quad = random.quad();
        if random.below(8) > 0 {
            quad.subject = name("s", random.below(subjects)).into();
        }
        (quad.predicate, quad.object) = match random.below(6) {
            0 => (
                rdf::TYPE.into_owned(),
                name("Class", random.below(3)).into(),
            ),
            1 => (rdf::TYPE.into_owned(), quad.object),
            _ => (name("p", random.below(3)), quad.object),
        };
        if matches!(quad.object, Term::Triple(_)) && random.below(4) > 0 {
            quad.object = name("o", random.below(9)).into();
        }
        quad.graph_name = match random.below(3) {
            0 if in_graphs => quad.graph_name,
            1 if in_graphs => name("g", random.below(3)).into(),
            _ => GraphName::DefaultGraph,
        };
        (quad, random.below(7) > 0)
    });
    quads.collect()
}

#[test]
fn all_cores_write_what_one_writes() {
    let seeds =
        std::env::var("PROPTEST_CASES").map_or(150, |cases| cases.parse().expect("a number"));
    let streamed = JsonLdProfile::Streaming.into();
    let formats = [
        RdfFormat::NTriples,
        RdfFormat::NQuads,
        RdfFormat::Turtle,
        RdfFormat::TriG,
        RdfFormat::N3,
        RdfFormat::RdfXml,
        RdfFormat::JsonLd { profile: streamed },
        RdfFormat::JsonLd {
            profile: JsonLdProfile::Expanded.into(),
        },
    ];
    let mut written = [0; 8];
    for seed in 1..=seeds {
        let mut random = Random(0x9E37_79B9_7F4A_7C15 ^ seed);
        let count = [0, 1, 2, 3, 4, 6, 40, 300][seed as usize % 8];
        let count = count * PIECE as u64 * cores::count() as u64 / 40 + count;
        let dataset = IndexedDataset::from_quads(quads(&mut random, count, seed % 3 > 0));
        for (format, written) in formats.into_iter().zip(&mut written) {
            for view in [View::Live, View::History] {
                let text = |bytes: io::Result<Vec<u8>>| match bytes {
                    Ok(bytes) => Ok(String::from_utf8(bytes).expect("UTF-8")),
                    Err(error) => Err(error.to_string()),
                };
                let wanted = text(one_after_another(&dataset, view, format));
                let found = text(write_dataset(&dataset, view, format, Vec::new()));
                *written += u32::from(wanted.is_ok());
                assert!(
                    found == wanted,
                    "seed {seed}, {format}, {view:?}:\n{found:?}\n{wanted:?}"
                );
            }
        }
    }
    assert!(
        written.iter().all(|&count| count > seeds as u32 / 8),
        "{written:?}"
    );
}

#[test]
fn json_ld_has_its_lists_unless_it_is_streamed() {
    let list = b"<http://e/s> <http://e/p> (1) .";
    let list = crate::formats::parse::parse(RdfFormat::Turtle, list, None, ContextCache::new());
    let list = list.expect("a list");
    let text = |profile| {
        let written = write_dataset(&list, View::Live, RdfFormat::JsonLd { profile }, Vec::new());
        String::from_utf8(written.expect("written")).expect("UTF-8")
    };
    assert!(text(JsonLdProfileSet::empty()).contains("\"@list\""));
    assert!(!text(JsonLdProfile::Streaming.into()).contains("\"@list\""));
}

#[test]
fn a_writer_that_fails_ends_it() {
    struct Full(usize);
    impl Write for Full {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0 = self.0.checked_sub(1).ok_or(io::ErrorKind::StorageFull)?;
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let quads = quads(&mut Random(7), 100, true);
    let dataset = IndexedDataset::from_quads(quads);
    let written = write_dataset(&dataset, View::Live, RdfFormat::NQuads, Full(4));
    assert_eq!(
        written.err().map(|error| error.kind()),
        Some(io::ErrorKind::StorageFull)
    );
}
