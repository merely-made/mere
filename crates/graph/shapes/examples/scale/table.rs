//! Checks a large dataset against shapes, and prints what each kind of shape takes as a table. The examples
//! `shacl_scale` and `shex_scale` are made of it.
//!
//! `<millions>…` makes the data up. `--file <data.nt> <millions>…` reads the first statements of an N-Triples file of
//! dblp's, and `-` stands for the standard input. `--only <text>` is for the shapes whose name has that text. Run it
//! with `--release` on a quiet machine.

use std::io::{BufRead, BufReader};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mere::ContextCache;
use mere::dataset::{IndexedDataset, IndexedRead, LoadOptions, View};
use mere::formats::RdfFormat;
use mere::query::CancellationToken;

#[allow(dead_code)]
#[path = "../../../engine/examples/scale/made_up.rs"]
mod made_up;

fn shown(took: Duration) -> String {
    match took.as_secs_f64() {
        s if s >= 1.0 => format!("{s:.2} s"),
        s => format!("{:.1} ms", s * 1e3),
    }
}

/// The most memory since the last call, on Linux.
fn most_memory() -> String {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status.lines().find_map(|line| line.strip_prefix("VmHWM:"));
    let kilobytes = line.and_then(|line| line.trim().trim_end_matches(" kB").parse::<f64>().ok());
    let _ = std::fs::write("/proc/self/clear_refs", "5");
    kilobytes.map_or("?".into(), |it| format!("{:.0} MB", it / 1e3))
}

/// How long it goes on after it was told to stop, at the worst of seven moments.
fn longest_end<T>(whole: Duration, run: impl Fn(CancellationToken) -> T) -> Duration {
    let wait = |eighths| {
        let stop = Instant::now() + whole * eighths / 8;
        let token = CancellationToken::with_check(move || Instant::now() >= stop);
        // What it gives is dropped after that.
        let _given = run(token);
        Instant::now().saturating_duration_since(stop)
    };
    (1..8).map(wait).max().unwrap_or_default()
}

/// The longest time in which it did not ask whether to go on.
fn longest_silence<T>(run: impl Fn(CancellationToken) -> T) -> Duration {
    let last = Arc::new(Mutex::new((Instant::now(), Duration::ZERO)));
    let asked = last.clone();
    let _given = run(CancellationToken::with_check(move || {
        let mut last = asked.lock().expect("no panic");
        let now = Instant::now();
        *last = (now, last.1.max(now - last.0));
        false
    }));
    let end = Instant::now();
    let last = last.lock().expect("no panic");
    last.1.max(end - last.0)
}

fn first_lines(mut from: impl BufRead, lines: usize) -> String {
    let mut text = String::new();
    for _ in 0..lines {
        if from.read_line(&mut text).expect("text") == 0 {
            break;
        }
    }
    // A download that stops early can end within a line.
    text.truncate(text.rfind('\n').map_or(0, |end| end + 1));
    text
}

/// Reads shapes with `compiled`, which gives what checks data against them and gives the findings. The shapes come by
/// their names, some for the data that is made up and some for dblp's.
pub fn print<C, F>(made_up: &[(&str, &str)], dblp: &[(&str, &str)], compiled: impl Fn(&str) -> C)
where
    C: Fn(IndexedRead, Option<CancellationToken>) -> Vec<F>,
{
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut named = |name: &str| {
        let at = args.iter().position(|arg| arg == name)?;
        args.remove(at);
        Some(args.remove(at))
    };
    let (file, only) = (named("--file"), named("--only"));
    let is_wanted = |name: &str| only.as_deref().is_none_or(|only| name.contains(only));
    for millions in &args {
        let size = (millions.parse::<f64>().expect("millions of statements") * 1e6) as usize;
        let text = match file.as_deref() {
            None => made_up::nquads(size),
            Some("-") => first_lines(std::io::stdin().lock(), size),
            Some(path) => {
                let file = std::fs::File::open(path).expect("a file");
                first_lines(BufReader::new(file), size)
            },
        };
        let options = LoadOptions::default();
        let bytes = text.as_bytes();
        let data = mere::load(RdfFormat::NQuads, bytes, None, ContextCache::new(), options);
        let data: Arc<IndexedDataset> = data.expect("N-Quads").into();
        drop(text);
        most_memory();
        println!("{millions} million statements, {} held\n", most_memory());
        println!(
            "| | Time | Findings | Most memory | Goes on after a stop |\n|---|---|---|---|---|"
        );
        let all = if file.is_some() { dblp } else { made_up };
        for (name, text) in all.iter().filter(|(name, _)| is_wanted(name)) {
            let compiled = compiled(text);
            let read = || IndexedRead::asserted(data.clone(), View::Live);
            let start = Instant::now();
            let findings = compiled(read(), None);
            let took = start.elapsed();
            let memory = most_memory();
            let findings = findings.len();
            let run = |token| compiled(read(), Some(token));
            // Seven moments can miss the worst one.
            let wait = longest_end(took, run).max(longest_silence(run));
            println!(
                "| {name} | {} | {findings} | {memory} | {} |",
                shown(took),
                shown(wait)
            );
        }
        println!();
    }
}
