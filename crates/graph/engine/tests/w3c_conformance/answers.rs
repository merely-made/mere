//! The engine's own interface: it answers a query, and each writer's document is read back.

use std::path::Path;

use mere::formats::RdfFormat;
use mere::query::{
    Answer, AnswerFormat, Answered, Ended, IndexedDataset, QueryOptions, QueryResultsFormat, View,
    sparql_on, write_answer,
};
use spargebra::SparqlParser;

use crate::judge::{Got, Rows, judge, outcome, read_results};
use crate::manifest::{Entry, test_base};
use crate::rdf::{Fmt, engine_parse};
use crate::report::Outcome;
use crate::sparql::{Case, held, load_engine, query_case};

/// The formats that keep every kind of term.
const ROWS: [QueryResultsFormat; 3] = [
    QueryResultsFormat::Json,
    QueryResultsFormat::Xml,
    QueryResultsFormat::Tsv,
];

const GRAPHS: [(RdfFormat, Fmt); 4] = [
    (RdfFormat::Turtle, Fmt::Turtle),
    (RdfFormat::NTriples, Fmt::NTriples),
    (RdfFormat::TriG, Fmt::TriG),
    (RdfFormat::NQuads, Fmt::NQuads),
];

fn answer(root: &Path, case: &Case, data: &IndexedDataset) -> Result<Answered, String> {
    let options = QueryOptions {
        base_iri: Some(test_base(root, &case.query)),
        ..QueryOptions::default()
    };
    let answered = sparql_on(data, &case.text, View::Live, options).map_err(|e| e.to_string())?;
    match answered.ended {
        Ended::Complete => Ok(answered),
        ended => Err(format!("{ended:?} without a limit")),
    }
}

fn written(answered: &Answered, format: AnswerFormat) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    write_answer(answered, format, &mut bytes).map_err(|e| format!("{format}: {e}"))?;
    Ok(bytes)
}

pub(crate) fn evaluate(root: &Path, case: &Case, data: &IndexedDataset) -> Outcome {
    outcome(|| {
        let answered = answer(root, case, data)?;
        let res = &case.result;
        let query = SparqlParser::new()
            .with_base_iri(&test_base(root, &case.query))
            .map_err(|e| e.to_string())?
            .parse_query(&case.text)
            .map_err(|e| e.to_string())?;
        let rows = Rows::of(&query, case.reduced);
        let results: &[_] = match answered.answer {
            Answer::Rows(_) => &ROWS,
            Answer::Boolean(_) => &ROWS[..2],
            Answer::Graph(_) => {
                for (format, fmt) in GRAPHS {
                    let bytes = written(&answered, AnswerFormat::Graph(format))?;
                    let got = engine_parse(fmt, &bytes, "http://unused.example/")
                        .map_err(|e| format!("{format} does not read back: {e}"))?;
                    judge(root, res, &Got::Graph(got), rows)?;
                }
                &[]
            },
        };
        for &format in results {
            let bytes = written(&answered, AnswerFormat::Results(format))?;
            let got = read_results(format, &bytes)
                .map_err(|e| format!("{format} does not read back: {e}"))?;
            judge(root, res, &got, rows).map_err(|e| format!("{format}: {e}"))?;
        }
        Ok(())
    })
}

/// Compares the text, with the rows in any order and any labels for the blank nodes. A file whose
/// lines end in LF accepts CRLF.
pub(crate) fn csv(root: &Path, e: &Entry) -> Outcome {
    let case = match query_case(root, e, load_engine) {
        Ok(case) => case,
        Err(out) => return out,
    };
    outcome(|| {
        let answered = answer(root, &case, &held(&case.data))?;
        let bytes = written(&answered, AnswerFormat::Results(QueryResultsFormat::Csv))?;
        let mut got = String::from_utf8(bytes).map_err(|e| e.to_string())?;
        let want = std::fs::read_to_string(&case.result).map_err(|e| e.to_string())?;
        if !want.contains("\r\n") {
            got = got.replace("\r\n", "\n");
        }
        if lines(&got) == lines(&want) {
            Ok(())
        } else {
            Err(format!("got {got:?}, want {want:?}"))
        }
    })
}

/// Sorted, with a number in place of each blank node's label.
fn lines(text: &str) -> Vec<String> {
    let mut lines: Vec<_> = text.split_inclusive('\n').collect();
    if let Some(rows) = lines.get_mut(1..) {
        rows.sort_unstable();
    }
    let mut labels = Vec::new();
    let mut numbered = |field: &str| {
        let label = field.trim_end();
        if !label.starts_with("_:") {
            return field.to_owned();
        }
        let known = labels.iter().position(|l| *l == label);
        let number = known.unwrap_or_else(|| {
            labels.push(label.to_owned());
            labels.len() - 1
        });
        field.replace(label, &format!("_:{number}"))
    };
    lines
        .into_iter()
        .map(|line| {
            line.split(',')
                .map(&mut numbered)
                .collect::<Vec<_>>()
                .join(",")
        })
        .collect()
}
