use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

use oxrdf::Quad;

use super::RuleEvalError;
use super::closure::{Closure, Walk};
use super::plan;
use super::solve::{Op, PIECE, Sink, Solver, State};
use super::store::{Premise, RowId};
use super::terms::{Id, UNBOUND};
use crate::dataset::{DerivedSupport, Routes};

/// One use of a rule: its number and the rows it matched.
type Use = (usize, Box<[Premise]>);

impl Closure {
    /// The minimal sets of held statements that derive `quad`, by rule: every way to reach it, not
    /// only the kept one.
    ///
    /// A small graph can have millions, so `limit` bounds how many are followed for any one
    /// statement, how many uses of rules are tried for it, and how many statements are looked at,
    /// nearest first. Past that the kept proofs stand in, and `complete` is `false`: each set still
    /// derives `quad`, but some are missing and some may hold more than they need.
    pub fn routes(&self, quad: &Quad, limit: usize) -> Result<Routes, RuleEvalError> {
        let Some(goal) = self.derived_row(quad) else {
            return Ok(Routes {
                supports: Vec::new(),
                complete: true,
            });
        };
        let (uses, mut complete) = self.uses_behind(goal, limit)?;
        let mut readers = HashMap::<RowId, Vec<RowId>>::new();
        for (&row, uses) in &uses {
            for premise in derivable(uses) {
                readers.entry(premise).or_default().push(row);
            }
        }
        for rows in readers.values_mut() {
            rows.sort_unstable();
            rows.dedup();
        }

        let mut walk = Walk::default();
        let mut routes = HashMap::<RowId, Sets>::new();
        for &row in uses.keys().chain(readers.keys()) {
            routes.entry(row).or_insert_with(|| {
                let mut own = self.held_sets(row);
                if let Some(kept) = self.kept_set(row, &mut walk) {
                    own.insert(kept, usize::MAX);
                }
                own
            });
        }
        // Premises mostly come before conclusions, so the oldest rows go first.
        let mut waiting: BTreeSet<_> = uses.keys().copied().collect();
        while let Some(row) = waiting.pop_first() {
            let mut own = routes[&row].clone();
            let mut changed = false;
            for (_, premises) in &uses[&row] {
                let (joined, whole) = self.join(premises, &routes, limit);
                complete &= whole;
                for set in joined.0 {
                    match own.insert(set, limit) {
                        Insert::New => changed = true,
                        Insert::Known => {},
                        Insert::Full => complete = false,
                    }
                }
            }
            if changed {
                routes.insert(row, own);
                waiting.extend(readers.get(&row).into_iter().flatten());
            }
        }

        let mut by_rule = BTreeMap::<usize, Sets>::new();
        if let (Some((rule, _)), Some(kept)) =
            (self.store.proof(goal), self.kept_set(goal, &mut walk))
        {
            by_rule.entry(rule).or_default().insert(kept, limit);
        }
        for (rule, premises) in &uses[&goal] {
            let (joined, whole) = self.join(premises, &routes, limit);
            complete &= whole;
            for set in joined.0 {
                let kept = by_rule.entry(*rule).or_default().insert(set, limit);
                complete &= !matches!(kept, Insert::Full);
            }
        }
        let supports: Vec<DerivedSupport> = by_rule
            .into_iter()
            .flat_map(|(rule, sets)| sets.0.into_iter().map(move |set| (rule, set)))
            .map(|(rule, set)| self.support(rule, set.into_iter()))
            .collect();
        Ok(Routes { supports, complete })
    }

    fn kept_set(&self, row: RowId, walk: &mut Walk) -> Option<Vec<(RowId, usize)>> {
        self.store.proof(row)?;
        let held = self.kept_rows(row, walk);
        Some(held.into_iter().map(|row| (row, 0)).collect())
    }

    /// A held statement as its own route, once for each graph that holds it.
    fn held_sets(&self, row: RowId) -> Sets {
        Sets(
            (0..self.copies(row))
                .map(|home| vec![(row, home)])
                .collect(),
        )
    }

    /// The sets that reach every one of `premises`, and whether none were left out.
    fn join(
        &self,
        premises: &[Premise],
        routes: &HashMap<RowId, Sets>,
        limit: usize,
    ) -> (Sets, bool) {
        let mut complete = true;
        let mut all = Sets(vec![Vec::new()]);
        for premise in premises {
            let held;
            let ways = if premise.ground() {
                held = self.held_sets(premise.row());
                &held
            } else {
                &routes[&premise.row()]
            };
            let mut next = Sets::default();
            for left in &all.0 {
                for right in &ways.0 {
                    let mut set = left.clone();
                    set.extend(right);
                    set.sort_unstable();
                    set.dedup();
                    complete &= !matches!(next.insert(set, limit), Insert::Full);
                }
            }
            all = next;
        }
        (all, complete)
    }

    /// Every use of a rule that could take part in deriving `goal`, and whether none were left out.
    fn uses_behind(
        &self,
        goal: RowId,
        limit: usize,
    ) -> Result<(HashMap<RowId, Vec<Use>>, bool), RuleEvalError> {
        let mut uses = HashMap::new();
        let mut complete = true;
        let mut met = HashSet::from([goal]);
        let mut waiting = VecDeque::from([goal]);
        while let Some(row) = waiting.pop_front() {
            if uses.len() >= limit {
                return Ok((uses, false));
            }
            let (found, whole) = self.uses_of(row, limit)?;
            complete &= whole;
            waiting.extend(derivable(&found).filter(|&premise| met.insert(premise)));
            uses.insert(row, found);
        }
        Ok((uses, complete))
    }

