//! Runs an application's rules both ways, for its tests.

use super::*;

/// Judges one save whole and by its changes, for an application's tests.
/// Gives the verdict, and panics when the two differ.
pub fn judged_both_ways(
    vocabulary: &Vocabulary,
    rules: &impl Merging,
    before: &Records,
    after: &Records,
) -> Result<(), String> {
    let shelf = |records: &Records| -> BTreeMap<String, Shown> {
        let shown = records.0.iter().map(|(key, body)| {
            let shown = vocabulary.show(key, body).expect("a record");
            (shown.record.canonical_iri.clone(), shown)
        });
        shown.collect()
    };
    let (was, is) = (shelf(before), shelf(after));
    let covers = |asked: &[Wanted], iri: &str| {
        asked.iter().any(|wanted| match wanted {
            Wanted::One(one) => one == iri,
            Wanted::Under(prefix) => iri.starts_with(prefix.as_str()),
        })
    };
    let whole = rules.validate(after);
    let judge = |changed: &[Changed]| {
        vocabulary.settle(rules, changed, |asked| {
            let shown = is.iter().filter(|(iri, _)| covers(asked, iri));
            shown.map(|(_, shown)| shown.clone()).collect()
        })
    };
    let iris: BTreeSet<&String> = was.keys().chain(is.keys()).collect();
    let changed = iris.into_iter().filter(|iri| was.get(*iri) != is.get(*iri));
    let changed = changed.map(|iri| Changed {
        iri: iri.clone(),
        was: was.get(iri).cloned(),
        is: is.get(iri).cloned(),
    });
    let changed: Vec<Changed> = changed.collect();
    let together = judge(&changed);
    let apart = changed
        .iter()
        .try_for_each(|one| judge(std::slice::from_ref(one)));
    assert_eq!(whole.is_ok(), together.is_ok(), "{whole:?}, {together:?}");
    assert_eq!(whole.is_ok(), apart.is_ok(), "{whole:?}, {apart:?}");
    whole
}

/// Judges `times` random saves both ways, each adding, replacing or removing
/// one to three of the sets in `pool`, or of their single records. Gives how
/// many were accepted.
pub fn judged_over(
    vocabulary: &Vocabulary,
    rules: &impl Merging,
    start: &Records,
    pool: &[Records],
    times: usize,
) -> usize {
    let (mut held, mut state, mut accepted) = (start.clone(), 0x9e37_79b9_7f4a_7c15_u64, 0);
    let mut next = |below: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        usize::try_from(state >> 16).unwrap_or_default() % below
    };
    for _ in 0..times {
        let mut wanted = held.clone();
        for _ in 0..=next(3) {
            let set = &pool[next(pool.len())].0;
            let only = next(2 * set.len());
            let one = set.iter().skip(only).take(1);
            let all = set
                .iter()
                .take(if only < set.len() { 0 } else { set.len() });
            let picked: Vec<_> = one.chain(all).collect();
            let here = picked
                .iter()
                .all(|(key, body)| wanted.0.get(*key) == Some(*body));
            for (key, body) in picked {
                match here {
                    true => drop(wanted.0.remove(key)),
                    false => drop(wanted.0.insert(key.clone(), body.clone())),
                }
            }
        }
        if judged_both_ways(vocabulary, rules, &held, &wanted).is_ok() {
            held = wanted;
            accepted += 1;
        }
    }
    accepted
}
