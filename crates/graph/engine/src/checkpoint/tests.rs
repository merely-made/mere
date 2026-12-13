// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use super::*;

#[test]
fn imported_assertions_withdraw_independently_without_editing_history() {
    use crate::model::{AssertionWithdrawal, SemanticData, SemanticStatement};
    let input = format!(
        r#"<urn:doc> <urn:link> <urn:peer> .
<urn:mere:statement:a> <{RDF_REIFIES}> <<( <urn:doc> <urn:link> <urn:peer> )>> .
<urn:mere:statement:b> <{RDF_REIFIES}> <<( <urn:doc> <urn:link> <urn:peer> )>> .
<urn:mere:statement:a> <{PROV_WAS_ATTRIBUTED_TO}> <urn:alice> .
<urn:mere:statement:b> <{PROV_WAS_ATTRIBUTED_TO}> <urn:bob> .
"#
    );
    let original = Context::import_rdf(&input, Syntax::NQuads, scope()).unwrap();
    let frozen = Context::decode(&original.encode().unwrap()).unwrap();
    let exported = frozen.export_rdf(Syntax::TriG).unwrap();
    let received = Context::import_rdf(&exported, Syntax::TriG, scope()).unwrap();
    let imported = crate::from_quads(received.quads().iter().cloned(), "checkpoint-test").unwrap();
    assert_eq!(imported.edges.len(), 2);
    let mut bucket = SemanticData::default();
    for edge in imported.edges {
        bucket.statements.push(SemanticStatement {
            statement_id: edge.statement_id.unwrap(),
            predicate: edge.predicate,
            label: edge.label,
            basis: edge.basis,
            graph_scope: edge.graph_scope,
            provenance_iri: edge.provenance_iri,
            first_asserted_ms: edge.first_asserted_ms,
            asserted_at_ms: edge.asserted_at_ms,
            withdrawn: edge.withdrawn,
        });
    }
    assert!(bucket.withdraw_statement(
        "a",
        AssertionWithdrawal {
            at_ms: Some(42),
            by: Some("urn:alice".into())
        }
    ));
    let kept = bucket.held_statements().next().unwrap();
    assert_eq!(kept.statement_id, "b");
    assert_eq!(kept.provenance_iri.as_deref(), Some("urn:bob"));
    assert_eq!(bucket.held_statements().count(), 1);
    assert_eq!(original, frozen);

    let mut history = scope();
    history.history = true;
    let old = format!(
        "<urn:mere:statement:old> <{RDF_REIFIES}> <<( <urn:doc> <urn:past> <urn:peer> )>> <{ASSERTION_HISTORY_GRAPH_IRI}> .\n"
    );
    assert!(Context::import_rdf(&old, Syntax::NQuads, scope()).is_err());
    let retired = Context::import_rdf(&old, Syntax::NQuads, history).unwrap();
    let index = Context::decode(&retired.encode().unwrap())
        .unwrap()
        .dataset();
    assert_eq!(index.quads(View::Live).count(), 0);
    assert_eq!(index.quads(View::History).count(), 1);
}
fn scope() -> Scope {
    Scope {
        domain: "personal".into(),
        revision: "session/9/digest".into(),
        selection: "document".into(),
        history: false,
        vocabularies: BTreeSet::new(),
    }
}
fn fixture() -> String {
    format!(
        r#"<urn:doc> <urn:ref> _:p .
_:p <urn:title> "titre"@fr--ltr <urn:ctx> .
_:p <urn:number> "01"^^<http://www.w3.org/2001/XMLSchema#integer> <urn:ctx> .
_:p <urn:link> _:other <urn:ctx> .
_:other <urn:link> _:p _:p .
<urn:mere:statement:a> <{RDF_REIFIES}> <<( _:p <urn:link> _:other )>> <urn:ctx> .
<urn:mere:statement:b> <{RDF_REIFIES}> <<( _:p <urn:link> _:other )>> <urn:ctx> .
<urn:mere:statement:a> <{PROV_WAS_ATTRIBUTED_TO}> <urn:alice> <urn:ctx> .
<urn:mere:statement:b> <{PROV_WAS_ATTRIBUTED_TO}> <urn:bob> <urn:ctx> .
<urn:mention> <urn:claims> <<( _:p <urn:sees> <<( _:other <urn:unasserted> _:p )>> )>> .
"#
    )
}
fn check(c: &Context) {
    assert_eq!(c.rows.len(), 10);
    assert_eq!(
        c.rows
            .iter()
            .filter(|q| q.predicate.as_str() == RDF_REIFIES)
            .count(),
        2
    );
    let p = c
        .rows
        .iter()
        .find(|q| q.predicate.as_str() == "urn:ref")
        .unwrap()
        .object
        .clone();
    let Term::BlankNode(p) = p else { panic!() };
    assert!(c.graphs.contains(&GraphName::BlankNode(p.clone())));
    for q in &c.rows {
        match q.predicate.as_str() {
            "urn:link" if q.graph_name.is_blank_node() => {
                assert_eq!(q.object, Term::BlankNode(p.clone()))
            },
            RDF_REIFIES => {
                let Term::Triple(t) = &q.object else { panic!() };
                assert_eq!(t.subject, NamedOrBlankNode::BlankNode(p.clone()));
            },
            "urn:claims" => {
                let Term::Triple(t) = &q.object else { panic!() };
                let Term::Triple(n) = &t.object else { panic!() };
                assert_eq!(n.object, Term::BlankNode(p.clone()));
            },
            "urn:number" => assert!(q.object.to_string().contains("\"01\"")),
            "urn:title" => assert!(q.object.to_string().contains("@fr--ltr")),
            _ => {},
        }
    }
}

