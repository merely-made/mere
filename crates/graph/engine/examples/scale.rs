//! Loads and asks a large dataset, and prints what each step takes as a table.
//!
//! `scale <millions>…` makes the data up. `scale --file <data.nt> <millions>…` reads the first lines of an
//! N-Triples file, and `-` stands for the standard input. With `--memory` it prints the memory in place of
//! the times, because counting slows the loading down. With `--vocabulary <classes>` it only looks for
//! contradictions, in made-up data with so many classes and half as many properties. Run it with `--release` on a
//! quiet machine.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::hint::black_box;
use std::io::{BufRead, BufReader};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

use mere::ContextCache;
use mere::dataset::{IndexedDataset, LoadError, LoadOptions, Progress, View};
use mere::entailment::EntailmentOptions;
use mere::query::{Answer, CancellationToken, QueryLimits, QueryOptions};
use oxrdf::{GraphName, Term};
use oxrdfio::RdfFormat;

#[path = "scale/made_up.rs"]
mod made_up;

/// Counts what the program holds, when `COUNTING` is set.
struct Counted;
static COUNTING: AtomicBool = AtomicBool::new(false);
static HELD: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call goes to the system's allocator as it came.
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if COUNTING.load(Relaxed) {
            let held = HELD.fetch_add(layout.size(), Relaxed) + layout.size();
            MOST.fetch_max(held, Relaxed);
        }
        // SAFETY: the caller's promises are the system allocator's.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        if COUNTING.load(Relaxed) {
            HELD.fetch_sub(layout.size(), Relaxed);
        }
        // SAFETY: as above.
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counted = Counted;

const DBLP: &str =
    "PREFIX d: <https://dblp.org/rdf/schema#> PREFIX xsd: <http://www.w3.org/2001/XMLSchema#> ";
const DBLP_QUERIES: [(&str, &str); 9] = [
    ("count everything", "SELECT (COUNT(*) AS ?n) { ?s ?p ?o }"),
    (
        "count the different authors",
        "SELECT (COUNT(DISTINCT ?p) AS ?n) { ?d d:authoredBy ?p }",
    ),
    (
        "one thing",
        "SELECT * { <https://dblp.org/pid/00/10536> ?p ?o }",
    ),
    (
        "two hops, count",
        "SELECT (COUNT(*) AS ?n) { ?a d:publishedAsPartOf ?b . ?b d:editedBy ?c }",
    ),
    (
        "join from the rarest pattern, count",
        "SELECT (COUNT(*) AS ?n) { ?s a d:Signature . ?s d:signaturePublication ?r . ?r d:editedBy ?e }",
    ),
    (
        "group, count and average",
        "SELECT ?t (COUNT(*) AS ?n) (AVG(?c) AS ?a) { ?r d:bibtexType ?t ; d:numberOfCreators ?c } GROUP BY ?t",
    ),
    (
        "filter on a number, count",
        "SELECT (COUNT(*) AS ?n) { ?r d:numberOfCreators ?c FILTER(?c >= 10) }",
    ),
    (
        "filter on a text, count",
        "SELECT (COUNT(*) AS ?n) { ?r d:title ?t FILTER(CONTAINS(?t, \"Graph\")) }",
    ),
    (
        "sort, first 100",
        "SELECT ?r ?t { ?r d:title ?t } ORDER BY ?t LIMIT 100",
    ),
];

/// The last statement is wrong.
const DBLP_VOCABULARY: &str = r#"
<https://dblp.org/rdf/schema#numberOfCreators> <http://www.w3.org/2000/01/rdf-schema#range> <http://www.w3.org/2001/XMLSchema#integer> .
<https://dblp.org/rdf/schema#title> <http://www.w3.org/2000/01/rdf-schema#range> <http://www.w3.org/2001/XMLSchema#string> .
<https://dblp.org/rdf/schema#signatureOrdinal> <http://www.w3.org/2000/01/rdf-schema#range> <http://www.w3.org/2001/XMLSchema#integer> .
<urn:x> <https://dblp.org/rdf/schema#numberOfCreators> "many" .
"#;

#[derive(Default)]
struct Table {
    sizes: Vec<String>,
    rows: Vec<(String, BTreeMap<usize, String>)>,
}

impl Table {
    fn set(&mut self, name: &str, value: String) {
        eprintln!("  {name}: {value}");
        let column = self.sizes.len() - 1;
        match self.rows.iter_mut().find(|row| row.0 == name) {
            Some(row) => drop(row.1.insert(column, value)),
            None => self
                .rows
                .push((name.into(), BTreeMap::from([(column, value)]))),
        }
    }

    fn print(&self) {
        println!("| | {} |", self.sizes.join(" | "));
        println!("|---|{}", "---|".repeat(self.sizes.len()));
        for (name, values) in &self.rows {
            let cells: Vec<_> = (0..self.sizes.len())
                .map(|at| values.get(&at).map_or("", String::as_str))
                .collect();
            println!("| {name} | {} |", cells.join(" | "));
        }
    }
}

