use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;

use oxiri::Iri;
use oxrdf::Term;
use spareval::CancellationToken;

use super::plan::{Arg, Check, Pattern, Step, Test, Value, unify, value};
use super::store::{Known, Premise, Reach, RowId, Store};
use super::terms::{Id, Terms, UNBOUND};
use super::{Bindings, RuleEvalError, algebra};

/// Answers of tests that had to be evaluated as SPARQL expressions, by test and input terms.
#[derive(Clone, Debug, Default)]
pub(super) struct Memo(HashMap<(usize, Box<[Id]>), bool>);

const MEMO_LIMIT: usize = 1 << 16;

#[derive(Clone, Copy)]
pub(super) struct Solver<'a> {
    pub store: &'a Store,
    pub terms: &'a Terms,
    pub memo: &'a RefCell<Memo>,
    pub base: Option<&'a Iri<String>>,
    pub cancellation: Option<&'a CancellationToken>,
}

pub(super) enum Op<'p> {
    Match(&'p Pattern, Range<RowId>),
    Test(&'p Test),
    Absent(Vec<Op<'p>>),
}

/// Called with each solution's slots and the rows it matched. Returns whether to go on.
type Emit<'e> = dyn FnMut(&[Id], &[Premise]) -> bool + 'e;

impl<'a> Solver<'a> {
    /// Every solution over the rows before `end`.
    pub fn all(
        &self,
        steps: &[Step],
        row: &mut [Id],
        end: RowId,
        emit: &mut Emit<'_>,
    ) -> Result<bool, RuleEvalError> {
        let ops = self.order(steps, row, None, end);
        self.solve(&ops, row, &mut Vec::new(), emit)
    }

    /// Every solution that uses a row in `since`, each once: the pattern at one position takes the
    /// new rows, those before it only older rows, and those after it all of them.
    pub fn since(
        &self,
        steps: &[Step],
        row: &mut [Id],
        since: Range<RowId>,
        emit: &mut Emit<'_>,
    ) -> Result<(), RuleEvalError> {
        for (index, step) in steps.iter().enumerate() {
            let Step::Match(pattern) = step else { continue };
            let predicate = match pattern.args[1] {
                Arg::Is(id) => Some(id),
                _ => None,
            };
            if !self.store.has_since(predicate, since.start)
                || pattern.ground && !self.store.held_since(since.start)
            {
                continue;
            }
            let ops = self.order(steps, row, Some((index, since.start)), since.end);
            self.solve(&ops, row, &mut Vec::new(), emit)?;
        }
        Ok(())
    }

    /// Takes the pattern expected to match fewest rows next, and each test as soon as the names it
    /// reads are bound.
    pub fn order<'p>(
        &self,
        steps: &'p [Step],
        row: &[Id],
        new: Option<(usize, RowId)>,
        end: RowId,
    ) -> Vec<Op<'p>> {
        let mut bound: Vec<bool> = row.iter().map(|&id| id != UNBOUND).collect();
        let mut waiting: Vec<_> = steps.iter().enumerate().collect();
        let mut ops = Vec::with_capacity(steps.len());
        loop {
            let matches_left = waiting
                .iter()
                .any(|(_, step)| matches!(step, Step::Match(_)));
            waiting.retain(|(_, step)| {
                let ready = |mut slots: std::slice::Iter<'_, usize>| slots.all(|&slot| bound[slot]);
                match step {
                    Step::Match(_) => true,
                    Step::Test(test) => {
                        let ready = test.needs.iter().all(|(_, slot)| bound[*slot]);
                        if ready || !matches_left {
                            ops.push(Op::Test(test));
                        }
                        !(ready || !matches_left)
                    },
                    Step::Absent { steps, needs } => {
                        let ready = ready(needs.iter());
                        if ready || !matches_left {
                            let row: Vec<_> = bound
                                .iter()
                                .map(|&bound| if bound { 0 } else { UNBOUND })
                                .collect();
                            ops.push(Op::Absent(self.order(steps, &row, None, end)));
                        }
                        !(ready || !matches_left)
                    },
                }
            });
            let next = waiting
                .iter()
                .enumerate()
                .filter_map(|(at, (index, step))| {
                    let Step::Match(pattern) = step else {
                        return None;
                    };
                    let from = match new {
                        Some((new, start)) if new == *index => start,
                        _ => 0,
                    };
                    let known = pattern.args.each_ref().map(|arg| self.known(arg, &bound));
                    Some((at, self.store.estimate(known, from)))
                })
                .min_by(|(_, left), (_, right)| left.total_cmp(right));
            let Some((at, _)) = next else { return ops };
            let (index, step) = waiting.remove(at);
            let Step::Match(pattern) = step else {
                unreachable!()
            };
            let rows = match new {
                Some((new, start)) if index == new => start..end,
                Some((new, start)) if index < new => 0..start,
                _ => 0..end,
            };
            let mut slots = Vec::new();
            step.slots(&mut slots);
            for slot in slots {
                bound[slot] = true;
            }
            ops.push(Op::Match(pattern, rows));
        }
    }

    fn known(&self, arg: &Arg, bound: &[bool]) -> Known {
        match arg {
            Arg::Is(id) => Known::Is(*id),
            Arg::Slot(slot) if bound[*slot] => Known::Later,
            Arg::Slot(_) => Known::Open,
            Arg::Quoted(parts) => {
                if parts
                    .iter()
                    .all(|part| self.known(part, bound) != Known::Open)
                {
                    Known::Later
                } else {
                    Known::Open
                }
            },
        }
    }

    pub fn solve(
        &self,
        ops: &[Op<'_>],
        row: &mut [Id],
        premises: &mut Vec<Premise>,
        emit: &mut Emit<'_>,
    ) -> Result<bool, RuleEvalError> {
        let Some((op, rest)) = ops.split_first() else {
            return Ok(emit(row, premises));
        };
        match op {
            Op::Test(test) => {
                if self.test(test, row)? {
                    return self.solve(rest, row, premises, emit);
                }
            },
            Op::Absent(inner) => {
                if self.solve(inner, row, &mut Vec::new(), &mut |_, _| false)? {
                    return self.solve(rest, row, premises, emit);
                }
            },
            Op::Match(pattern, rows) => {
                let mut ids = [None; 3];
                for (id, arg) in ids.iter_mut().zip(&pattern.args) {
                    match value(arg, self.terms, row) {
                        Value::Is(found) => *id = Some(found),
                        Value::Open => {},
                        Value::Unknown => return Ok(true),
                    }
                }
                let reach = Reach {
                    rows: rows.clone(),
                    ground: pattern.ground,
                    working: pattern.working,
                };
                let mut filled = Vec::new();
                for found in self.store.matching(ids, &reach) {
                    if self
                        .cancellation
                        .is_some_and(CancellationToken::is_cancelled)
                    {
                        return Err(RuleEvalError::Cancelled);
                    }
                    let triple = self.store.triple(found);
                    let mut go_on = true;
                    if unify(&pattern.args, triple, self.terms, row, &mut filled) {
                        premises.push(Premise::new(found, pattern.ground));
                        go_on = self.solve(rest, row, premises, emit)?;
                        premises.pop();
                    }
                    for slot in filled.drain(..) {
                        row[slot] = UNBOUND;
                    }
                    if !go_on {
                        return Ok(false);
                    }
                }
            },
        }
        Ok(true)
    }

    fn test(&self, test: &Test, row: &[Id]) -> Result<bool, RuleEvalError> {
        let expression = match &test.check {
            Check::Same(left, right, expected) => {
                let (Value::Is(left), Value::Is(right)) =
                    (value(left, self.terms, row), value(right, self.terms, row))
                else {
                    return Ok(false);
                };
                return Ok((left == right) == *expected);
            },
            Check::Matches(slot, regex, expression) => {
                if row[*slot] != UNBOUND
                    && let Term::NamedNode(name) = self.terms.term(row[*slot])
                {
                    return Ok(regex.is_match(name.as_str()));
                }
                expression
            },
            Check::Holds(expression) => expression,
        };
        let key = (
            test.id,
            test.needs.iter().map(|(_, slot)| row[*slot]).collect(),
        );
        if let Some(&known) = self.memo.borrow().0.get(&key) {
            return Ok(known);
        }
        let mut bindings = Bindings::default();
        for (name, slot) in &test.needs {
            if row[*slot] != UNBOUND {
                bindings
                    .variables
                    .insert(name.clone(), self.terms.term(row[*slot]).clone());
            }
        }
        let holds = algebra::holds(expression, &bindings, self.base)?;
        let mut memo = self.memo.borrow_mut();
        if memo.0.len() >= MEMO_LIMIT {
            memo.0.clear();
        }
        memo.0.insert(key, holds);
        Ok(holds)
    }
}
