use oxrdf::Quad;

use super::*;
use crate::dataset::DerivedSupport;

const PREMISE: &str = "<urn:a> <urn:knows> <urn:b> .";

fn quads(text: &str) -> Vec<Quad> {
    crate::parse_nquads(text, None)
        .unwrap()
        .quads(View::Live)
        .collect()
}

fn statement(name: &str) -> String {
    format!("<{name}> <{RDF_REIFIES}> <<( <urn:a> <urn:knows> <urn:b> )>> .\n")
}

fn dataset(live: &str, withdrawn: &str) -> IndexedDataset {
    let live = quads(live).into_iter().map(|quad| (quad, true));
    let withdrawn = quads(withdrawn).into_iter().map(|quad| (quad, false));
    IndexedDataset::from_quads(live.chain(withdrawn))
}

fn fact() -> DerivedFact {
    DerivedFact {
        quad: quads("<urn:b> <urn:knows> <urn:a> .").remove(0),
        support: DerivedSupport {
            method: NamedNode::new_unchecked("urn:rule:symmetric"),
            premises: quads(PREMISE),
        },
    }
}

#[test]
fn a_promotion_names_its_rule_and_every_statement_of_its_premises() {
    let asserter = NamedNode::new_unchecked("urn:person:me");
    let held = [PREMISE, "\n", &statement("urn:s:1"), &statement("urn:s:2")].concat();
    let data = dataset(&held, &statement("urn:s:0"));
    let made = data
        .promotion(&fact(), Some("1".into()), &asserter, Some(5))
        .unwrap();
    assert_eq!(made.basis.method.unwrap().iri, "urn:rule:symmetric");
    assert_eq!(made.basis.evidence, ["urn:s:1", "urn:s:2"]);
    assert_eq!(made.provenance_iri.as_deref(), Some("urn:person:me"));

    let unnamed = dataset(PREMISE, "").promotion(&fact(), None, &asserter, None);
    assert!(matches!(unnamed, Err(PromotionError::UnnamedPremise(_))));
}

#[test]
fn a_promotion_is_flagged_only_when_a_premise_has_no_statement_left() {
    let promoted = NamedNode::new_unchecked("urn:s:promoted");
    let from = |source: &str| format!("{promoted} <{PROV_WAS_DERIVED_FROM}> <{source}> .\n");
    let basis = [from("urn:s:1"), from("urn:s:2"), from("urn:page")].concat();
    let [one, two] = ["urn:s:1", "urn:s:2"].map(statement);

    let both = dataset(&[&basis, &*one, &two].concat(), "");
    assert!(both.withdrawn_basis(&promoted).is_empty());
    let left = dataset(&[&basis, &*two].concat(), &one);
    assert!(left.withdrawn_basis(&promoted).is_empty());
    let none = dataset(&basis, &[&*one, &two].concat());
    assert_eq!(none.withdrawn_basis(&promoted).len(), 2);
}
