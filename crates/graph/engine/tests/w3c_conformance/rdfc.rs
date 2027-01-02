use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use oxrdf::{Dataset, Quad};
use oxrdfcanon::{
    CanonicalizationAlgorithm, CanonicalizationError, CanonicalizationHashAlgorithm,
    RdfCanonicalizer,
};
use oxttl::NQuadsParser;

use crate::manifest::{Entry, Index, local, rel};
use crate::report::{Outcome, Report};

const RDFC: &str = "https://w3c.github.io/rdf-canon/tests/vocab#";
const POISON_BOX: Duration = Duration::from_secs(10);

fn read_quads(path: &Path) -> Result<Vec<Quad>, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    NQuadsParser::new()
        .for_slice(&bytes)
        .map(|q| q.map_err(|e| e.to_string()))
        .collect()
}

fn library(
    quads: &[Quad],
    sha384: bool,
    negative: bool,
) -> Result<(String, BTreeMap<String, String>), CanonicalizationError> {
    let dataset: Dataset = quads.iter().cloned().collect();
    let hash_algorithm = if sha384 {
        CanonicalizationHashAlgorithm::Sha384
    } else {
        CanonicalizationHashAlgorithm::Sha256
    };
    let algorithm = CanonicalizationAlgorithm::Rdfc1_0 { hash_algorithm };
    let mut processor = RdfCanonicalizer::new(algorithm);
    if negative {
        // Use the same budget as the upstream test runner, only for the poison input.
        processor = processor.with_complexity_limit(1_000);
    }
    let issued = processor
        .canonicalize_dataset_blank_nodes(quads.iter())?
        .iter()
        .map(|(a, b)| (a.as_str().to_owned(), b.as_str().to_owned()))
        .collect();
    let mut lines: Vec<String> = processor
        .canonicalize_dataset(dataset.iter())?
        .map(|q| format!("{q} .\n"))
        .collect();
    lines.sort_unstable();
    Ok((lines.concat(), issued))
}

fn engine(quads: &[Quad], sha384: bool) -> Result<mere::Canonical, mere::CanonError> {
    let options = mere::CanonOptions {
        hash: if sha384 {
            mere::CanonHash::Sha384
        } else {
            mere::CanonHash::Sha256
        },
        ..Default::default()
    };
    mere::canonicalize_quads(quads, &options)
}

fn score<T>(got: Result<T, String>, ok: impl FnOnce(&T) -> bool, why: &str) -> Outcome {
    match got {
        Ok(v) if ok(&v) => Outcome::Pass,
        Ok(_) => Outcome::Fail(why.into()),
        Err(err) => Outcome::Fail(format!("refused: {err}")),
    }
}

