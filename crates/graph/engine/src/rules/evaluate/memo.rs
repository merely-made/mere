use std::hash::BuildHasher;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

use super::solve::Outcome;
use super::terms::{Id, IdMap};

/// What the tests of a rule set said about the terms that they were asked about.
#[derive(Debug, Default)]
pub(super) struct Memo {
    /// For each test that reads one term, two bits for each term.
    one: Vec<OnceLock<Box<[AtomicU8]>>>,
    /// For the other tests, in parts so that several cores can ask.
    more: [Mutex<Answers>; 16],
}

/// By the number of the test and the terms it read.
type Answers = IdMap<(usize, Box<[Id]>), bool>;

const LIMIT: usize = 1 << 12;

/// The copy has to ask again.
impl Clone for Memo {
    fn clone(&self) -> Self {
        Self::new(self.one.len())
    }
}

impl Memo {
    /// Tests have the numbers from 0 on.
    pub fn new(tests: usize) -> Self {
        Self {
            one: (0..tests).map(|_| OnceLock::new()).collect(),
            more: Default::default(),
        }
    }

    /// What `answer` says about one of `terms` terms. It is asked again only for terms that came later.
    pub fn one(
        &self,
        test: usize,
        term: Id,
        terms: usize,
        answer: impl FnOnce() -> Outcome,
    ) -> Outcome {
        let answers = self.one[test].get_or_init(|| {
            let fours = (0..=terms / 4).map(|_| AtomicU8::new(0));
            fours.collect()
        });
        let Some(four) = answers.get(term as usize / 4) else {
            return answer();
        };
        let place = term % 4 * 2;
        match four.load(Ordering::Relaxed) >> place & 3 {
            0 => {},
            known => return Ok(known == 2),
        }
        let holds = answer()?;
        four.fetch_or(if holds { 2 } else { 1 } << place, Ordering::Relaxed);
        Ok(holds)
    }

    pub fn more(&self, test: usize, terms: Box<[Id]>, answer: impl FnOnce() -> Outcome) -> Outcome {
        let key = (test, terms);
        let hash = foldhash::fast::FixedState::default().hash_one(&key);
        let part = &self.more[hash as usize % self.more.len()];
        let lock = || part.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(&known) = lock().get(&key) {
            return Ok(known);
        }
        let holds = answer()?;
        let mut known = lock();
        if known.len() >= LIMIT {
            known.clear();
        }
        known.insert(key, holds);
        Ok(holds)
    }
}

#[cfg(test)]
mod tests {
    use super::super::RuleEvalError;
    use super::*;

    #[test]
    fn a_test_is_asked_once_about_a_term() {
        let memo = Memo::new(3);
        let mut asked = Vec::new();
        for _ in 0..3 {
            for term in 1..=13 {
                for test in 0..3 {
                    let holds = (term as usize + test) % 3 == 0;
                    let answer = || {
                        asked.push((test, term));
                        Ok(holds)
                    };
                    assert_eq!(memo.one(test, term, 8, answer).unwrap(), holds);
                }
            }
        }
        // There is room for those up to 11. Later ones are asked about each time.
        let later = asked.iter().filter(|(_, term)| *term > 11).count();
        assert_eq!((asked.len(), later), (3 * 11 + 3 * 3 * 2, 3 * 3 * 2));
        assert!(
            memo.clone()
                .one(0, 3, 8, || Err(RuleEvalError::Cancelled))
                .is_err()
        );
    }

    #[test]
    fn an_error_is_no_answer() {
        let memo = Memo::new(1);
        for ask in [
            |memo: &Memo, answer: Outcome| memo.one(0, 1, 1, || answer),
            |memo: &Memo, answer: Outcome| memo.more(0, [1, 2].into(), || answer),
        ] {
            assert!(ask(&memo, Err(RuleEvalError::Cancelled)).is_err());
            assert!(ask(&memo, Ok(true)).unwrap());
            assert!(ask(&memo, Err(RuleEvalError::Cancelled)).unwrap());
        }
    }

    #[test]
    fn tests_of_several_terms_forget_and_are_asked_again() {
        let memo = Memo::new(2);
        let holds = |test: usize, terms: [Id; 2]| (test as Id + terms[0] * 3 + terms[1]) % 2 == 0;
        let mut asked = 0;
        for round in 0..2 {
            for first in 0..200 {
                for second in 0..200 {
                    for test in 0..2 {
                        let terms = [first, second];
                        let answer = || {
                            asked += 1;
                            Ok(holds(test, terms))
                        };
                        let found = memo.more(test, terms.into(), answer).unwrap();
                        assert_eq!(found, holds(test, terms), "{round}");
                    }
                }
            }
        }
        assert!(asked > 80_000, "{asked}");
        let kept = |part: &Mutex<Answers>| part.lock().unwrap().len();
        assert!(
            memo.more
                .iter()
                .map(kept)
                .all(|kept| (1..=LIMIT).contains(&kept))
        );
        assert!(
            memo.more(0, [199, 199].into(), || Err(RuleEvalError::Cancelled))
                .unwrap()
        );
    }
}