    /// The uses of rules that conclude `row`, found by matching the row against rule heads, and
    /// whether that is all of them.
    fn uses_of(&self, row: RowId, limit: usize) -> Result<(Vec<Use>, bool), RuleEvalError> {
        let triple = self.store.triple(row);
        let recorded = self.recorded.get(&triple).into_iter().flatten();
        let mut uses: Vec<Use> = recorded.take(limit).cloned().collect();
        let mut complete = uses.len() < limit;
        for index in 0..self.rules.len() {
            let mut room = limit;
            self.each_use(index, triple, &mut |premises| {
                if room == 0 {
                    complete = false;
                    return false;
                }
                room -= 1;
                let mut premises = premises.to_vec();
                premises.sort_unstable();
                premises.dedup();
                uses.push((index + 1, premises.into()));
                true
            })?;
        }
        uses.sort_unstable();
        uses.dedup();
        Ok((uses, complete))
    }

    /// Calls `found` with the premises of each use of one rule that concludes `triple`, until it
    /// returns `false`. Rules that run whole have none here: theirs are recorded.
    pub(super) fn each_use(
        &self,
        index: usize,
        triple: [Id; 3],
        found: &mut dyn FnMut(&[Premise]) -> bool,
    ) -> Result<(), RuleEvalError> {
        let wanted = |predicate: Option<Id>| predicate.is_none_or(|id| id == triple[1]);
        for mut backward in self.backwards(index, wanted) {
            if !backward.each(triple, found)? {
                break;
            }
        }
        Ok(())
    }

    /// One rule ready to be matched from each of its conclusions, or nothing when it runs whole. `wanted` is asked
    /// about their predicates, or `None` when it can be any.
    pub(super) fn backwards(
        &self,
        index: usize,
        wanted: impl Fn(Option<Id>) -> bool,
    ) -> Vec<Backward<'_>> {
        let rule = &self.rules[index];
        let solver = Solver {
            store: &self.store,
            terms: &self.terms,
            memo: &self.memo,
            base: rule.base.as_ref(),
            cancellation: None,
            piece: PIECE,
        };
        let mut backwards = Vec::new();
        if let Some(plan) = &rule.plan {
            let heads = plan
                .head
                .iter()
                .filter(|head| wanted(plan::predicate(head)));
            backwards.extend(heads.map(|head| Backward::new(solver, plan, head)));
        }
        backwards
    }
}

/// A rule read from conclusion to premises. The order of its steps depends only on which names the
/// conclusion binds, so it is worked out once for many statements.
pub(super) struct Backward<'a> {
    solver: Solver<'a>,
    head: &'a [plan::Arg; 3],
    ops: Vec<Op<'a>>,
    state: State,
}

struct Each<'f>(&'f mut dyn FnMut(&[Premise]) -> bool);

impl Sink for Each<'_> {
    fn take(&mut self, _: &[Id], premises: &[Premise]) -> bool {
        (self.0)(premises)
    }
}

impl<'a> Backward<'a> {
    fn new(solver: Solver<'a>, plan: &'a plan::Plan, head: &'a [plan::Arg; 3]) -> Self {
        let mut state = State::new(plan.slots, &solver);
        let mut bound = Vec::new();
        head.iter().for_each(|arg| arg.slots(&mut bound));
        bound.into_iter().for_each(|slot| state.slots[slot] = 0);
        let ops = solver.order(&plan.steps, &state.slots, None, solver.store.end());
        Self {
            solver,
            head,
            ops,
            state,
        }
    }

    /// The predicate of every conclusion, when the head names one.
    pub fn predicate(&self) -> Option<Id> {
        plan::predicate(self.head)
    }

    /// Calls `found` with the premises of each use that concludes `triple`, until it returns `false`.
    pub fn each(
        &mut self,
        triple: [Id; 3],
        found: &mut dyn FnMut(&[Premise]) -> bool,
    ) -> Result<bool, RuleEvalError> {
        let slots = &mut self.state.slots;
        slots.fill(UNBOUND);
        if !plan::unify(self.head, triple, self.solver.terms, slots) {
            return Ok(true);
        }
        self.solver
            .solve(&self.ops, &mut self.state, &mut Each(found))
    }
}

/// Sets of held statements, none containing another. A statement held in several graphs is several.
#[derive(Clone, Default)]
struct Sets(Vec<Vec<(RowId, usize)>>);

enum Insert {
    New,
    Known,
    Full,
}

impl Sets {
    fn insert(&mut self, set: Vec<(RowId, usize)>, limit: usize) -> Insert {
        let within = |left: &[(RowId, usize)], right: &[(RowId, usize)]| {
            left.len() <= right.len() && left.iter().all(|item| right.binary_search(item).is_ok())
        };
        if self.0.iter().any(|known| within(known, &set)) {
            return Insert::Known;
        }
        self.0.retain(|known| !within(&set, known));
        if self.0.len() >= limit {
            return Insert::Full;
        }
        self.0.push(set);
        Insert::New
    }
}

/// The premises that other rules may derive.
fn derivable(uses: &[Use]) -> impl Iterator<Item = RowId> + '_ {
    uses.iter()
        .flat_map(|(_, premises)| premises.iter())
        .filter(|premise| !premise.ground())
        .map(|premise| premise.row())
}
