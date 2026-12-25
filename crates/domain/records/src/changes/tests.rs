use super::*;
use mere_test_surface::Surface;
use serde_json::json;

const KEPT: Vocabulary = Vocabulary {
    prefix: "mere://kept/",
    class: "https://example.test/ns#Kept",
    body: "https://example.test/ns#record",
};

/// A note names its item, and an item is a number.
struct Notes;

impl ByRecord for Notes {
    fn check(
        &self,
        key: &str,
        _: Option<&Value>,
        is: Option<&Value>,
        look: &Look<'_>,
    ) -> Result<(), Fault> {
        match (key.split_once('/'), is) {
            (Some(("note", _)), Some(item)) => {
                let item = item.as_str().ok_or("a note names no item")?;
                look.one(&format!("item/{item}"))?
                    .ok_or("a note has no item")?;
            },
            (Some(("item", _)), Some(item)) => {
                item.as_u64().ok_or("an item is not a number")?;
            },
            (Some(("item", item)), None) => {
                if look.under("note/")?.any(|(_, named)| named == item) {
                    return Err("an item was removed from under its note".into());
                }
            },
            _ => {},
        }
        Ok(())
    }
}

impl Merging for Notes {
    fn validate(&self, records: &Records) -> Result<(), String> {
        check_all(self, records)
    }

    fn by_record(&self) -> Option<&dyn ByRecord> {
        Some(self)
    }
}

/// The same rules, only ever given everything.
struct Whole;

impl Merging for Whole {
    fn validate(&self, records: &Records) -> Result<(), String> {
        Notes.validate(records)
    }
}

fn next(state: &mut u64) -> usize {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    (*state >> 24) as usize
}

fn edited(records: &Records, state: &mut u64) -> Records {
    let mut records = records.clone();
    for _ in 0..=next(state) % 3 {
        let (n, item) = (next(state) % 6, next(state) % 6);
        match next(state) % 8 {
            0 => drop(records.0.remove(&format!("item/{n}"))),
            1 | 2 => drop(records.0.remove(&format!("note/{n}"))),
            3 => drop(records.0.insert(format!("item/{n}"), json!("wrong"))),
            4 | 5 => drop(records.0.insert(format!("item/{n}"), json!(item))),
            _ => drop(
                records
                    .0
                    .insert(format!("note/{n}"), json!(item.to_string())),
            ),
        }
    }
    records
}

#[test]
fn a_save_is_judged_the_same_whole_and_by_its_changes() {
    let (mut held, mut state) = (Records::default(), 7);
    let (mut accepted, mut refused) = (0, 0);
    for _ in 0..3_000 {
        let wanted = edited(&held, &mut state);
        let verdict = judged_both_ways(&KEPT, &Notes, &held, &wanted);
        assert_eq!(verdict, judged_both_ways(&KEPT, &Whole, &held, &wanted));
        match verdict {
            Ok(()) => {
                held = wanted;
                accepted += 1;
            },
            Err(_) => refused += 1,
        }
    }
    assert!(accepted > 500 && refused > 500, "{accepted}, {refused}");
}

#[test]
fn a_graphs_changes_are_only_what_differs_and_a_check_asks_for_what_it_needs() {
    let mut graph = Surface::default();
    let mut records = Records::default();
    records.put("item/1".into(), json!(1)).unwrap();
    records.put("item/2".into(), json!(2)).unwrap();
    KEPT.write(&mut graph, &records).unwrap();
    let before = graph.clone();
    records.put("note/1".into(), json!("2")).unwrap();
    KEPT.write(&mut graph, &records).unwrap();
    let changed = changes(Some(&before), &graph);
    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0].iri, "mere://kept/note/1");
    let (is, wanted) = (changed[0].is.as_ref().unwrap(), &json!("2"));
    let wanted = KEPT.show("note/1", wanted).unwrap();
    assert!(crate::same_record(&is.record, &wanted.record));
    let wanted = vec![Wanted::One("mere://kept/item/2".into())];
    let first = KEPT.check(&Notes, &changed, &Found::default()).unwrap();
    assert_eq!(first, Answer::More(wanted.clone()));
    let shown = find(&graph, &wanted);
    assert_eq!(shown.len(), 1);
    let found = Found {
        asked: wanted,
        shown,
    };
    assert_eq!(
        KEPT.check(&Notes, &changed, &found).unwrap(),
        Answer::Accepted
    );
}

#[test]
fn a_changed_record_in_another_shape_is_refused() {
    let mut shown = KEPT.show("item/1", &json!(1)).unwrap();
    shown.statements.push(HeldStatement {
        from: shown.record.canonical_iri.clone(),
        to: "https://example.test/".into(),
        id: "s".into(),
        predicate: "https://example.test/ns#to".into(),
    });
    let changed = [Changed {
        iri: shown.record.canonical_iri.clone(),
        was: None,
        is: Some(shown),
    }];
    let reason = KEPT.check(&Notes, &changed, &Found::default()).unwrap_err();
    assert_eq!(reason, "a record holds an unknown link");
}

#[test]
fn changes_are_the_same_from_the_log_and_from_reading_both() {
    let (mut held, mut state) = (Records::default(), 11);
    let mut graph = Surface::default();
    for _ in 0..200 {
        let (before, earlier) = (graph.clone(), held.clone());
        held = edited(&held, &mut state);
        KEPT.write(&mut graph, &held).unwrap();
        // A graph loaded again has no log that reaches back.
        let mut apart = Surface::default();
        KEPT.write(&mut apart, &held).unwrap();
        let (logged, read) = (
            changes(Some(&before), &graph),
            changes(Some(&before), &apart),
        );
        assert_eq!(logged, read);
        let since = KEPT.read_since((&before, &earlier), &graph);
        assert_eq!(since.unwrap().unwrap(), held);
        assert!(KEPT.read_since((&before, &earlier), &apart).is_none());
        assert_eq!(changes(None, &graph).len(), held.0.len());
    }
    let under = [Wanted::Under("mere://kept/item/".into())];
    let items = held.0.keys().filter(|key| key.starts_with("item/"));
    assert_eq!(find(&graph, &under).len(), items.count());
}
