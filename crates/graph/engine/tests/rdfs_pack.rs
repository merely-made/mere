#![cfg(feature = "query")]

use eidetic::pack::{Pin, compile_authored};
use eidetic::schema::TrustEnvelope;
use mere::dataset::{DerivedError, DerivedKey, IndexedDataset, View};
use mere::model::{
    AssertionWithdrawal, EdgePayload, PersistedResourceRecord, ResourceNode, ResourceStore,
    SemanticStatementSpec,
};
use mere::profile::load::{Limits, load_local_lens};
use mere::profile::owl2rl::OWL2_RL_RULE_SET;
use mere::profile::pack::decode;
use mere::profile::rdfs::{RDFS_PACK, RDFS_PACK_ID, RDFS_RULE_SET};
use mere::profile::resolve::{Offered, PackRef, PackSource};
use mere::profile::{RuleShapeSelection, load_local_rule_shape_selection};
use muniment::journal::Seq;
use oxrdf::{GraphName, NamedNode, Quad};

const LENS: &str = include_str!("fixtures/rdfs-lens.toml");
const RDFS: &str = "http://www.w3.org/2000/01/rdf-schema#";
const RDF_TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
const SUBPROPERTY: &str = "http://www.w3.org/2000/01/rdf-schema#subPropertyOf";

struct Local {
    pin: Pin,
    bytes: Vec<u8>,
}

impl PackSource for Local {
    fn offer(&self, id: &str) -> Vec<Offered> {
        if id != self.pin.id {
            return Vec::new();
        }
        vec![Offered {
            canonical: self.bytes.clone(),
            envelope: TrustEnvelope::self_asserted(),
            origin: eidetic::pack::Origin::Local,
        }]
    }

    fn handler_known(&self, _: &str) -> bool {
        false
    }
}

fn lens(text: &str) -> Vec<u8> {
    compile_authored(text).unwrap().1
}

fn selection(text: &str) -> RuleShapeSelection {
    load_local_rule_shape_selection(&lens(text), &Limits::default()).unwrap()
}

#[test]
fn rdfs_lens_selects_one_exact_pack_pin_in_both_loaders() {
    let source = LENS.replace("[lens.entail]", &format!("[lens]\nselect = [{{ pack = \"{RDFS_PACK_ID}\", version = \"0.2.0\" }}]\n\n[lens.entail]"));
    let limits = &Limits::default();
    let bytes = lens(&source);
    let local = Local {
        pin: decode("RDFS fixture lender", &bytes, limits).unwrap().pin,
        bytes,
    };
    let ordinary = load_local_lens(&PackRef::Pinned(local.pin.clone()), &local, limits).unwrap();
    let active = selection(&source);
    assert_eq!(ordinary.selection, active.shapes.profile.selection);
    assert_eq!(ordinary.lens.rules, [RDFS_RULE_SET]);
    let embedded = decode(RDFS_PACK_ID, RDFS_PACK, limits).unwrap();
    let [rule] = active.rules.as_slice() else {
        panic!("one RDFS rule set")
    };
    assert_eq!(rule.iri, RDFS_RULE_SET);
    assert_eq!(rule.declaring_pin, embedded.pin);
    assert_eq!(
        ordinary
            .selection
            .pins
            .iter()
            .filter(|pin| pin.pin == embedded.pin)
            .count(),
        1
    );
    assert_eq!(ordinary.selection.pins.last().unwrap().pin, local.pin);
    assert_eq!(
        rule.set,
        mere::rules::admit(
            include_str!("../src/profile/rdfs/rules.srl"),
            Some(RDFS_RULE_SET)
        )
        .unwrap()
    );
    println!(
        "RDFS pack multihash {:02x?}",
        embedded.pin.digest.0.to_multihash_bytes()
    );
    println!(
        "RDFS rules {} axioms, {} rules",
        rule.set.data().len(),
        rule.set.rules().len()
    );

    let disabled = LENS.replace("rdfs = true", "rdfs = false");
    let off = selection(&disabled);
    assert!(off.rules.is_empty());
    assert!(
        off.shapes
            .profile
            .selection
            .pins
            .iter()
            .all(|pin| pin.pin.id != RDFS_PACK_ID)
    );
    let explicit_dependency = selection(&source.replace("rdfs = true", "rdfs = false"));
    assert!(explicit_dependency.rules.is_empty());
    assert!(
        explicit_dependency
            .shapes
            .profile
            .selection
            .pins
            .iter()
            .any(|pin| pin.pin == embedded.pin)
    );
    let owl = selection(&disabled.replace("owl2-rl = false", "owl2-rl = true"));
    let [active] = owl.rules.as_slice() else {
        panic!("one OWL 2 RL rule set")
    };
    assert_eq!(active.iri, OWL2_RL_RULE_SET);
    assert!(owl.shapes.profile.lens.entail.owl2_rl);
    let both = selection(&LENS.replace("owl2-rl = false", "owl2-rl = true"));
    let sets: Vec<_> = both.rules.iter().map(|rule| rule.iri.as_str()).collect();
    assert_eq!(sets, [RDFS_RULE_SET, OWL2_RL_RULE_SET]);
}