fn shown(took: Duration) -> String {
    match took.as_secs_f64() {
        s if s >= 1.0 => format!("{s:.2} s"),
        s if s >= 1e-3 => format!("{:.1} ms", s * 1e3),
        s => format!("{:.1} µs", s * 1e6),
    }
}

fn megabytes(bytes: usize) -> String {
    format!("{:.0} MB", bytes as f64 / 1e6)
}

/// The median of up to `most` runs, fewer if they are slow.
fn median<T>(most: usize, mut run: impl FnMut() -> T) -> (T, Duration) {
    let (began, mut took) = (Instant::now(), Vec::new());
    loop {
        let start = Instant::now();
        let result = black_box(run());
        took.push(start.elapsed());
        if took.len() >= most || began.elapsed() > Duration::from_secs(6) {
            took.sort();
            return (result, took[took.len() / 2]);
        }
    }
}

/// A query that takes longer is stopped.
const PATIENCE: Duration = Duration::from_secs(60);

/// The number of rows, and the first value of the first row.
fn ask(data: &IndexedDataset, query: &str, rows: usize, options: QueryOptions) -> (usize, String) {
    let answer = data
        .read(View::Live)
        .query(query, options)
        .expect("a query");
    let Answer::Rows(found) = answer.answer else {
        panic!("a SELECT query");
    };
    let mut first = String::new();
    let mut count = 0;
    for row in found.rows.take(rows) {
        let row = row.expect("a row");
        if count == 0 {
            first = row
                .first()
                .and_then(Option::as_ref)
                .map_or(String::new(), mere::query::plain_text);
        }
        count += 1;
    }
    (count, first)
}

fn queries(table: &mut Table, data: &IndexedDataset, prologue: &str, queries: &[(&str, &str)]) {
    let everything = "SELECT * { ?s ?p ?o }";
    let (_, took) = median(9, || ask(data, everything, 100, QueryOptions::default()));
    table.set("first 100 rows of everything", shown(took));
    let limits = QueryLimits {
        time: Some(PATIENCE),
        ..QueryLimits::default()
    };
    let options = || QueryOptions {
        limits,
        ..QueryOptions::default()
    };
    for (name, query) in queries {
        let query = format!("{prologue}{query}");
        let ((rows, first), took) = median(9, || ask(data, &query, usize::MAX, options()));
        let result = match rows {
            _ if took >= PATIENCE => "stopped".to_owned(),
            1 => first,
            _ => format!("{rows} rows"),
        };
        table.set(name, format!("{} ({result})", shown(took)));
    }
    for (name, query, whole) in [
        (
            "longest wait to stop a join",
            "SELECT (COUNT(*) AS ?n) { ?a ?p ?b . ?c ?q ?d }",
            Some(Duration::from_secs(1)),
        ),
        (
            "longest wait to stop a sort",
            "SELECT ?s { ?s ?p ?o } ORDER BY ?o ?s",
            None,
        ),
        (
            "longest wait to stop a DISTINCT",
            "SELECT DISTINCT * { ?s ?p ?o }",
            None,
        ),
        (
            "longest wait to stop a group",
            "SELECT ?o (SAMPLE(?s) AS ?n) { ?s ?p ?o } GROUP BY ?o",
            None,
        ),
    ] {
        let whole = whole.unwrap_or_else(|| {
            let start = Instant::now();
            ask(data, query, usize::MAX, QueryOptions::default());
            start.elapsed()
        });
        let freed = Cell::new(Duration::ZERO);
        let longest = longest_wait(whole, |token| {
            let options = QueryOptions {
                cancellation: Some(token),
                ..QueryOptions::default()
            };
            let answer = data.read(View::Live).query(query, options);
            let Ok(Answer::Rows(mut found)) = answer.map(|answer| answer.answer) else {
                return Instant::now();
            };
            black_box(found.rows.by_ref().take_while(Result::is_ok).count());
            let ended = Instant::now();
            drop(found);
            freed.set(freed.get().max(ended.elapsed()));
            ended
        });
        let (longest, freed) = (shown(longest), shown(freed.get()));
        let text = format!(
            "{longest} (of {}), then {freed} to free its memory",
            shown(whole)
        );
        table.set(name, text);
    }
}

fn graphs(data: &IndexedDataset) -> Vec<GraphName> {
    let query = "SELECT ?g { GRAPH ?g {} }";
    let answer = data.read(View::Live).query(query, QueryOptions::default());
    let Ok(Answer::Rows(found)) = answer.map(|answer| answer.answer) else {
        panic!("a SELECT query");
    };
    let names = found.rows.filter_map(|row| match row.ok()?.pop()?? {
        Term::NamedNode(name) => Some(GraphName::from(name)),
        _ => None,
    });
    names.chain([GraphName::DefaultGraph]).collect()
}

