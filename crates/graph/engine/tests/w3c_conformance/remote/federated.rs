use std::path::Path;

use mere::dataset::IndexedRead;
use mere::query::{
    Answer, Ended, Endpoint, Federated, FederatedOptions, View, services, sparql_federated_on,
};
use mere_test_suites::{assert_pinned, suite};
use oxrdf::{Dataset, Term, Variable};
use sparesults::QueryResultsFormat;

use super::grant;
use crate::judge::{Got, Rows, Table, judge, outcome};
use crate::manifest::{Entry, Index, MF, QT, iri_path, local, rel, test_base, walk};
use crate::rdfs::PIN;
use crate::report::{Outcome, Report};
use crate::sparql::{held, load_engine};
use crate::stand_in::{World, carried_out};

const FOLDER: &str = "sparql/sparql11/service";
const FORMATS: [QueryResultsFormat; 3] = [
    QueryResultsFormat::Json,
    QueryResultsFormat::Xml,
    QueryResultsFormat::Tsv,
];

/// The servers of a test, by their addresses.
fn servers(root: &Path, index: &Index, entry: &Entry) -> Vec<(String, Dataset)> {
    let action = index.objects(&entry.id, &format!("{MF}action"));
    let servers = index.objects(&action[0].to_string(), &format!("{QT}serviceData"));
    let server = |node: &Term| {
        let part = |name: &str| index.objects(&node.to_string(), &format!("{QT}{name}"));
        let [Term::NamedNode(address)] = &part("endpoint")[..] else {
            panic!("a server without an address");
        };
        let file = iri_path(&part("data")[0]).unwrap();
        let data = load_engine(root, &file, false).unwrap();
        (address.as_str().to_owned(), data)
    };
    servers.iter().map(server).collect()
}

/// Asks with a permission for the servers of the test, and for those that the query names. `sending` also gives
/// one for all values.
fn run(
    root: &Path,
    entry: &Entry,
    servers: &[(String, Dataset)],
    format: QueryResultsFormat,
    sending: bool,
) -> Result<(), String> {
    let query = &entry.parts["query"][0];
    let text = std::fs::read_to_string(query).map_err(|error| error.to_string())?;
    let here = entry
        .parts
        .get("data")
        .map_or(Ok(Dataset::new()), |files| {
            load_engine(root, &files[0], false)
        })?;
    let mut options = FederatedOptions::default();
    options.query.base_iri = Some(test_base(root, query));

    let listed = services(&text, options.query.base_iri.as_deref());
    let listed = listed.map_err(|error| error.to_string())?;
    let mut names: Vec<_> = servers.iter().map(|(name, _)| name.clone()).collect();
    for service in &listed {
        if let Endpoint::Named(name) = &service.endpoint {
            names.push(name.as_str().to_owned());
        }
    }
    let values = listed.iter().flat_map(|service| service.values.clone());
    let values: Vec<Variable> = values.filter(|_| sending).collect();
    let grants = names
        .iter()
        .map(|name| grant(name).with_values(values.clone()));
    options.grants = grants.collect();

    let held_there = servers
        .iter()
        .map(|(name, data)| (name.clone(), held(data)));
    let world = World::new(held_there, format);
    let read = IndexedRead::asserted(held(&here), View::Live);
    let step = sparql_federated_on(read, &text, options);
    let ready = step.and_then(|step| carried_out(step, &mut |request| world.send(request)));
    let ready: Federated = ready.map_err(|error| error.to_string())?;
    let answered = ready.answer().and_then(|answer| answer.finish());
    let answered = answered.map_err(|error| error.to_string())?;
    assert_eq!(answered.ended, Ended::Complete);
    let Answer::Rows(rows) = answered.answer else {
        return Err("no rows".to_owned());
    };
    let got = Got::Rows(Table {
        variables: rows
            .variables
            .iter()
            .map(|v| v.as_str().to_owned())
            .collect(),
        rows: rows.rows,
    });
    let expected = entry.result.as_deref().unwrap();
    judge(root, expected, &got, Rows::AnyOrder)
}

#[test]
#[ignore = "needs the W3C suites in paredros"]
fn w3c_federated_query() {
    let root = suite("rdf-tests");
    assert_pinned(&root, FOLDER, PIN);
    let manifest = root.join(FOLDER).join("manifest.ttl");
    let index = Index::load(&manifest).unwrap();
    let mut entries = Vec::new();
    walk(&manifest, &mut entries).unwrap();
    assert_eq!(entries.len(), 7);
    let mut report = Report::default();
    let mut wrong = Vec::new();
    for entry in &entries {
        let servers = servers(&root, &index, entry);
        let ways = FORMATS.map(|format| [(format, false), (format, true)]);
        let done = outcome(|| {
            for (format, sending) in ways.as_flattened() {
                run(&root, entry, &servers, *format, *sending)
                    .map_err(|why| format!("{format}, sending {sending}: {why}"))?;
            }
            Ok(())
        });
        let id = local(entry.id.trim_end_matches('>'));
        match &done {
            Outcome::Pass => {},
            Outcome::Fail(why) => wrong.push(format!("{id}: {why}")),
            Outcome::Skip(why) => wrong.push(format!("{id}: {why}")),
        }
        let folder = rel(&root, manifest.parent().unwrap());
        report.record("engine", &folder, "federated", &id, done);
    }
    report.print("sparql11-fed");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
