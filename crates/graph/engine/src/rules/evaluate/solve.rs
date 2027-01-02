use std::ops::Range;

use oxiri::Iri;
use spareval::CancellationToken;

use super::memo::Memo;
use super::plan::{Arg, Check, Pattern, Step, Test, Value, unify, value};
use super::store::{Known, Premise, Reach, RowId, Rows, Store};
use super::terms::{Id, Terms, UNBOUND};
use super::{Bindings, RuleEvalError, algebra};
use crate::cores;
use crate::dataset::{Kept, Kind};

#[derive(Clone, Copy)]
pub(super) struct Solver<'a> {
    pub store: &'a Store,
    pub terms: &'a Terms,
    pub memo: &'a Memo,
    pub base: Option<&'a Iri<oxstr::OxString>>,
    pub cancellation: Option<&'a CancellationToken>,
    /// So many rows are worth another core.
    pub piece: usize,
}

pub(super) const PIECE: usize = 1 << 12;
/// How many pieces there are at most for each core. They do not all take equally long.
pub(super) const SHARES: usize = 8;
/// After how many rows it asks whether to stop.
const OFTEN: usize = 16;

pub(super) enum Op<'p> {
    Match(Match<'p>),
    Test(&'p Test),
    Absent(Vec<Op<'p>>),
}

pub(super) struct Match<'p> {
    pattern: &'p Pattern,
    reach: Reach,
    /// The slots that this step fills.
    fills: Vec<usize>,
    /// Whether no step after it reads rows.
    last: bool,
}

/// Whether to go on.
pub(super) type Outcome = Result<bool, RuleEvalError>;

/// Takes the solutions of a rule body.
pub(super) trait Sink: Sized {
    /// The slots of a solution and the rows it matched. Returns whether to go on.
    fn take(&mut self, slots: &[Id], premises: &[Premise]) -> bool;

    /// Whether `share` has a use for more than one core.
    fn shares(&self) -> bool {
        false
    }

    /// Has pieces of the work done. Their solutions follow each other as the pieces do.
    fn share<P: Send>(
        &mut self,
        pieces: Vec<P>,
        solve: impl Fn(P, &mut Self) -> Outcome + Sync,
    ) -> Outcome {
        for piece in pieces {
            if !solve(piece, self)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

/// Stops at the first solution.
struct First;

impl Sink for First {
    fn take(&mut self, _: &[Id], _: &[Premise]) -> bool {
        false
    }
}

/// How far one core is.
#[derive(Clone, Debug)]
pub(super) struct State {
    pub slots: Vec<Id>,
    premises: Vec<Premise>,
    /// How many rows it has looked at.
    looked: usize,
    /// How many rows of a step it looks at by itself.
    alone: usize,
}

impl State {
    pub fn new(slots: usize, solver: &Solver<'_>) -> Self {
        Self {
            slots: vec![UNBOUND; slots],
            premises: Vec::new(),
            looked: 0,
            alone: solver.piece.saturating_mul(2),
        }
    }
}

impl<'a> Solver<'a> {
    /// Every solution over the rows before `end`.
    pub fn all(&self, steps: &[Step], slots: usize, end: RowId, sink: &mut impl Sink) -> Outcome {
        let mut state = State::new(slots, self);
        let ops = self.order(steps, &state.slots, None, end);
        self.solve(&ops, &mut state, sink)
    }

    /// Every solution that uses a row in `since`, each once: the pattern at one position takes the
    /// new rows, those before it only older rows, and those after it all of them.
    pub fn since(
        &self,
        steps: &[Step],
        slots: usize,
        since: Range<RowId>,
        sink: &mut impl Sink,
    ) -> Outcome {
        let mut state = State::new(slots, self);
        for (index, step) in steps.iter().enumerate() {
            let Step::Match(pattern) = step else { continue };
            if !pattern.reads_since(self.store, since.start) {
                continue;
            }
            let ops = self.order(steps, &state.slots, Some((index, since.start)), since.end);
            if !self.solve(&ops, &mut state, sink)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Takes the pattern expected to match fewest rows next, and each test as soon as the names it
    /// reads are bound.
    pub fn order<'p>(
        &self,
        steps: &'p [Step],
        slots: &[Id],
        new: Option<(usize, RowId)>,
        end: RowId,
    ) -> Vec<Op<'p>> {
        let mut bound: Vec<bool> = slots.iter().map(|&id| id != UNBOUND).collect();
        let mut waiting: Vec<_> = steps.iter().enumerate().collect();
        let mut ops = Vec::with_capacity(steps.len());
        loop {
            let is_match = |(_, step): &(usize, &Step)| matches!(step, Step::Match(_));
            let left = waiting.iter().filter(|step| is_match(step)).count();
            waiting.retain(|(_, step)| {
                let mut needs = Vec::new();
                match step {
                    Step::Match(_) => return true,
                    Step::Test(_) | Step::Absent { .. } => step.slots(&mut needs),
                }
                if left > 0 && !needs.iter().all(|&slot| bound[slot]) {
                    return true;
                }
                ops.push(match step {
                    Step::Match(_) => unreachable!(),
                    Step::Test(test) => Op::Test(test),
                    Step::Absent { steps, .. } => {
                        let known = |&bound: &bool| if bound { 0 } else { UNBOUND };
                        let slots: Vec<_> = bound.iter().map(known).collect();
                        Op::Absent(self.order(steps, &slots, None, end))
                    },
                });
                false
            });
            let from = |index: usize| match new {
                Some((new, start)) if new == index => start,
                _ => 0,
            };
            let next = match left {
                0 => break,
                1 => waiting.iter().position(is_match),
                _ => {
                    let matches = waiting.iter().enumerate();
                    let estimates = matches.filter_map(|(at, &(index, step))| {
                        let Step::Match(pattern) = step else {
                            return None;
                        };
                        let known = pattern.args.each_ref().map(|arg| known(arg, &bound));
                        Some((at, self.store.index().estimate(known, from(index))))
                    });
                    let fewest = estimates.min_by(|(_, left), (_, right)| left.total_cmp(right));
                    fewest.map(|(at, _)| at)
                },
            };
            let (index, step) = waiting.remove(next.expect("one is left"));
            let Step::Match(pattern) = step else {
                unreachable!()
            };
            let rows = match new {
                Some((new, start)) if index == new => start..end,
                Some((new, start)) if index < new => 0..start,
                _ => 0..end,
            };
            let mut fills = Vec::new();
            step.slots(&mut fills);
            fills.retain(|&slot| !std::mem::replace(&mut bound[slot], true));
            ops.push(Op::Match(Match {
                pattern,
                reach: Reach {
                    rows,
                    ground: pattern.ground,
                    working: pattern.working,
                },
                fills,
                last: false,
            }));
        }
        for op in ops.iter_mut().rev() {
            match op {
                Op::Test(_) => {},
                Op::Absent(_) => break,
                Op::Match(step) => {
                    step.last = true;
                    break;
                },
            }
        }
        ops
    }

    pub fn solve(&self, ops: &[Op<'_>], state: &mut State, sink: &mut impl Sink) -> Outcome {
        let Some((op, rest)) = ops.split_first() else {
            return Ok(sink.take(&state.slots, &state.premises));
        };
        match op {
            Op::Test(test) => {
                if self.test(test, &state.slots)? {
                    return self.solve(rest, state, sink);
                }
            },
            Op::Absent(inner) => {
                let premises = std::mem::take(&mut state.premises);
                let absent = self.solve(inner, state, &mut First)?;
                state.premises = premises;
                if absent {
                    return self.solve(rest, state, sink);
                }
            },
            Op::Match(step) => {
                let mut terms = [None; 3];
                for (term, arg) in terms.iter_mut().zip(&step.pattern.args) {
                    match value(arg, self.terms, &state.slots) {
                        Value::Is(found) => *term = Some(found),
                        Value::Open => {},
                        Value::Unknown => return Ok(true),
                    }
                }
                let rows = self.store.index().having(terms, &step.reach.rows);
                if rows.len() >= state.alone && sink.shares() {
                    return self.share((step, rest), rows, 1.0, state, sink);
                }
                return self.each((step, rest), rows, state, sink);
            },
        }
        Ok(true)
    }

    fn each(
        &self,
        (step, rest): (&Match<'_>, &[Op<'_>]),
        mut rows: Rows<'_>,
        state: &mut State,
        sink: &mut impl Sink,
    ) -> Outcome {
        let (all, before) = (rows.len(), state.looked);
        while let Some(row) = rows.next() {
            if row >= step.reach.rows.end {
                break;
            }
            if state.looked.is_multiple_of(OFTEN)
                && let Some(cancellation) = self.cancellation
                && cancellation.is_cancelled()
            {
                return Err(RuleEvalError::Cancelled);
            }
            state.looked += 1;
            if !self.store.index().is_in(&step.reach, row) {
                continue;
            }
            let mut go_on = true;
            let triple = self.store.triple(row);
            if unify(&step.pattern.args, triple, self.terms, &mut state.slots) {
                state.premises.push(Premise::new(row, step.pattern.ground));
                go_on = self.solve(rest, state, sink)?;
                state.premises.pop();
            }
            for &slot in &step.fills {
                state.slots[slot] = UNBOUND;
            }
            if !go_on {
                return Ok(false);
            }
            let looked = state.looked - before;
            if !step.last && looked >= state.alone && rows.len() > 1 && sink.shares() {
                let each = looked as f64 / (all - rows.len()) as f64;
                return self.share((step, rest), rows, each, state, sink);
            }
        }
        Ok(true)
    }

    /// Lets other cores help with `rows`, where each has led to about so many others.
    fn share(
        &self,
        step: (&Match<'_>, &[Op<'_>]),
        rows: Rows<'_>,
        each: f64,
        state: &State,
        sink: &mut impl Sink,
    ) -> Outcome {
        let size = (self.piece as f64 / each) as usize;
        let size = size.max(rows.len() / (cores::count() * SHARES)).max(1);
        let alone = state.alone.max((size as f64 * each * 4.0) as usize);
        let mut list = Vec::new();
        sink.share(rows.cut(size, &mut list), |rows, sink| {
            let mut state = State {
                looked: 0,
                alone,
                ..state.clone()
            };
            self.each(step, rows, &mut state, sink)
        })
    }

    fn test(&self, test: &Test, slots: &[Id]) -> Outcome {
        match &test.check {
            Check::Same(left, right, expected) => {
                let (Value::Is(left), Value::Is(right)) = (
                    value(left, self.terms, slots),
                    value(right, self.terms, slots),
                ) else {
                    return Ok(false);
                };
                Ok((left == right) == *expected)
            },
            Check::Holds(expression) | Check::Matches(.., expression) => {
                let answer = || {
                    if let Check::Matches(slot, regex, _) = &test.check
                        && slots[*slot] != UNBOUND
                    {
                        let Kept { kind, name, text } = self.terms.kept(slots[*slot]);
                        if kind == Kind::Iri {
                            return Ok(regex.is_match(&[name, text].concat()));
                        }
                    }
                    let mut bindings = Bindings::default();
                    for (name, slot) in &test.needs {
                        if slots[*slot] != UNBOUND {
                            let term = self.terms.term(slots[*slot]);
                            bindings.variables.insert(name.clone(), term);
                        }
                    }
                    algebra::holds(expression, &bindings, self.base)
                };
                match test.needs.as_slice() {
                    [(_, slot)] if slots[*slot] != UNBOUND => {
                        self.memo
                            .one(test.id, slots[*slot], self.terms.len(), answer)
                    },
                    needs => {
                        let terms = needs.iter().map(|(_, slot)| slots[*slot]);
                        self.memo.more(test.id, terms.collect(), answer)
                    },
                }
            },
        }
    }
}

fn known(arg: &Arg, bound: &[bool]) -> Known {
    match arg {
        Arg::Is(id) => Known::Is(*id),
        Arg::Slot(slot) if bound[*slot] => Known::Later,
        Arg::Slot(_) => Known::Open,
        Arg::Quoted(parts) => {
            let open = |part| known(part, bound) == Known::Open;
            if parts.iter().any(open) {
                Known::Open
            } else {
                Known::Later
            }
        },
    }
}