/// In all graphs, read as one.
fn look_for_contradictions(table: &mut Table, data: &IndexedDataset, about: &str) {
    let graphs = graphs(data);
    let look = |token: Option<CancellationToken>| {
        let options = EntailmentOptions {
            graphs: graphs.clone(),
            cancellation: token,
            ..EntailmentOptions::default()
        };
        let answer = data.read(View::Live).contradictions(&options);
        answer.expect("a right question").found.len()
    };
    let (found, took) = median(5, || look(None));
    let name = format!("contradictions, {about}");
    table.set(&name, format!("{} ({found} found)", shown(took)));
    let longest = longest_wait(took, |token| {
        black_box(look(Some(token)));
        Instant::now()
    });
    let name = format!("longest wait to stop that, {about}");
    table.set(&name, shown(longest));
}

/// Cancels something at five times, and tells the longest time that it went on after that.
fn longest_wait(whole: Duration, run: impl Fn(CancellationToken) -> Instant) -> Duration {
    let wait = |part: f64| {
        let token = CancellationToken::new();
        std::thread::scope(|scope| {
            let stopper = scope.spawn(|| {
                std::thread::sleep(whole.mul_f64(part));
                let told = Instant::now();
                token.cancel();
                told
            });
            let ended = run(token.clone());
            ended.saturating_duration_since(stopper.join().expect("the stopper"))
        })
    };
    [0.1, 0.3, 0.5, 0.7, 0.9]
        .map(wait)
        .into_iter()
        .max()
        .expect("five waits")
}

fn load(text: &str, options: LoadOptions<'_>) -> Result<IndexedDataset, LoadError> {
    mere::load(
        RdfFormat::NQuads,
        text.as_bytes(),
        None,
        ContextCache::new(),
        options,
    )
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let memory = args
        .iter()
        .position(|arg| arg == "--memory")
        .map(|at| args.remove(at))
        .is_some();
    let file = args.iter().position(|arg| arg == "--file").map(|at| {
        args.remove(at);
        args.remove(at)
    });
    COUNTING.store(memory, Relaxed);
    let mut table = Table::default();
    if args.first().is_some_and(|arg| arg == "--vocabulary") {
        for classes in &args[1..] {
            table.sizes.push(format!("{classes} classes"));
            let text = made_up::with_classes(classes.parse().expect("a number of classes"));
            let data = load(&text, LoadOptions::default()).expect("N-Quads");
            table.set("statements", data.len().to_string());
            look_for_contradictions(&mut table, &data, "large vocabulary");
        }
        return table.print();
    }
    for millions in &args {
        let size = (millions.parse::<f64>().expect("millions of statements") * 1e6) as usize;
        let text = match file.as_deref() {
            None => made_up::nquads(size),
            Some("-") => first_lines(std::io::stdin().lock(), size),
            Some(path) => first_lines(
                BufReader::new(std::fs::File::open(path).expect("a file")),
                size,
            ),
        };
        eprintln!("{millions} million, {} of text", megabytes(text.len()));
        table.sizes.push(format!("{millions} million"));

        let before = HELD.load(Relaxed);
        MOST.store(before, Relaxed);
        let (start, sorting) = (Instant::now(), OnceLock::new());
        let data = load(
            &text,
            LoadOptions {
                progress: Some(&|progress| {
                    if let Progress::Sorting { .. } = progress {
                        sorting.get_or_init(Instant::now);
                    }
                }),
                ..LoadOptions::default()
            },
        );
        let data = data.expect("N-Quads");
        let took = start.elapsed();
        let sorting = sorting.get().map_or(Duration::ZERO, Instant::elapsed);
        if memory {
            table.set("text", megabytes(text.len()));
            table.set("dataset", megabytes(HELD.load(Relaxed) - before));
            table.set("of it, the index", megabytes(data.memory_bytes()));
            table.set("of it, the terms", megabytes(data.term_bytes()));
            table.set(
                "most while loading, without the text",
                megabytes(MOST.load(Relaxed) - before),
            );
            continue;
        }
        table.set("load", shown(took));
        table.set(
            "statements per second",
            format!("{:.0}", data.len() as f64 / took.as_secs_f64()),
        );
        table.set("of it, sorting", shown(sorting));
        match &file {
            None => queries(&mut table, &data, made_up::PROLOGUE, &made_up::QUERIES),
            Some(_) => queries(&mut table, &data, DBLP, &DBLP_QUERIES),
        }
        table.set("copy the dataset", shown(median(9, || data.clone()).1));
        look_for_contradictions(&mut table, &data, "as it is");
        drop(data);
        let vocabulary = file
            .as_ref()
            .map_or(made_up::VOCABULARY, |_| DBLP_VOCABULARY);
        let data = load(&(text.clone() + vocabulary), LoadOptions::default());
        look_for_contradictions(&mut table, &data.expect("N-Quads"), "with ranges");
        let longest = longest_wait(took, |token| {
            let stop = || token.is_cancelled();
            let stopped = load(
                &text,
                LoadOptions {
                    stop: Some(&stop),
                    ..LoadOptions::default()
                },
            );
            black_box(stopped.is_err());
            Instant::now()
        });
        table.set("longest wait to stop a load", shown(longest));
        let start = Instant::now();
        black_box(oxttl::NQuadsParser::new().for_slice(&text).count());
        table.set("only parse, on one core", shown(start.elapsed()));
    }
    table.print();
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
