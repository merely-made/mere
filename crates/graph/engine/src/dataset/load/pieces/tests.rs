use std::collections::HashMap;

use super::super::*;
use super::*;
use crate::dataset::terms::tests::Random;
use crate::dataset::{ReadView, View};

mod made_up;

pub(in crate::dataset::load) use made_up::damage;

mod elements;
mod items;

const BASE: &str = "http://base.example/x/";

/// What a text says, or why it can't be read. New blank nodes have the names that their first places give them.
pub(in crate::dataset::load) type Said = Result<(Vec<String>, Vec<Quad>), LoadError>;

pub(in crate::dataset::load) fn said(loaded: Result<IndexedDataset, LoadError>) -> Said {
    let dataset = loaded?;
    let mut names = HashMap::new();
    let mut term = |number: usize| {
        let id = TermId::from_u32(number as u32).expect("numbers begin at 1");
        let text = dataset.terms.term(id).expect("it is there").to_string();
        let mut parts = text.split("_:");
        let mut named = parts.next().unwrap_or_default().to_owned();
        for part in parts {
            let end = part
                .find(|c: char| !c.is_ascii_hexdigit())
                .unwrap_or(part.len());
            let (name, rest) = part.split_at(end);
            let next = names.len();
            // No text here has a name of that length
            match name.len() {
                ..20 => named += &format!("_:{name}{rest}"),
                _ => {
                    named += &format!(
                        "_:new{}{rest}",
                        names.entry(name.to_owned()).or_insert(next)
                    )
                },
            }
        }
        named
    };
    let terms = (1..=dataset.terms.len()).map(&mut term).collect();
    let view = ReadView::Asserted(View::Live);
    let rows = dataset.pattern(None, None, None, quadstore::Graphs::All, view);
    Ok((terms, rows.collect()))
}

fn one_core(text: &[u8], graphs: bool) -> Said {
    let watch = Watch::new(LoadOptions::default());
    said(if graphs {
        let parser = TriGParser::new().with_base_iri(BASE).expect("it is an IRI");
        load_statements(parser.for_reader(text), &watch)
    } else {
        let parser = TurtleParser::new()
            .with_base_iri(BASE)
            .expect("it is an IRI");
        let triples = parser.for_reader(text);
        load_statements(triples.map(|triple| triple.map(in_default_graph)), &watch)
    })
}

fn statements(text: &[u8], graphs: bool, part: usize) -> Pieces<&[u8]> {
    Pieces::of_statements(text, graphs, Some(BASE), part).expect("it is an IRI")
}

fn in_pieces(pieces: Pieces<&[u8]>) -> Said {
    said(load_pieces(pieces, &Watch::new(LoadOptions::default())))
}

/// The text with a `¦` at each cut, and a `…` for what can't be cut. Each piece of a right text can be read alone.
fn cut(pieces: Pieces<&[u8]>, right: bool) -> String {
    let watch = Watch::new(LoadOptions::default());
    let mut pieces: Vec<_> = pieces.map(|it| it.expect("nothing fails here")).collect();
    let last = pieces.last_mut();
    let keys = last.and_then(|last| last.keys.take().map(|keys| (keys, last.begin)));
    let to_their_end = pieces.iter().all(|piece| piece.alone);
    let mut shown = Vec::new();
    for (left, mut piece) in (0..pieces.len()).rev().zip(pieces) {
        if !piece.alone {
            shown.push("…".to_owned());
            break;
        }
        let text = String::from_utf8_lossy(&piece.text[piece.begin..piece.end]).into_owned();
        // The last one says them itself
        if let (Some((keys, _)), 1..) = (&keys, left) {
            piece.begin_with(keys, 0);
        }
        let read = piece.read(&mut Part::default(), &watch);
        let sure = piece.again.is_none() || to_their_end;
        assert!(read || !right || !sure, "it can't be read alone: {text}");
        shown.push(text);
    }
    shown.join("¦")
}