fn quad(s: &str, p: &str, o: &str) -> Quad {
    Quad::new(
        NamedNode::new(s.to_owned()).unwrap(),
        NamedNode::new(p.to_owned()).unwrap(),
        NamedNode::new(o.to_owned()).unwrap(),
        GraphName::DefaultGraph,
    )
}

#[test]
fn rdfs_closure_lifts_types_and_relationships_under_the_enabled_lens() {
    let data = r#"
        @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
        <urn:A> rdfs:subClassOf <urn:B> .
        <urn:B> rdfs:subClassOf <urn:C> .
        <urn:p> rdfs:subPropertyOf <urn:q> .
        <urn:q> rdfs:subPropertyOf <urn:r> .
        <urn:r> rdfs:domain <urn:A> ; rdfs:range <urn:Target> .
        <urn:i> <urn:p> <urn:j> .
    "#;
    let asserted = mere::parse_turtle(data, None).unwrap();
    let selected = selection(LENS);
    let facts = mere::rules::evaluate(&asserted, &selected.rules[0].set).unwrap();
    let checks = [
        (
            quad("urn:A", &format!("{RDFS}subClassOf"), "urn:C"),
            "rdfs11",
        ),
        (quad("urn:p", SUBPROPERTY, "urn:r"), "rdfs5"),
        (quad("urn:i", "urn:r", "urn:j"), "rdfs7"),
        (quad("urn:i", RDF_TYPE, "urn:A"), "rdfs2"),
        (quad("urn:j", RDF_TYPE, "urn:Target"), "rdfs3"),
        (quad("urn:i", RDF_TYPE, "urn:C"), "rdfs9"),
    ];
    for (expected, method) in checks {
        assert!(
            facts.iter().any(|fact| fact.quad == expected
                && fact.support.method.as_str() == format!("{RDFS_PACK_ID}#{method}")),
            "{expected}, {method}"
        );
        assert!(!asserted.quads(View::Live).any(|quad| quad == expected));
    }
    let no_entailment = selection(&LENS.replace("rdfs = true", "rdfs = false"));
    assert!(no_entailment.rules.is_empty());
    assert!(
        !asserted
            .quads(View::Live)
            .any(|q| q == quad("urn:i", RDF_TYPE, "urn:C"))
    );
    assert!(
        !facts
            .iter()
            .any(|fact| fact.quad == quad("urn:j", "urn:p", "urn:i"))
    );
}

fn held_edge(
    store: &mut ResourceStore,
    a: &ResourceNode,
    b: &ResourceNode,
    predicate: &str,
) -> (EdgePayload, String) {
    let mut payload = EdgePayload::new();
    let claim = payload.assert_semantic_statement(SemanticStatementSpec {
        predicate: predicate.into(),
        provenance_iri: Some("urn:test:author".into()),
        ..Default::default()
    });
    assert!(
        store
            .replace_edges(a.id(), b.id(), vec![payload.clone()])
            .is_some()
    );
    (payload, claim.statement_id)
}

