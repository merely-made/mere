#![cfg(all(feature = "disk-index", not(target_arch = "wasm32")))]
use mere::query::disk::{DiskIndex, DiskOptions, RdfFormat};
use mere::query::{Answer, CancellationToken, Ended, IndexedDataset, View, sparql_on};
use oxrdfio::RdfParser;
use std::fs;

const DATA: &str = r#"<urn:a> <urn:p> <urn:b> .
<urn:a> <urn:p> <urn:b> .
<urn:b> <urn:p> "a"@en--ltr .
<urn:b> <urn:q> _:n <urn:g> .
_:n <urn:q> <<( <urn:a> <urn:p> <urn:b> )>> <urn:g> .
<urn:b> <urn:p> "05"^^<http://www.w3.org/2001/XMLSchema#integer> <urn:y> .
"#;

#[test]
fn a_snapshot_is_reusable_and_scans_match_the_resident_index() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("input.nq");
    let cache = dir.path().join("cache");
    fs::write(&input, DATA).unwrap();
    let open = || DiskIndex::open(&input, &cache, RdfFormat::NQuads, None, &Default::default());
    let held = IndexedDataset::from_quads(
        RdfParser::from_format(RdfFormat::NQuads)
            .for_slice(DATA.as_bytes())
            .map(|q| (q.unwrap(), true)),
    );
    for cold in [true, false] {
        let db = open().unwrap();
        assert_eq!(db.rebuilt(), cold);
        assert_eq!(db.statements(), 5);
        for query in [
            "SELECT * WHERE { ?s ?p ?o }",
            "SELECT * WHERE { GRAPH ?g { ?s ?p ?o } }",
            "SELECT * WHERE { GRAPH <urn:g> { <urn:b> <urn:q> ?n . ?n <urn:q> ?o } }",
            "SELECT * WHERE { ?s ?p <urn:b> . <urn:b> ?p ?o }",
            "SELECT * WHERE { GRAPH ?g { ?s <urn:p> ?o } FILTER(?o = 5) }",
            "SELECT * WHERE { ?s ?p <urn:missing> }",
            "ASK { GRAPH <urn:g> { ?s ?p ?o } }",
            "SELECT (COUNT(*) AS ?n) WHERE { GRAPH ?g { ?s ?p ?o } }",
        ] {
            let a = sparql_on(&held, query, View::Live, Default::default()).unwrap();
            let b = db
                .query(query, Default::default())
                .unwrap()
                .finish()
                .unwrap();
            assert_eq!(b.ended, Ended::Complete);
            let (av, mut ar) = a.table(ToString::to_string);
            let (bv, mut br) = b.table(ToString::to_string);
            ar.sort();
            br.sort();
            assert_eq!((av, ar), (bv, br), "{query}");
        }
    }
    fs::write(&input, "invalid").unwrap();
    assert!(open().is_err());
    fs::write(&input, DATA).unwrap();
    assert!(!open().unwrap().rebuilt());
    fs::write(&input, "<urn:c> <urn:p> <urn:b> .\n").unwrap();
    let db = open().unwrap();
    assert!(db.rebuilt());
    assert_eq!(db.statements(), 1);
    drop(db);
    fs::write(cache.join("mere-index.redb"), "obsolete").unwrap();
    assert!(open().unwrap().rebuilt());
    let token = CancellationToken::default();
    token.cancel();
    let opts = DiskOptions {
        cancellation: Some(token),
        ..Default::default()
    };
    assert!(DiskIndex::open(&input, &cache, RdfFormat::NQuads, None, &opts).is_err());
    let answer = open()
        .unwrap()
        .query("ASK { <urn:c> <urn:p> <urn:b> }", Default::default())
        .unwrap()
        .finish()
        .unwrap();
    assert!(matches!(answer.answer, Answer::Boolean(true)));
}

