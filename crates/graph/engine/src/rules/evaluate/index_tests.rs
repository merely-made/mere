use std::collections::{HashMap, HashSet};

use super::*;
use crate::dataset::Random;

fn triple(random: &mut Random, most: u64) -> [Id; 3] {
    [most, most.min(4), most].map(|most| 1 + random.below(most) as Id)
}

fn range(random: &mut Random, end: RowId) -> Range<RowId> {
    let [a, b] = [0, 1].map(|_| random.below(u64::from(end) + 1) as RowId);
    a.min(b)..a.max(b)
}

/// What `estimate` says, by looking at each row.
fn counted(rows: &[[Id; 3]], known: [Known; 3], from: RowId) -> f64 {
    let different = |rows: &[[Id; 3]], at: usize| {
        let terms: HashSet<_> = rows.iter().map(|row| row[at]).collect();
        terms.len().max(1) as f64
    };
    let [subject, predicate, object] = known;
    let is_named = matches!(predicate, Known::Is(_));
    let named = |row: &[Id; 3]| !is_named || predicate == Known::Is(row[1]);
    let new = rows[from as usize..]
        .iter()
        .filter(|row| named(row))
        .count();
    let all: Vec<_> = rows.iter().copied().filter(named).collect();
    if is_named && all.is_empty() {
        return 0.0;
    }
    let mut fewest = new as f64;
    if predicate == Known::Later {
        fewest = fewest.min(all.len() as f64 / different(&all, 1));
    }
    let both = is_named && subject != Known::Open && object != Known::Open;
    if both {
        fewest = fewest.min(1.0);
    }
    for (at, term) in [(0, subject), (2, object)] {
        let here = match term {
            Known::Is(term) => all.iter().filter(|row| row[at] == term).count() as f64,
            Known::Later if !both => all.len() as f64 / different(&all, at),
            Known::Later | Known::Open => continue,
        };
        fewest = fewest.min(here);
    }
    fewest
}

fn check(index: &Index, rows: &[[Id; 3]], random: &mut Random, most: u64) {
    let end = rows.len() as RowId;
    for (row, &triple) in (0..).zip(rows) {
        assert_eq!(index.find(index.hash(triple), triple), Some(row));
    }
    for _ in 0..60 {
        let probe = triple(random, most + 1);
        let bound = random.below(8);
        let terms = [0, 1, 2].map(|at| (bound >> at & 1 == 1).then_some(probe[at]));
        let range = range(random, end);
        let has = |row: &RowId| {
            let own = rows[*row as usize].into_iter().zip(terms);
            own.into_iter()
                .all(|(own, term)| term.is_none_or(|term| own == term))
        };
        let wanted: Vec<_> = range.clone().filter(has).collect();
        let found = index.having(terms, &range);
        assert_eq!(found.len(), found.clone().count());
        let named = range.clone().filter(|row| {
            let own = rows[*row as usize][1];
            terms[1].is_none_or(|predicate| predicate == own)
        });
        assert!(found.len() <= named.count().max(1), "no needless rows");
        for size in [1, 2, 7] {
            let mut list = Vec::new();
            let pieces = found.clone().cut(size, &mut list);
            assert!(pieces.iter().all(|piece| (1..=size).contains(&piece.len())));
            assert!(pieces.into_iter().flatten().eq(found.clone()));
        }
        let found: Vec<_> = found.collect();
        assert!(found.is_sorted_by(|a, b| a < b));
        let found = found.into_iter().filter(|row| range.contains(row));
        assert_eq!(found.filter(has).collect::<Vec<_>>(), wanted, "{terms:?}");

        let known = probe.map(|term| match random.below(3) {
            0 => Known::Is(term),
            1 => Known::Later,
            _ => Known::Open,
        });
        let from = range.start;
        assert_eq!(
            index.estimate(known, from),
            counted(rows, known, from),
            "{known:?}"
        );
        for predicate in [None, Some(probe[1])] {
            let new = rows[from as usize..].iter();
            let any = new
                .into_iter()
                .any(|row| predicate.is_none_or(|own| own == row[1]));
            assert_eq!(index.has_since(predicate, from), any);
        }
    }
}