pub(crate) fn run_rdfc(root: &Path, entries: &[Entry], report: &mut Report) -> Result<(), String> {
    let (mut max_calls, mut max_perms, mut refusal) = (0usize, 0usize, None::<std::time::Duration>);
    let manifest_path = root.join("tests/manifest.ttl");
    let index = Index::load(&manifest_path)?;
    let manifest = rel(root, manifest_path.parent().unwrap_or(root));
    for e in entries {
        let id = local(&e.id);
        let kind = e.kinds.first().map(String::as_str).unwrap_or("");
        let category = match kind {
            "RDFC10EvalTest" => "eval",
            "RDFC10MapTest" => "map",
            "RDFC10NegativeEvalTest" => "negative",
            _ => "other",
        };
        let both = |report: &mut Report, out: Outcome| {
            for layer in ["library", "engine"] {
                report.record(layer, &manifest, category, &id, out.clone());
            }
        };
        let Some(action) = e.action.as_ref().filter(|_| category != "other") else {
            both(report, Outcome::Skip("unrecognised test type"));
            continue;
        };
        let sha384 = index
            .objects(&e.id, &format!("{RDFC}hashAlgorithm"))
            .iter()
            .any(|t| matches!(t, oxrdf::Term::Literal(l) if l.value() == "SHA384"));
        let quads = match read_quads(action) {
            Ok(q) => q,
            Err(err) => {
                both(report, Outcome::Fail(format!("input: {err}")));
                continue;
            },
        };
        let want = e.result.as_ref().map(|r| {
            std::fs::read_to_string(r)
                .map(|t| t.replace("\r\n", "\n"))
                .map_err(|e| e.to_string())
        });
        let (lib, eng) = match (category, want) {
            ("negative", _) => {
                let boxed = |run: fn(&[Quad], bool) -> Outcome| {
                    let owned = quads.clone();
                    let (tx, rx) = std::sync::mpsc::channel();
                    std::thread::spawn(move || {
                        let _ = tx.send(run(&owned, sha384));
                    });
                    match rx.recv_timeout(POISON_BOX) {
                        Ok(outcome) => outcome,
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Outcome::Fail(format!(
                            "not refused: still running after {}s",
                            POISON_BOX.as_secs()
                        )),
                        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                            Outcome::Fail("canonicalizer did not return".into())
                        },
                    }
                };
                let lib = boxed(|q, h| match library(q, h, true) {
                    Err(CanonicalizationError::TooComplex) => Outcome::Pass,
                    Err(e) => Outcome::Fail(e.to_string()),
                    Ok(_) => Outcome::Fail("completed: not refused".into()),
                });
                let started = std::time::Instant::now();
                let eng = boxed(|q, h| match engine(q, h) {
                    Err(
                        mere::CanonError::HndqCallLimitExceeded(_)
                        | mere::CanonError::PermutationLimitExceeded(_),
                    ) => Outcome::Pass,
                    Err(e) => Outcome::Fail(e.to_string()),
                    Ok(_) => Outcome::Fail("completed: not refused".into()),
                });
                if matches!(eng, Outcome::Pass) {
                    refusal = Some(started.elapsed());
                }
                (lib, eng)
            },
            ("eval", Some(Ok(want))) => (
                score(
                    library(&quads, sha384, false)
                        .map(|v| v.0)
                        .map_err(|e| e.to_string()),
                    |g| *g == want,
                    "canonical N-Quads differ",
                ),
                score(
                    engine(&quads, sha384).map_err(|e| e.to_string()),
                    |c| {
                        max_calls = max_calls.max(c.hndq_calls);
                        max_perms = max_perms.max(c.permutations);
                        c.nquads == want
                    },
                    "canonical N-Quads differ",
                ),
            ),
            ("map", Some(Ok(want))) => {
                let want: BTreeMap<String, String> = match serde_json::from_str(&want) {
                    Ok(m) => m,
                    Err(err) => {
                        both(report, Outcome::Fail(format!("map: {err}")));
                        continue;
                    },
                };
                (
                    score(
                        library(&quads, sha384, false)
                            .map(|v| v.1)
                            .map_err(|e| e.to_string()),
                        |g| *g == want,
                        "issued identifiers differ",
                    ),
                    score(
                        engine(&quads, sha384).map_err(|e| e.to_string()),
                        |c| c.issued == want,
                        "issued identifiers differ",
                    ),
                )
            },
            _ => {
                both(
                    report,
                    Outcome::Fail("expected result missing or unreadable".into()),
                );
                continue;
            },
        };
        report.record("library", &manifest, category, &id, lib);
        report.record("engine", &manifest, category, &id, eng);
    }
    println!(
        "RDFC	max_hndq_calls	{max_calls}	max_permutations	{max_perms}	budget	{}	{}	poison_refusal_ms	{}",
        mere::DEFAULT_MAX_HNDQ_CALLS,
        mere::DEFAULT_MAX_PERMUTATIONS,
        refusal.map_or_else(|| "none".to_owned(), |d| d.as_millis().to_string()),
    );
    Ok(())
}
