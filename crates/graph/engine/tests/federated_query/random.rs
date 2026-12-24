//! Random queries over random graphs. An evaluator that asks each server by itself, for all of its rows, has to
//! give the same answer.

use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};

use mere::acquire::remote::Grant;
use mere::query::{Endpoint, FederatedError, FederatedOptions, ServiceLimits, services};
use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::{select, subsequence};
use proptest::test_runner::TestRunner;
use sparesults::QueryResultsFormat;
use spargebra::SparqlParser;

use super::queries::{Group, Merged, Part, Text, VARIABLES, query};
use super::stand_in::World;
use super::{DOWN, ONE, PREFIXES, TWO, ask, at_once, dataset, grant};

const SERVERS: [&str; 3] = [ONE, TWO, DOWN];

fn statements(objects: &'static [&'static str]) -> impl Strategy<Value = String> {
    let subject = select(&[":a", ":b", ":c"][..]);
    let predicate = select(&[":p", ":p", ":q"][..]);
    let object = prop_oneof![2 => select(&[":a", ":b", "1"][..]), 1 => select(objects)];
    let one = (subject, predicate, object);
    let one = one.prop_map(|(s, p, o)| format!("{s} {p} {o} . "));
    let all = prop_oneof![vec(one.clone(), 0..6), vec(one, 6..24)];
    all.prop_map(|all| all.concat())
}

const HERE: &[&str] = &[":a", ":b", ":c", "1", "2", "1.0", "_:n"];
const THERE: &[&str] = &[":a", ":b", ":c", "1", "2", "1.0"];

fn here() -> impl Strategy<Value = String> {
    let servers = "<http://one.example/sparql>|<http://two.example/sparql>|1|:a";
    let at = select(servers.split('|').collect::<Vec<_>>());
    let at = prop_oneof![1 => Just("<http://one.example/sparql>"), 2 => at];
    let at = vec((select(&[":a", ":b", ":c"][..]), at), 0..4);
    let graphs = (statements(HERE), statements(HERE), statements(HERE), at);
    graphs.prop_map(|(a, g, h, at)| {
        let at: String = at.iter().map(|(s, o)| format!("{s} :at {o} . ")).collect();
        format!("{a} {at} :a {{ {g} {at} }} :b {{ {h} }}")
    })
}

struct Case {
    group: Group,
    merged: Merged,
    here: String,
    one: String,
    two: String,
    /// The variables whose values each server may see.
    grants: Vec<Vec<&'static str>>,
    rows_per_request: usize,
    format: QueryResultsFormat,
}

impl Case {
    fn text(&self, group: &[Part], whole: bool) -> String {
        let text = Text { group, whole }.to_string();
        let merged = self.merged.iter();
        merged.fold(text, |text, (name, other)| text.replace(name, other))
    }

    fn query(&self, whole: bool) -> String {
        format!("SELECT * {}", self.text(&self.group, whole))
    }

    /// Whether an `EXISTS` gives a value of its own to a variable from around it. W3C's draft leaves open what this
    /// means. `exists` is the text of the one around this group.
    fn rebinds(&self, group: &[Part], exists: Option<&str>) -> bool {
        group.iter().any(|part| match part {
            Part::Text(_) => {
                let text = self.text(std::slice::from_ref(part), false);
                let name = text.rsplit_once(" AS ");
                name.is_some_and(|(_, name)| {
                    let count = |text: &str| text.matches(&name[..2]).count();
                    exists.is_some_and(|exists| count(&self.query(false)) > count(exists))
                })
            },
            Part::Around(words, group) if words.ends_with("EXISTS") => {
                self.rebinds(group, Some(&self.text(group, false)))
            },
            Part::Around(_, group) | Part::Select(_, group, _) => self.rebinds(group, exists),
            Part::Union(a, b) => self.rebinds(a, exists) || self.rebinds(b, exists),
            Part::Service { group, .. } => self.rebinds(group, None),
        })
    }
}

impl fmt::Debug for Case {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{}", self.query(false))?;
        writeln!(
            f,
            "here: {}\none: {}\ntwo: {}",
            self.here, self.one, self.two
        )?;
        let rest = (&self.grants, self.rows_per_request, self.format);
        write!(f, "{rest:?}")
    }
}