/// Run this process with a 160 MiB address-space limit. Every object is
/// distinct, so the term dictionary alone would exceed the limit in RAM.
#[test]
#[ignore = "writes a temporary 240 MiB dataset and local index"]
fn query_larger_than_memory() {
    use std::io::{BufWriter, Write};
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("scale.nt");
    let mut out = BufWriter::new(fs::File::create(&input).unwrap());
    let literal = "x".repeat(2048);
    for n in 0..120000 {
        writeln!(out, "<urn:s:{n}> <urn:p> \"{n}:{literal}\" .").unwrap();
    }
    out.flush().unwrap();
    drop(out);
    let opts = DiskOptions {
        cache_bytes: 12 * 1024 * 1024,
        ..Default::default()
    };
    for cold in [true, false] {
        let now = std::time::Instant::now();
        let db = DiskIndex::open(
            &input,
            &dir.path().join("cache"),
            RdfFormat::NTriples,
            None,
            &opts,
        )
        .unwrap();
        assert_eq!(db.rebuilt(), cold);
        assert_eq!(db.statements(), 120000);
        let query = "SELECT ?o WHERE { <urn:s:119999> <urn:p> ?o }";
        let answer = db
            .query(query, Default::default())
            .unwrap()
            .finish()
            .unwrap();
        let (_, rows) = answer.table(ToString::to_string);
        assert_eq!(rows, vec![vec![Some(format!("\"119999:{literal}\""))]]);
        println!(
            "input={} statements={} rebuilt={cold} open_and_lookup={:?}",
            fs::metadata(&input).unwrap().len(),
            db.statements(),
            now.elapsed()
        );
    }
}

#[test]
#[cfg(feature = "bundled-contexts")]
fn bundled_contexts_only_and_base_changes_are_not_cache_hits() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("input.jsonld");
    let open = |base: &str| {
        DiskIndex::open(
            &source,
            temp.path(),
            RdfFormat::from_extension("jsonld").unwrap(),
            Some(base),
            &Default::default(),
        )
    };
    fs::write(
        &source,
        r#"{"@context":"https://schema.org","@id":"item","name":"test"}"#,
    )
    .unwrap();
    for (base, fresh) in [
        ("https://one.test/", true),
        ("https://one.test/", false),
        ("https://two.test/", true),
    ] {
        let db = open(base).unwrap();
        assert_eq!(db.rebuilt(), fresh);
        let answer = db
            .query(
                &format!("ASK {{ <{base}item> ?p \"test\" }}"),
                Default::default(),
            )
            .unwrap()
            .finish()
            .unwrap();
        assert!(matches!(answer.answer, Answer::Boolean(true)));
    }
    fs::write(
        &source,
        r#"{"@context":"https://external.invalid/context","name":"no"}"#,
    )
    .unwrap();
    assert!(open("https://one.test/").is_err());
}

#[test]
fn a_different_dictionary_order_preserves_resource_and_statement_identity() {
    use mere::model::{ResourceNode, mint_local_statement_id};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("data.nt");
    let uuid = ResourceNode::for_term("urn:page").id();
    let id = mint_local_statement_id();
    let original = format!("<urn:page> <urn:statement> \"{id}\" .\n");
    let extra = "<urn:extra> <urn:other> <urn:term> .\n";
    for text in [format!("{original}{extra}"), format!("{extra}{original}")] {
        fs::write(&path, text).unwrap();
        let db = DiskIndex::open(
            &path,
            dir.path(),
            RdfFormat::NTriples,
            None,
            &Default::default(),
        )
        .unwrap();
        assert!(db.rebuilt());
        let answer = db
            .query(
                "SELECT ?resource ?id WHERE { ?resource <urn:statement> ?id }",
                Default::default(),
            )
            .unwrap()
            .finish()
            .unwrap();
        let (_, rows) = answer.table(|term| match term {
            oxrdf::Term::NamedNode(iri) => ResourceNode::for_term(iri.as_str()).id().to_string(),
            oxrdf::Term::Literal(literal) => literal.value().to_owned(),
            _ => panic!("unexpected identity term"),
        });
        assert_eq!(rows, vec![vec![Some(uuid.to_string()), Some(id.clone())]]);
    }
}
