use super::*;
use mere_test_surface::Surface;
use serde_json::json;

const PLAIN: Vocabulary = Vocabulary {
    prefix: "mere://kept/",
    class: "https://example.test/ns#Kept",
    body: "https://example.test/ns#record",
};

struct Rules;

impl Merging for Rules {
    fn validate(&self, records: &Records) -> Result<(), String> {
        match (records.0.get("item/a"), records.0.get("note/a")) {
            (None, Some(_)) => Err("a note has no item".into()),
            _ => Ok(()),
        }
    }

    fn both_changed(&self, key: &str, sides: Sides<'_>) -> Option<Option<Value>> {
        match key.split('/').next()? {
            "progress" => Some(sides.latest(Value::as_u64)),
            "queue" => Some(Some(sides.list().into())),
            _ => None,
        }
    }
}

fn records(pairs: &[(&str, Value)]) -> Records {
    let pairs = pairs.iter().cloned();
    Records(pairs.map(|(key, body)| (key.into(), body)).collect())
}

#[test]
fn records_round_trip_and_only_a_change_is_rewritten() {
    let mut graph = Surface::default();
    let mut wanted = records(&[
        ("item/a", json!({"b": 1, "a": [true]})),
        ("note/a", json!(1)),
    ]);
    PLAIN.write(&mut graph, &wanted).unwrap();
    assert_eq!(PLAIN.read(&graph).unwrap(), wanted);
    wanted.0.remove("note/a");
    wanted.0.insert("item/a".into(), json!({"a": [false]}));
    PLAIN.write(&mut graph, &wanted).unwrap();
    assert_eq!(PLAIN.read(&graph).unwrap(), wanted);
    let other = Vocabulary {
        prefix: "mere://other/",
        ..PLAIN
    };
    assert!(other.read(&graph).is_err(), "its records sit elsewhere");
}

#[test]
fn separate_changes_join_and_a_rule_settles_what_it_covers() {
    let base = records(&[("item/a", json!(1)), ("progress/a", json!(5))]);
    let (mut ours, mut theirs) = (base.clone(), base.clone());
    ours.0.insert("note/a".into(), json!("mine"));
    ours.0.insert("progress/a".into(), json!(9));
    theirs.0.insert("progress/a".into(), json!(7));
    let shared = std::slice::from_ref(&base);
    let merged = Rules.merge(shared, &ours, &theirs).unwrap();
    assert_eq!(merged, Rules.merge(shared, &theirs, &ours).unwrap());
    assert_eq!(merged.0["progress/a"], json!(9));
    assert_eq!(merged.0["note/a"], json!("mine"));
}

#[test]
fn a_list_changed_on_both_sides_keeps_additions_and_removals() {
    let queue = |items: Value| records(&[("queue", items)]);
    let base = queue(json!(["a", "b", "c"]));
    let (ours, theirs) = (queue(json!(["c", "a", "d"])), queue(json!(["a", "b", "e"])));
    let shared = std::slice::from_ref(&base);
    let merged = Rules.merge(shared, &ours, &theirs).unwrap();
    assert_eq!(merged, Rules.merge(shared, &theirs, &ours).unwrap());
    let mut held = merged.0["queue"].as_array().unwrap().clone();
    held.sort_by_key(canonical);
    assert_eq!(Value::from(held), json!(["a", "d", "e"]));
}

#[test]
fn a_clash_is_named_and_a_choice_keeps_the_rest_of_the_other_side() {
    let base = records(&[("item/a", json!(1)), ("item/b", json!(1))]);
    let (mut ours, mut theirs) = (base.clone(), base.clone());
    ours.0.insert("item/b".into(), json!(2));
    theirs.0.insert("item/b".into(), json!(3));
    theirs.0.insert("item/c".into(), json!(4));
    let shared = std::slice::from_ref(&base);
    let clash = Conflict::Records(["item/b".to_owned()].into());
    assert_eq!(Rules.merge(shared, &ours, &theirs), Err(clash));
    let kept = Rules.prefer(shared, &ours, &theirs);
    assert_eq!(kept.0["item/b"], json!(2));
    assert_eq!(kept.0["item/c"], json!(4));

    let (mut noted, mut removed) = (base.clone(), base.clone());
    noted.0.insert("note/a".into(), json!("mine"));
    removed.0.remove("item/a");
    let apart = Rules.merge(shared, &noted, &removed);
    assert!(matches!(apart, Err(Conflict::Together(_))));
    assert_eq!(Rules.prefer(shared, &noted, &removed), noted);
}