#[test]
fn exchange_preserves_dataset_scope_and_graph_inventory() {
    let c = Context::import_rdf(&fixture(), Syntax::NQuads, scope()).unwrap();
    check(&c);
    let bytes = c.encode().unwrap();
    assert_eq!(Context::decode(&bytes).unwrap(), c);
    assert_eq!(
        Context::new(scope(), [], c.rows.iter().rev().cloned())
            .unwrap()
            .encode()
            .unwrap(),
        bytes
    );
    assert!(Context::decode(&bytes[..bytes.len() - 1]).is_err());
    assert!(Context::decode(&[bytes.as_slice(), &[0]].concat()).is_err());
    for syntax in [Syntax::TriG, Syntax::NQuads] {
        let wire = c.export_rdf(syntax).unwrap();
        // An independent consumer parses the complete document, with no
        // knowledge of our per-line profile, inventory or freshening pass.
        let format = match syntax {
            Syntax::TriG => oxrdfio::RdfFormat::TriG,
            Syntax::NQuads => oxrdfio::RdfFormat::NQuads,
        };
        let parsed = oxrdfio::RdfParser::from_format(format)
            .for_slice(wire.as_bytes())
            .collect::<Result<HashSet<_>, _>>()
            .unwrap();
        assert_eq!(parsed, c.rows.iter().cloned().collect::<HashSet<_>>());
        let other = Context::import_rdf(&wire, syntax, scope()).unwrap();
        assert_ne!(other, c, "fresh blank scope");
        check(&other);
        #[cfg(feature = "query")]
        {
            let join = "SELECT ?n WHERE { <urn:doc> <urn:ref> ?p . GRAPH <urn:ctx> { ?p <urn:number> ?n ; <urn:link> ?o } GRAPH ?p { ?o <urn:link> ?p } }";
            let run = |ctx: &Context| {
                crate::query::sparql_on(
                    &ctx.dataset(),
                    join,
                    View::Live,
                    crate::model::CoverageNote::default(),
                )
                .unwrap()
                .rows
            };
            assert_eq!(run(&c).len(), 1);
            assert_eq!(run(&c), run(&other));
        }
    }
    let trig = c.export_rdf(Syntax::TriG).unwrap() + "<urn:empty> { }\n";
    let empty = Context::import_rdf(&trig, Syntax::TriG, scope()).unwrap();
    assert_eq!(empty.graphs.len(), 4);
    assert!(empty.export_rdf(Syntax::NQuads).is_err());
    assert!(
        empty
            .export_rdf(Syntax::TriG)
            .unwrap()
            .contains("<urn:empty> { }")
    );
}

#[test]
fn one_hop_has_both_contributions_but_not_the_peers_body() {
    let input = fixture()
        + &format!(
            r#"<urn:peer> <urn:incoming> <urn:doc> .
<urn:peer> <{}> "Peer" .
<urn:peer> <urn:body> "secret" .
"#,
            crate::RDFS_LABEL
        );
    let c = Context::import_rdf(&input, Syntax::NQuads, scope()).unwrap();
    let Term::BlankNode(p) = c
        .rows
        .iter()
        .find(|q| q.predicate.as_str() == "urn:ref")
        .unwrap()
        .object
        .clone()
    else {
        panic!()
    };
    let selection = Selection {
        endpoints: HashSet::from([p.into(), NamedNode::new_unchecked("urn:doc").into()]),
        identity_predicates: HashSet::from([NamedNode::new_unchecked(crate::RDFS_LABEL)]),
    };
    let index = c.dataset();
    let kept = selection.capture(&index, scope(), |_| true).unwrap();
    let rdf = kept.export_rdf(Syntax::NQuads).unwrap();
    for included in ["urn:incoming", "Peer", "urn:alice", "urn:bob"] {
        assert!(rdf.contains(included))
    }
    assert!(!rdf.contains("secret"));
    assert!(
        selection
            .capture(&index, scope(), |q| q.predicate.as_str()
                != PROV_WAS_ATTRIBUTED_TO)
            .is_err()
    );
    assert!(
        Context::import_rdf(
            &input.replace("statement:b", "statement:a"),
            Syntax::NQuads,
            scope()
        )
        .is_err()
    );
}