/// Whether one core has to read some of it.
fn needs_one_core(pieces: Pieces<&[u8]>) -> bool {
    let watch = Watch::new(LoadOptions::default());
    let left = Loaded::default().add_pieces(&mut pieces.peekable(), &watch);
    !left.expect("there are no limits").is_empty()
}

#[test]
fn a_text_is_cut_wherever_a_statement_surely_ends() {
    for (graphs, shown) in [
        (
            false,
            "@prefix: <a> .¦\n@base <x/>.¦PREFIX a:<b>¦ base <c>¦@version '1.2'.¦VERSION# d\n\"1.2\"¦\n:a :b a:c .¦\n",
        ),
        (
            false,
            "PREFIX : <x>¦:a a :b .¦ # :c :d . :e\n:a :b <c.d> .¦<e.>:f'g. h',\"\\\" .\",'''i. '' j. ''','',\"\".¦<<:a :b 'c>d. e'>>:f :g.¦ \n",
        ),
        // A name or a number may go on after a dot
        (
            false,
            "PREFIX : <x>¦PREFIX a:<y>¦\n:a.b :c 1.5, .5, 1.e0 , 2.¦\r\n:d.:e a:f.g _:h.i .¦\n:j :k a:\\. .¦:j :k a:\\,.¦\n:j :k a:\\,.l .¦:j :k :l_-.base,::.base,:m.a:n,:n._,:n.-,:n..:,:n.%41,:n.\\,,:n.é.¦\n:n :o 3.a:q :r :s.¦\n",
        ),
        // The last statement of a graph can end without a dot
        (
            true,
            "PREFIX : <x>¦ :g{:a :b :c .¦ :d :e :\\,.f {|:g :h|} .¦\n}¦ GRAPH<h> # {\n{ :a :b :c .¦ :d :e :f }¦{:a :b [:c :d] .}¦\n:a :b :c .¦ ",
        ),
        // This graph is another one each time, or its name isn't clear, or it is very long
        (
            true,
            "PREFIX : <x>¦[]{ :a :b :c . :d :e :f . }¦ :a :b 5.:g { :a :b :c . }¦ :g { :a :b :c .¦ }¦ ",
        ),
    ] {
        let text = shown.replace('¦', "");
        assert_eq!(cut(statements(text.as_bytes(), graphs, 1), true), shown);
        for part in 2..text.len() {
            cut(statements(text.as_bytes(), graphs, part), true);
        }
    }
    let long = format!("PREFIX : <x>¦<{}>{{ :a :b :c . }}¦ ", "g".repeat(60));
    let text = long.replace('¦', "");
    assert_eq!(cut(statements(text.as_bytes(), true, 1), true), long);
}

#[test]
fn some_texts_can_not_be_cut_to_their_end() {
    let long = format!(":a :b '{}' .", "c ".repeat(1_600));
    let long = format!("PREFIX : <x> :a :b :c . {long} :d :e :f . ");
    let shown = "PREFIX : <x>¦ :a :b :c .¦…";
    assert_eq!(cut(statements(long.as_bytes(), false, 1), true), shown);
    let told: Vec<_> = (0..14).map(|at| format!("PREFIX p{at}: <x>")).collect();
    let text = told.join(" ") + " p1:a p1:b p1:c . ";
    let told = told[..13].join("¦ ") + "¦…";
    assert_eq!(cut(statements(text.as_bytes(), false, 1), true), told);
    // The next statement may be a directive
    for name in ["5", ":", "a:", "'x'@en"] {
        let text = format!("PREFIX : <x> :a :b :c . :a :b {name}.PREFIX : <x> ");
        assert_eq!(
            cut(statements(text.as_bytes(), false, 1), name != "a:"),
            shown
        );
    }
}

