//! Many cores find what one does, in the same order and with the same proofs.

use std::collections::{BTreeSet, HashSet};

use oxrdf::{GraphName, NamedNode, Quad};

use super::closure::Closure;
use super::{EvalOptions, RuleGraphScope};
use crate::dataset::{DerivedFact, IndexedDataset, Random};
use crate::profile::load::Limits;
use crate::profile::load_local_rule_shape_selection;
use crate::rules::{ValidatedRuleSet, admit};

const LENS: &str = include_str!("../../../tests/fixtures/rdfs-lens.toml");
const ONE_CORE: usize = usize::MAX;

const RULES: &str = r#"
    PREFIX : <urn:t:>
    PREFIX w: <urn:mere:sparql-rl:working:>
    PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
    RULE :start { ?x :r ?y } WHERE { ?x :p ?y }
    RULE :far { ?x :r ?z . ?z :back ?x } WHERE { ?x :r ?y . ?y :r ?z }
    RULE :self { ?x :r ?x } WHERE { ?x :q ?y }
    RULE :three { ?x :third ?z } WHERE { ?x :p ?y . ?y ?any ?w . ?w :q ?z }
    RULE :apart { ?x :apart ?y } WHERE { ?x :r ?y . ?y ?any ?x FILTER(!sameTerm(?x, ?y)) }
    RULE :named { ?x :named ?z } WHERE { ?x ?y ?z FILTER(STRENDS(STR(?z), "1") || isLiteral(?z)) }
    RULE :less { ?x :less ?y } WHERE { ?x :r ?y FILTER(STR(?x) < STR(?y)) }
    RULE :like { ?x :like ?y } WHERE { ?x :p ?y FILTER(isIRI(?y) && REGEX(STR(?y), "t:n[1-4]$")) }
    RULE :held { ?x :held ?y } WHERE GROUND { ?x :r ?y }
    RULE :mark { ?x w:mark ?y } WHERE { ?x :q ?y }
    RULE :marked { ?x :marked ?y } WHERE { ?x w:mark ?y . ?y :r ?x }
    RULE :quote { ?x :says <<( ?x :q ?y )>> } WHERE { ?x :q ?y }
    RULE :unquote { ?y :said ?x } WHERE { ?z :says <<( ?x :q ?y )>> }
    RULE :absent { ?x :lonely ?y } WHERE { ?x :p ?y NOT { ?y :r ?z . ?z :r ?x } }
    RULE :after { ?x :alone true } WHERE { ?x :lonely ?y NOT { ?w :lonely ?x } }
"#;

fn pack(lens: &str) -> ValidatedRuleSet {
    let bytes = eidetic::pack::compile_authored(lens).unwrap().1;
    let mut selected = load_local_rule_shape_selection(&bytes, &Limits::default()).unwrap();
    selected.rules.pop().unwrap().set
}

fn owl() -> ValidatedRuleSet {
    let lens = LENS.replace("rdfs = true", "rdfs = false");
    pack(&lens.replace("owl2-rl = false", "owl2-rl = true"))
}

fn random_quads(random: &mut Random, count: usize, nodes: u64, words: &[&str]) -> Vec<Quad> {
    let node = |random: &mut Random| match random.below(nodes + words.len() as u64 / 3) {
        node if node < nodes => format!("urn:t:n{node}"),
        word => words[(word - nodes) as usize].to_owned(),
    };
    let quads = (0..count).map(|_| {
        let ends = [node(random), node(random)].map(NamedNode::new_unchecked);
        let predicate = words[random.below(words.len() as u64) as usize];
        let predicate = NamedNode::new_unchecked(predicate.to_owned());
        let [subject, object] = ends;
        Quad::new(subject, predicate, object, GraphName::DefaultGraph)
    });
    quads.collect()
}

fn dataset<'a>(quads: impl IntoIterator<Item = &'a Quad>) -> IndexedDataset {
    IndexedDataset::from_quads(quads.into_iter().map(|quad| (quad.clone(), true)))
}

fn run(
    data: &IndexedDataset,
    rules: &ValidatedRuleSet,
    piece: usize,
    max_statements: Option<usize>,
) -> Result<Closure, String> {
    let options = EvalOptions {
        max_statements,
        ..EvalOptions::default()
    };
    let scope = RuleGraphScope::default();
    let closure = Closure::run_in_pieces(data, rules, &scope, &options, None, piece);
    closure.map_err(|error| error.to_string())
}