#[test]
fn rows_are_found_by_any_of_their_terms() {
    for seed in 1..=90_u64 {
        let mut random = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let most = [2, 6, 60][seed as usize % 3];
        let mut index = Index::default();
        let mut rows: Vec<[Id; 3]> = Vec::new();
        for _ in 0..5 {
            let from = index.end();
            for _ in 0..[0, 1, 5, 6, 7, 90][random.below(6) as usize] {
                let triple = triple(&mut random, most);
                if !rows.contains(&triple) {
                    rows.push(triple);
                    let state = ALIVE | HELD;
                    index.rows.push(Row { triple, state });
                }
            }
            index.enter(from);
            // Some of what finds rows is made now, and has to follow the next ones.
            match random.below(3) {
                0 => {},
                1 => index.chain_all(),
                _ => check(&index, &rows, &mut random, most),
            }
        }
        check(&index, &rows, &mut random, most);
    }
}

#[test]
fn a_statement_is_found_at_its_newest_row() {
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let mut index = Index::default();
    let mut rows = HashMap::new();
    for step in 0..3_000 {
        let triple = triple(&mut random, 6);
        match rows.remove(&triple) {
            Some(row) => index.remove(row),
            None => {
                let state = ALIVE | HELD;
                index.rows.push(Row { triple, state });
                index.enter(index.end() - 1);
                rows.insert(triple, index.end() - 1);
            },
        }
        if step % 100 == 99 {
            for at in 0..7 * 5 * 7 {
                let triple = [at % 7, at / 7 % 5, at / 35];
                let found = index.find(index.hash(triple), triple);
                assert_eq!(found, rows.get(&triple).copied());
            }
        }
    }
}

#[test]
fn a_row_that_is_withdrawn_matches_nothing() {
    let mut index = Index::default();
    for state in [WORKING, ALIVE | WORKING] {
        let triple = [1, 2, 3];
        index.rows.push(Row { triple, state });
    }
    let reach = |rows: Range<RowId>, ground, working| Reach {
        rows,
        ground,
        working,
    };
    assert!(index.is_in(&reach(0..2, false, true), 1));
    for (reach, row) in [
        (reach(0..2, false, true), 0),
        (reach(0..2, false, false), 1),
        (reach(0..2, true, true), 1),
        (reach(0..1, false, true), 1),
        (reach(2..3, false, true), 1),
    ] {
        assert!(!index.is_in(&reach, row), "{reach:?}");
    }
}

#[test]
fn a_new_statement_counts_in_the_first_part_that_has_it() {
    let index = Index::default();
    for seed in 1..=200_u64 {
        let mut random = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut parts = Vec::new();
        for _ in 0..random.below(6) {
            let mut finds = Finds::default();
            for _ in 0..random.below(30) {
                let triple = triple(&mut random, 4);
                if !finds.triples.contains(&triple) {
                    // A known one has the same row in every part.
                    let known = triple[0] == 1;
                    finds.triples.push(triple);
                    finds.rows.push(if known { triple[2] } else { NONE });
                }
            }
            parts.push(finds);
        }
        let repeated = index.repeated(&parts);
        let mut met = HashSet::new();
        for (part, finds) in parts.iter().enumerate() {
            for (at, (&triple, &row)) in finds.triples.iter().zip(&finds.rows).enumerate() {
                let wanted = row == NONE && !met.insert(triple);
                let found = repeated
                    .get(part)
                    .is_some_and(|part| part[at].load(Ordering::Relaxed));
                assert_eq!(found, wanted, "seed {seed}, part {part}, {triple:?}");
            }
        }
    }
}