fn case() -> impl Strategy<Value = Case> {
    let names = prop_oneof![2 => Just(VARIABLES.to_vec()), 1 => subsequence(&VARIABLES[..], 0..6)];
    let formats = [
        QueryResultsFormat::Json,
        QueryResultsFormat::Xml,
        QueryResultsFormat::Tsv,
    ];
    let data = (here(), statements(THERE), statements(THERE));
    let rest = (vec(names, 3), 1_usize..4, select(formats.to_vec()));
    (query(), data, rest).prop_map(|((group, merged), (mut here, one, two), rest)| {
        let (whole, own) = (false, &group);
        let text = Text { group: own, whole }.to_string();
        if text.contains("SILENT ?w") {
            // A blank node as a server can't be written in the text of the whole query.
            here = here.replace("_:n", ":b");
        }
        Case {
            group,
            merged,
            here,
            one,
            two,
            grants: rest.0,
            rows_per_request: rest.1,
            format: rest.2,
        }
    })
}

#[derive(Debug, Default)]
struct Counts {
    no_query: AtomicUsize,
    undefined: AtomicUsize,
    refused: AtomicUsize,
    compared: AtomicUsize,
    asking: AtomicUsize,
    sending: AtomicUsize,
    with_rows: AtomicUsize,
}

fn count(counter: &AtomicUsize, happened: bool) {
    counter.fetch_add(usize::from(happened), Ordering::Relaxed);
}

fn compare(case: &Case, counts: &Counts) -> Result<(), TestCaseError> {
    let whole = SparqlParser::new().parse_query(&format!("{PREFIXES} {}", case.query(true)));
    let Ok(whole) = whole else {
        count(&counts.no_query, true);
        return Ok(());
    };
    if case.rebinds(&case.group, None) {
        count(&counts.undefined, true);
        return Ok(());
    }
    let text = case.query(false);
    let servers = [(ONE, &case.one), (TWO, &case.two)];
    let servers = servers.map(|(name, data)| (name.to_owned(), dataset(data)));
    let world = World::new(servers, case.format);
    let grants = SERVERS.iter().zip(&case.grants);
    let grants: Vec<Grant> = grants.map(|(server, names)| grant(server, names)).collect();
    let options = FederatedOptions {
        grants,
        limits: ServiceLimits {
            rows_per_request: case.rows_per_request,
            ..ServiceLimits::default()
        },
        ..FederatedOptions::default()
    };
    let (rows, calls) = match ask(&world, &case.here, &text, options) {
        Ok(done) => done,
        Err(FederatedError::NotGranted(_) | FederatedError::Unsupported(_)) => {
            count(&counts.refused, true);
            return Ok(());
        },
        Err(error) => return Err(TestCaseError::fail(format!("{error} in {text}"))),
    };

    let expected = at_once(&world, &case.here, &whole)
        .map_err(|error| TestCaseError::fail(format!("{error} in {text}")))?;
    prop_assert_eq!(&rows, &expected, "{}", text);

    let listed = services(&format!("{PREFIXES} {text}"), None).unwrap();
    for call in &calls {
        let server = SERVERS
            .iter()
            .position(|name| *name == call.endpoint.as_str());
        let granted = &case.grants[server.unwrap()];
        prop_assert!(
            call.values
                .iter()
                .all(|name| granted.contains(&name.as_str()))
        );
        let known = listed.iter().any(|service| {
            let named = match &service.endpoint {
                Endpoint::Named(name) => *name == call.endpoint,
                Endpoint::Variable(_) => true,
            };
            named && call.values.iter().all(|name| service.values.contains(name))
        });
        prop_assert!(known, "{:?} is not in {:?}", call, listed);
    }
    count(&counts.compared, true);
    count(&counts.asking, calls.iter().any(|call| call.requests > 0));
    count(&counts.sending, calls.iter().any(|call| call.sent > 0));
    count(&counts.with_rows, !rows.is_empty());
    Ok(())
}

fn compare_all() {
    let counts = Counts::default();
    let config = ProptestConfig {
        failure_persistence: None,
        ..ProptestConfig::default()
    };
    let result = TestRunner::new(config).run(&case(), |case| compare(&case, &counts));
    println!("{counts:?}");
    if let Err(error) = result {
        panic!("{error}");
    }
    let shown = [&counts.compared, &counts.sending, &counts.with_rows];
    assert!(shown.iter().all(|count| count.load(Ordering::Relaxed) > 0));
}

#[test]
fn every_way_to_ask_gives_the_same_answer() {
    // Without optimizations, the parser needs a large stack for deep queries.
    let thread = std::thread::Builder::new().stack_size(64 << 20);
    thread.spawn(compare_all).unwrap().join().unwrap();
}