fn facts(closure: &Closure) -> Vec<DerivedFact> {
    closure.facts().collect()
}

/// Runs both, with limits too, and then takes the same edits through both.
fn agree(rules: &ValidatedRuleSet, words: &[&str], seeds: std::ops::Range<u64>, sizes: [usize; 3]) {
    for seed in seeds {
        let mut random = Random((seed + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let size = sizes[seed as usize % 3];
        let quads = random_quads(&mut random, size, 3 + size as u64 / 4, words);
        let data = dataset(&quads);
        let mut one = run(&data, rules, ONE_CORE, None).unwrap();
        let wanted = facts(&one);
        let held: HashSet<_> = quads.iter().collect();
        let new = wanted
            .iter()
            .filter(|fact| !held.contains(&fact.quad))
            .count();
        for piece in [1, 3, 8] {
            let mut many = run(&data, rules, piece, None).unwrap();
            assert!(facts(&many) == wanted, "seed {seed}, pieces of {piece}");
            for limit in [new / 2, new.saturating_sub(1), new, new + 1] {
                let limit = Some(held.len() + limit);
                let one = run(&data, rules, ONE_CORE, limit).map(|closure| facts(&closure));
                let many = run(&data, rules, piece, limit).map(|closure| facts(&closure));
                assert!(
                    many == one,
                    "seed {seed}, pieces of {piece}, at most {limit:?}"
                );
            }
            if piece == [1, 3, 8][seed as usize / 3 % 3] {
                let mut held: BTreeSet<_> = quads.iter().map(ToString::to_string).collect();
                for step in 0..4 {
                    let toggled = random_quads(&mut random, 1 + step * 2, 3, words);
                    let is_held = |quad: &&Quad| held.contains(&quad.to_string());
                    let (gone, come): (Vec<_>, Vec<_>) = toggled.iter().partition(is_held);
                    for quad in &gone {
                        held.remove(&quad.to_string());
                    }
                    held.extend(come.iter().map(ToString::to_string));
                    let options = EvalOptions::default();
                    let apply = |closure: Closure| {
                        let edited = closure.apply(
                            gone.iter().copied(),
                            come.iter().copied(),
                            &options,
                            None,
                        );
                        let (closure, mut changes) = edited.unwrap();
                        changes.added.sort_by_cached_key(ToString::to_string);
                        changes.removed.sort_by_cached_key(ToString::to_string);
                        (closure, changes)
                    };
                    let (after_one, by_one) = apply(one);
                    let (after_many, by_many) = apply(many);
                    assert_eq!(by_many, by_one, "seed {seed}, step {step}");
                    (one, many) = (after_one, after_many);
                    assert!(facts(&many) == facts(&one), "seed {seed}, step {step}");
                }
                one = run(&data, rules, ONE_CORE, None).unwrap();
            }
        }
    }
}

const WORDS: [&str; 3] = ["urn:t:p", "urn:t:q", "urn:t:r"];

#[test]
fn many_cores_do_what_one_does() {
    agree(&admit(RULES, None).unwrap(), &WORDS, 0..18, [3, 12, 30]);
}

#[test]
fn many_cores_do_what_one_does_for_the_packs() {
    const RDFS: &str = "http://www.w3.org/2000/01/rdf-schema#";
    const OWL: &str = "http://www.w3.org/2002/07/owl#";
    let rdf_type = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
    let rdfs =
        ["subClassOf", "subPropertyOf", "domain", "range"].map(|name| format!("{RDFS}{name}"));
    let owl2 = [
        "TransitiveProperty",
        "SymmetricProperty",
        "inverseOf",
        "sameAs",
        "equivalentClass",
    ];
    let owl2 = owl2.map(|name| format!("{OWL}{name}"));
    let mut words: Vec<_> = rdfs.iter().map(String::as_str).collect();
    words.extend([rdf_type, "urn:t:n0", "urn:t:n1"]);
    agree(&pack(LENS), &words, 0..3, [6, 14, 30]);
    words.splice(0..0, owl2.iter().map(String::as_str));
    agree(&owl(), &words, 0..3, [6, 12, 20]);
}