#[test]
fn withdrawal_at_a_new_cursor_removes_one_rdfs_proof_route() {
    let selected = selection(LENS);
    let rules = &selected.rules[0].set;
    let mut store = ResourceStore::new();
    let [a, b, p, q, r, z] = ["urn:a", "urn:b", "urn:p", "urn:q", "urn:r", "urn:z"]
        .map(ResourceNode::from_canonical_iri);
    for node in [&a, &b, &p, &q, &r, &z] {
        assert!(
            store
                .put_record(
                    node.id(),
                    PersistedResourceRecord {
                        canonical_iri: node.canonical_iri().to_owned(),
                        facets: vec![]
                    }
                )
                .is_some()
        );
    }
    held_edge(&mut store, &a, &b, "urn:p");
    let (mut edge, statement) = held_edge(&mut store, &p, &q, SUBPROPERTY);
    held_edge(&mut store, &p, &r, SUBPROPERTY);
    held_edge(&mut store, &q, &z, SUBPROPERTY);
    held_edge(&mut store, &r, &z, SUBPROPERTY);

    let mut dataset = IndexedDataset::for_graph_at(&*store, Seq(1));
    let key = DerivedKey {
        cursor: Seq(1),
        rule_digest: rules.digest().0,
    };
    mere::rules::materialize(&mut dataset, key, rules).unwrap();
    let conclusion = quad("urn:a", "urn:z", "urn:b");
    let left = quad("urn:p", SUBPROPERTY, "urn:q");
    let right = quad("urn:p", SUBPROPERTY, "urn:r");
    let view = dataset.derived_view(&key).unwrap();
    assert_eq!(view.supports(&conclusion).len(), 1);
    let routes = view.routes(&conclusion, usize::MAX).unwrap().supports;
    assert_eq!(routes.len(), 2);
    assert_eq!(
        routes.iter().filter(|s| s.premises.contains(&left)).count(),
        1
    );
    assert_eq!(
        routes
            .iter()
            .filter(|s| s.premises.contains(&right))
            .count(),
        1
    );
    assert!(edge.withdraw_semantic_statement(
        &statement,
        AssertionWithdrawal {
            at_ms: Some(2),
            by: Some("urn:test:author".into())
        }
    ));
    assert!(store.replace_edges(p.id(), q.id(), vec![edge]).is_some());
    dataset.refresh_at(&*store, Seq(2), &[]);
    assert_eq!(
        dataset.derived_view(&key).unwrap_err(),
        DerivedError::StaleRevision
    );
    let current = DerivedKey {
        cursor: Seq(2),
        ..key
    };
    mere::rules::materialize(&mut dataset, current, rules).unwrap();
    let view = dataset.derived_view(&current).unwrap();
    let remaining = view.supports(&conclusion);
    assert_eq!(remaining.len(), 1);
    assert_eq!(
        view.routes(&conclusion, usize::MAX).unwrap().supports,
        remaining
    );
    assert!(remaining[0].premises.contains(&right));
    assert!(!remaining[0].premises.contains(&left));
}

#[test]
fn rdfs_citation_alignment_can_supply_schema_to_the_default_input_graph() {
    let selected = selection(LENS);
    let to = "http://purl.org/spar/cito/cites";
    let authored = quad(
        "urn:article",
        "https://mere.computer/ns/rel#summarizes",
        "urn:source",
    );
    let expected = quad("urn:article", to, "urn:source");
    let schema = mere::profile::vocab::vocabulary_alignment_quads();
    let named = IndexedDataset::from_quads(
        schema
            .iter()
            .cloned()
            .chain([authored.clone()])
            .map(|quad| (quad, true)),
    );
    assert!(
        !mere::rules::evaluate(&named, &selected.rules[0].set)
            .unwrap()
            .iter()
            .any(|fact| fact.quad == expected)
    );
    let merged = IndexedDataset::from_quads(
        schema
            .into_iter()
            .map(|mut schema| {
                schema.graph_name = GraphName::DefaultGraph;
                schema
            })
            .chain([authored])
            .map(|quad| (quad, true)),
    );
    let facts = mere::rules::evaluate(&merged, &selected.rules[0].set).unwrap();
    let fact = facts.iter().find(|fact| fact.quad == expected).unwrap();
    assert!(
        fact.support
            .premises
            .iter()
            .any(|quad| quad.predicate.as_str() == SUBPROPERTY)
    );
}

