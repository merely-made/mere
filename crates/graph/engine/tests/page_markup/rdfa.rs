use std::collections::BTreeMap;
use std::path::Path;

use mere::ContextCache;
use mere::acquire::markup::{
    HostLanguage, ReadOptions, processor_graph, read, vocabulary_expansion,
};
use mere::acquire::page_claims::{ClaimIssue, PageClaimDiagnostic, PageClaims, Syntax};
use oxrdf::{Dataset, GraphName, Quad, Term, Triple};
use spareval::{QueryEvaluator, QueryResults};
use spargebra::SparqlParser;

use crate::tree::Tree;
use crate::{canonical, check, manifest, suite, turtle};

const ROOT: &str = "http://rdfa.info/test-suite/test-cases/";

const VERSIONS: [&str; 5] = [
    "rdfa1.1",
    "rdfa1.1-lite",
    "rdfa1.1-proc",
    "rdfa1.1-role",
    "rdfa1.1-vocab",
];

const LANGUAGES: [&str; 8] = [
    "html5",
    "html5-invalid",
    "html4",
    "xhtml5",
    "xhtml5-invalid",
    "xhtml1",
    "svg",
    "xml",
];

/// Tests whose Turtle is wrong, in every language. 0281 and 0282 use a prefix that they do not
/// declare. 0280 has another subject than its own query, and 0295, all tests on one page, still has
/// the results of tests that changed.
const WRONG_GRAPHS: [&str; 4] = ["0280", "0281", "0282", "0295"];

/// <https://github.com/rdfa/rdfa.github.io/tree/main/test-suite>
///
/// Each test has an ASK query, which decides. It also has all its statements in Turtle, which is a
/// stricter comparison.
#[test]
#[ignore = "needs the RDFa test suite"]
fn w3c_rdfa() {
    let Some(folder) = suite("rdfa.github.io") else {
        return;
    };
    let vocabulary = std::fs::read_to_string(folder.join("vocabs/rdfa-test.html")).unwrap();
    let vocabulary = claims(
        &Tree::html(&vocabulary),
        "http://rdfa.info/vocabs/rdfa-test",
        &ReadOptions::default(),
    );
    let folder = folder.join("test-suite/test-cases");
    let mut results: BTreeMap<String, Vec<_>> = BTreeMap::new();
    let groups = LANGUAGES
        .iter()
        .flat_map(|language| VERSIONS.map(|version| format!("{version}/{language}")));
    for group in groups {
        let entries = folder.join(&group).join("manifest.ttl");
        if !entries.is_file() {
            continue;
        }
        for (name, entry) in manifest(&entries, ROOT) {
            let test = Test::new(&folder, &entry, &vocabulary);
            let mut add = |what: &str, result: Result<(), String>| {
                let group = results.entry(format!("{group} {what}")).or_default();
                group.push((name.clone(), result));
            };
            add("query", test.query());
            if test.positive && !test.processor && !WRONG_GRAPHS.contains(&name.as_str()) {
                add("graph", test.graph());
            }
        }
    }
    check("rdfa11", results);
}

fn claims(tree: &Tree, page: &str, options: &ReadOptions) -> PageClaims {
    let options = ReadOptions {
        syntaxes: vec![Syntax::Rdfa],
        roles: true,
        ..options.clone()
    };
    read(tree, page, &ContextCache::new(), &options)
}

fn quads(claims: PageClaims) -> impl Iterator<Item = Quad> {
    claims.blocks.into_iter().flat_map(|block| block.quads)
}

struct Test {
    page: String,
    positive: bool,
    query: String,
    expected: Result<Vec<Triple>, String>,
    found: Vec<Quad>,
    processor: bool,
}

impl Test {
    fn new(folder: &Path, entry: &BTreeMap<String, Vec<Term>>, vocabulary: &PageClaims) -> Self {
        let address = |property: &str| match entry[property].as_slice() {
            [Term::NamedNode(address)] => address.as_str().to_owned(),
            other => panic!("{property}: {other:?}"),
        };
        let path = |address: &str| folder.join(address.strip_prefix(ROOT).expect("a test file"));
        let file = |path: &Path| {
            std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        };
        let asks_for = |parameter: &str| {
            let parameters = entry.get("queryParam").into_iter().flatten();
            parameters
                .filter_map(|value| match value {
                    Term::Literal(value) => Some(value.value()),
                    _ => None,
                })
                .any(|value| value.contains(parameter))
        };
        let page = address("action");
        let processor = asks_for("rdfagraph=processor");
        let source = file(&path(&page));
        let html = page.ends_with(".html");
        let options = ReadOptions {
            warnings: processor,
            host_language: if html || page.contains("/xhtml5") {
                HostLanguage::Html
            } else if page.contains("/xhtml1/") {
                HostLanguage::Xhtml1
            } else {
                HostLanguage::Xml
            },
            ..ReadOptions::default()
        };
        let tree = if html {
            Ok(Tree::html(&source))
        } else {
            Tree::xml(&source)
        };
        let mut claims = match tree {
            Ok(tree) => claims(&tree, &page, &options),
            // The host parses the page, so an error in that is the host's to report.
            Err(message) => PageClaims {
                blocks: Vec::new(),
                diagnostics: vec![PageClaimDiagnostic {
                    order: 0,
                    message,
                    syntax: Syntax::Rdfa,
                    issue: ClaimIssue::Error,
                }],
            },
        };
        if asks_for("vocab_expansion=true") {
            let vocabulary = quads(vocabulary.clone());
            let expanded = vocabulary_expansion(&claims, vocabulary, options.limits);
            claims.blocks.extend(expanded.expect("few statements"));
        }
        let result = path(&address("result"));
        Self {
            positive: entry["type"].iter().any(|kind| {
                matches!(kind, Term::NamedNode(kind) if kind.as_str().ends_with("PositiveEvaluationTest"))
            }),
            query: file(&result.with_extension("sparql")),
            expected: turtle(&result, &page),
            found: if processor {
                processor_graph(&claims.diagnostics, time::OffsetDateTime::UNIX_EPOCH)
            } else {
                quads(claims).collect()
            },
            page,
            processor,
        }
    }

    fn query(&self) -> Result<(), String> {
        let parsed = SparqlParser::new().with_base_iri(&self.page).unwrap();
        let parsed = parsed.parse_query(&self.query);
        let parsed = parsed.map_err(|error| format!("{error}\n{}", self.query))?;
        let data: Dataset = self.found.iter().cloned().collect();
        let evaluator = QueryEvaluator::new();
        let answer = match evaluator.prepare(&parsed).execute(&data) {
            Ok(QueryResults::Boolean(answer)) => answer,
            Ok(_) => return Err(format!("not an ASK query\n{}", self.query)),
            Err(error) => return Err(error.to_string()),
        };
        if answer == self.positive {
            return Ok(());
        }
        let found: Vec<_> = self.found.iter().map(ToString::to_string).collect();
        let found = found.join("\n");
        Err(format!("the answer is {answer}\n{}\n{found}\n", self.query))
    }

    fn graph(&self) -> Result<(), String> {
        let expected = self.expected.as_ref().map_err(Clone::clone)?;
        let expected = expected.iter().cloned();
        let expected = canonical(
            expected
                .map(|t| t.in_graph(GraphName::DefaultGraph))
                .collect(),
        );
        let found = canonical(self.found.iter().cloned().collect());
        if found == expected {
            return Ok(());
        }
        Err(format!("\n{found}\ninstead of\n{expected}\n"))
    }
}