#[test]
fn a_mistake_is_told_as_one_core_tells_it() {
    for (graphs, text) in [
        (false, "<a> <b> 'c\nd' . "),
        (false, "<a> <b> '\\x' . "),
        (false, "<a> <b> <\\n> . "),
        (false, "PREFIX : <../\\u0> # b\n:c :d :e . "),
        (false, "PREFIX : <> :a :b :c%.\r\n:d :e :f . "),
        (false, "PREFIX <x> . <a> <b> <c> . "),
        (false, "PREFIX x: . <a> <b> <c> . "),
        (false, "<a> <b> <c> . } <a> <b> <c> . "),
        (false, "<a> <b> 'c"),
        (false, "<é> <b> '漢' . <a> . <b> <c> . "),
        (true, "PREFIX : <> { :a :b :c .| :d :e :f . } "),
        (true, "PREFIX : <> { :a :b :c%}\r\n:d :e :f . "),
        (true, "<a> <b> <c> . } <a> <b> <c> . "),
        (true, "<a> { { } } <a> <b> <c> . "),
        (true, "<a> <b> <c> . PREFIX { } "),
        (true, "<a> { <a> <b> <c> . "),
        (true, "<a> { <a> <b> <c> . 'd' { <a> <b> <c> . } } "),
        // What is wrong about such an escape shows the eight characters after it
        (true, "<a> <b> <\\U0>.}}}}}}} "),
        (true, "<g> { <a> <b> <\\U0>.<a> <b> <c>.} "),
        (
            true,
            "<a> <b> <c> . [] { <a> <b> :c . PREFIX : <> <a> <b> :c . } ",
        ),
    ] {
        let expected = one_core(text.as_bytes(), graphs);
        assert!(expected.is_err(), "{text}");
        for part in 1..=text.len() {
            assert_eq!(
                in_pieces(statements(text.as_bytes(), graphs, part)),
                expected,
                "{text}"
            );
        }
    }
}

pub(in crate::dataset::load) fn number(name: &str, other: u64) -> u64 {
    std::env::var(name).map_or(other, |it| it.parse().expect("a number"))
}

/// `PROPTEST_CASES` asks for more cases, and `SEED` for other ones.
fn compare(
    made_up: impl Fn(&mut Random) -> Vec<u8>,
    whole: impl Fn(&[u8]) -> Said,
    pieces: impl Fn(&[u8], usize) -> Pieces<&[u8]>,
) {
    let (cases, seed) = (number("PROPTEST_CASES", 300), number("SEED", 21));
    let (mut right, mut wrong, mut cuts) = (0, 0, 0);
    for case in 0..cases {
        let mut random = Random(seed << 32 | case);
        let text = made_up(&mut random);
        let expected = whole(&text);
        match expected {
            Ok(_) => right += 1,
            Err(_) => wrong += 1,
        }
        for part in [1, 1 + random.below(60) as usize, 300] {
            let found = in_pieces(pieces(&text, part));
            let shown = cut(pieces(&text, part), expected.is_ok());
            cuts += shown.matches('¦').count();
            // Of two mistakes in one term definition the reader names one by chance.
            let by_chance = || found.is_err() && (0..100).any(|_| whole(&text) == found);
            let same = found == expected || expected.is_err() && by_chance();
            let text = String::from_utf8_lossy(&text);
            assert!(
                same,
                "case {case}, pieces of {part}:\n{text}\n{found:?}\n{expected:?}"
            );
            if expected.is_ok() && !shown.contains('…') {
                let one_core = needs_one_core(pieces(text.as_bytes(), part));
                assert!(!one_core, "case {case}, pieces of {part}:\n{text}");
            }
        }
    }
    println!("{cases} texts, {right} of them right, cut {cuts} times");
    assert!(right > cases / 5 && wrong > cases / 5 && cuts as u64 > cases);
}

#[test]
fn pieces_say_what_the_whole_text_does() {
    for graphs in [false, true] {
        compare(
            |random| made_up::text(random, graphs),
            |text| one_core(text, graphs),
            |text, part| statements(text, graphs, part),
        );
    }
}