#[test]
fn rdfs_container_axioms_follow_the_finite_input_vocabulary() {
    let data = r#"
        @prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
        <urn:list> rdf:_17 <urn:member> .
        rdf:_19 <urn:p> rdf:_23 .
        <urn:list> rdf:_01 <urn:other> .
    "#;
    let input = mere::parse_turtle(data, None).unwrap();
    let selected = selection(LENS);
    let facts = mere::rules::evaluate(&input, &selected.rules[0].set).unwrap();
    let rdf = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
    let membership = format!("{RDFS}ContainerMembershipProperty");
    let member_type = |term| quad(&format!("{rdf}_{term}"), RDF_TYPE, &membership);
    for number in ["1", "17", "19", "23"] {
        assert!(facts.iter().any(|fact| fact.quad == member_type(number)));
    }
    for number in ["01", "24"] {
        assert!(!facts.iter().any(|fact| fact.quad == member_type(number)));
    }
    let propagated = quad("urn:list", &format!("{RDFS}member"), "urn:member");
    assert!(facts.iter().any(|fact| fact.quad == propagated));
}

#[test]
fn rdfs_named_scope_keeps_schema_premises_and_refuses_a_different_key() {
    use mere::rules::{EvalOptions, RuleEvalError, RuleGraphScope, materialize_scoped};
    let input = mere::parse_trig(r#"
        <urn:target> { <urn:article> <urn:headline> <urn:title> }
        <urn:schema> { <urn:headline> <http://www.w3.org/2000/01/rdf-schema#subPropertyOf> <urn:heading> }
        <urn:unrelated> { <urn:heading> <http://www.w3.org/2000/01/rdf-schema#subPropertyOf> <urn:leak> }
    "#, None).unwrap();
    let named = |name| GraphName::NamedNode(NamedNode::new(name).unwrap());
    let cursor = Seq(11);
    let mut index =
        IndexedDataset::from_quads_at(input.quads(View::Live).map(|q| (q, true)), cursor);
    let selected = selection(LENS);
    let rules = &selected.rules[0].set;
    let scope = RuleGraphScope {
        target: named("urn:target"),
        schema: vec![named("urn:schema")],
    };
    let key = scope.key(rules, cursor);
    let unadmitted = RuleGraphScope {
        target: scope.target.clone(),
        schema: vec![],
    };
    assert_ne!(unadmitted.key(rules, cursor), key);
    assert!(matches!(
        materialize_scoped(&mut index, key, rules, &unadmitted, &EvalOptions::default()),
        Err(RuleEvalError::DigestMismatch)
    ));
    materialize_scoped(&mut index, key, rules, &scope, &EvalOptions::default()).unwrap();
    let conclusion = Quad {
        graph_name: scope.target.clone(),
        ..quad("urn:article", "urn:heading", "urn:title")
    };
    let derived = index.derived_view(&key).unwrap();
    let support = derived.supports(&conclusion);
    assert!(support.iter().any(|s| {
        s.method.as_str().ends_with("#rdfs7")
            && s.premises
                .iter()
                .any(|q| q.graph_name == named("urn:schema"))
            && s.premises.iter().any(|q| q.graph_name == scope.target)
    }));
    assert!(
        !derived
            .quads()
            .any(|q| q.subject == conclusion.subject && q.predicate.as_str() == "urn:leak")
    );
    assert!(!index.quads(View::Live).any(|q| q == conclusion));
    materialize_scoped(
        &mut index,
        unadmitted.key(rules, cursor),
        rules,
        &unadmitted,
        &EvalOptions::default(),
    )
    .unwrap();
    assert_eq!(
        index.derived_view(&key).unwrap_err(),
        DerivedError::Unavailable
    );
}

fn hex_digest(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for byte in bytes {
        write!(&mut out, "{byte:02x}").unwrap();
    }
    out
}

#[test]
fn both_rdfs_digests_are_exact() {
    for (text, old) in [
        (include_str!("../src/profile/rdfs/rules.srl"), false),
        (include_str!("../src/profile/rdfs/rules-0.1.0.srl"), true),
    ] {
        let set = mere::rules::admit(text, Some(RDFS_RULE_SET)).unwrap();
        let digest = hex_digest(&set.digest().0.to_multihash_bytes());
        assert_eq!(
            digest,
            if old {
                "1e20c25c244251c3bd4f0892a43d9b1f617336bd3518135a8811391537c9a5e60d7a"
            } else {
                "1e201735fe14797f422bb9a5faa5be07c753e605b98b45ebf408cc5c79acc9ca5fdc"
            }
        );
    }
}

#[test]
fn triple_terms_are_propositions_only_in_the_new_pack() {
    let data = mere::parse_turtle(
        "<urn:record> <urn:value> <<( <urn:s> <urn:p> <<( <urn:x> <urn:q> <urn:y> )>> )>> .",
        None,
    )
    .unwrap();
    let earlier = LENS.replace(
        "[lens.entail]",
        &format!("[lens]\nselect = [{{ pack = \"{RDFS_PACK_ID}\", version = \"0.1.0\" }}]\n\n[lens.entail]"),
    );
    for (lens, bytes, count) in [
        (earlier.as_str(), mere::profile::rdfs::RDFS_PACK_01, 0),
        (LENS, RDFS_PACK, 2),
    ] {
        let selected = selection(lens);
        let active = &selected.rules[0];
        let pin = decode(RDFS_PACK_ID, bytes, &Limits::default()).unwrap().pin;
        assert_eq!(active.declaring_pin, pin);
        let expected = if count == 0 {
            "1e20d66501ec2284c47a7e6fc37b25e7b277bf2dd01e907b7ec8379cf20833565944"
        } else {
            "1e20efe5ba2ddb77bc5fd65b9264098a03a7589bcf371b4caf719793b41c14266e23"
        };
        assert_eq!(
            hex_digest(pin.digest.0.to_multihash_bytes().as_ref()),
            expected
        );
        let closure = mere::rules::Closure::run(
            &data,
            &active.set,
            &Default::default(),
            &Default::default(),
            None,
        )
        .unwrap();
        let terms: Vec<_> = closure.propositions().collect();
        assert_eq!(terms.len(), count);
        for property in ["urn:p", "urn:q"] {
            assert_eq!(
                closure.quads().any(|q| q
                    == quad(
                        property,
                        RDF_TYPE,
                        "http://www.w3.org/1999/02/22-rdf-syntax-ns#Property"
                    )),
                count > 0
            );
            assert!(!closure.quads().any(|q| q.predicate.as_str() == property));
            assert_eq!(
                terms
                    .iter()
                    .filter(|(term, _)| term.predicate.as_str() == property)
                    .count(),
                usize::from(count > 0)
            );
        }
        assert!(!closure.quads().any(|q| {
            q.predicate
                .as_str()
                .starts_with("urn:mere:sparql-rl:working:")
        }));
    }
}

#[test]
fn a_saved_implicit_selection_reopens_only_at_its_original_pins() {
    use mere::profile::load::reopen_local_selection;
    use mere::profile::rdfs::RDFS_PACK_01;
    let limits = Limits::default();
    let bytes = lens(LENS);
    let mut record = selection(LENS).shapes.profile.selection;
    for pack in [RDFS_PACK, RDFS_PACK_01] {
        let pin = decode(RDFS_PACK_ID, pack, &limits).unwrap().pin;
        record
            .pins
            .iter_mut()
            .find(|p| p.pin.id == RDFS_PACK_ID)
            .unwrap()
            .pin = pin.clone();
        let mut expected = record.to_canonical().unwrap();
        for read_rules in [true, false] {
            let reopened = reopen_local_selection(&bytes, &expected, read_rules, &limits).unwrap();
            assert_eq!(reopened.shapes.profile.selection, record);
            if read_rules {
                assert_eq!(reopened.rules[0].declaring_pin, pin);
            } else {
                assert!(reopened.rules.is_empty());
            }
        }
        expected[0] ^= 1;
        assert!(reopen_local_selection(&bytes, &expected, true, &limits).is_err());
    }
}
