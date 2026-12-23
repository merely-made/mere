use oxrdf::{GraphName, Quad};

use super::closure::Closure;
use super::plan::Input;
use super::store::{Premise, RowId, Store};
use super::terms::{Id, IdMap, IdSet};
use super::{EvalOptions, RuleEvalError, RuleReplayContext, collect_blanks};
use crate::rules::WORKING;

/// A rule by its number, and the rows it matched.
type OtherUse = (usize, Box<[Premise]>);

/// What an edit did to the derived statements, held ones that a rule also derives included.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    pub added: Vec<Quad>,
    pub removed: Vec<Quad>,
}

/// The state of one edit while it is carried through the strata.
#[derive(Clone, Debug, Default)]
pub(super) struct Edit {
    /// Statements that lost their kept proof, with the first stratum not yet asked for another.
    unproven: Vec<([Id; 3], usize)>,
    /// Predicates of statements that came or went, and of those that were held.
    changed: IdSet<Id>,
    held: IdSet<Id>,
    /// Every statement the edit reached, and whether it was derived before.
    touched: IdMap<[Id; 3], bool>,
    clock: bool,
    /// Rows from here on are new.
    from: RowId,
}

impl Edit {
    pub fn touch(&mut self, store: &Store, triple: [Id; 3]) {
        self.touched.entry(triple).or_insert_with(|| {
            store
                .row(&triple)
                .is_some_and(|row| store.proof(row).is_some())
        });
    }

    fn affects(&self, input: &Input) -> bool {
        let changed = if input.ground {
            &self.held
        } else {
            &self.changed
        };
        match input.predicate {
            Some(predicate) => changed.contains(&predicate),
            None => !changed.is_empty(),
        }
    }
}

impl Closure {
    /// Carries held statements that came and went through the rules, without starting over. The
    /// result equals a fresh [`Closure::run`] over the edited graph; only the choice of kept proofs
    /// may differ.
    ///
    /// Takes the closure, since one that failed halfway is of no use.
    pub fn apply<'q>(
        mut self,
        removed: impl IntoIterator<Item = &'q Quad>,
        added: impl IntoIterator<Item = &'q Quad>,
        options: &EvalOptions,
        context: Option<&RuleReplayContext>,
    ) -> Result<(Self, Changes), RuleEvalError> {
        self.store.track_readers();
        let mut edit = Edit {
            from: self.store.end(),
            ..Edit::default()
        };
        let clock = self.clock(context)?;
        let seed = |clock: &Option<(uuid::Uuid, oxrdf::Literal, _)>| {
            clock.as_ref().map(|(seed, now, _)| (*seed, now.clone()))
        };
        edit.clock = seed(&clock) != seed(&self.generated.replay);
        self.generated.replay = clock;
        self.edit = Some(edit);

        for quad in removed {
            self.release(quad);
        }
        for quad in added {
            self.admit(quad);
        }
        self.settle(options)?;

        let edit = self.edit.take().expect("an edit in progress");
        let mut changes = Changes::default();
        for (triple, before) in edit.touched {
            let after = self
                .store
                .row(&triple)
                .is_some_and(|row| self.store.proof(row).is_some());
            if before == after || self.is_working_statement(triple) {
                continue;
            }
            let quad = self
                .terms
                .triple(triple)
                .expect("rows hold statements")
                .in_graph(self.scope.target.clone());
            if after {
                changes.added.push(quad);
            } else {
                changes.removed.push(quad);
            }
        }
        self.pack();
        Ok((self, changes))
    }

    fn is_working_statement(&self, triple: [Id; 3]) -> bool {
        matches!(self.terms.term(triple[1]), oxrdf::Term::NamedNode(name)
            if name.as_str().starts_with(WORKING))
    }

    fn in_scope(&self, quad: &Quad) -> bool {
        (quad.graph_name == self.scope.target || self.scope.schema.contains(&quad.graph_name))
            && !quad.predicate.as_str().starts_with(WORKING)
    }

    fn release(&mut self, quad: &Quad) {
        if !self.in_scope(quad) {
            return;
        }
        let Some(triple) = self.terms.get_statement(quad) else {
            return;
        };
        let Some(row) = self.store.row(&triple) else {
            return;
        };
        if !self.store.is_held(row) {
            return;
        }
        if let Some(homes) = self.homes.get_mut(&row) {
            homes.retain(|home| *home != quad.graph_name);
            if !homes.is_empty() {
                if *homes == [self.scope.target.clone()] {
                    self.homes.remove(&row);
                }
                return;
            }
            self.homes.remove(&row);
        } else if quad.graph_name != self.scope.target {
            return;
        }
        let edit = self.edit.as_mut().expect("an edit in progress");
        edit.held.insert(triple[1]);
        self.withdraw(row);
    }

    fn admit(&mut self, quad: &Quad) {
        if !self.in_scope(quad) {
            return;
        }
        let reserved = &mut self.generated.reserved;
        collect_blanks(&quad.subject.clone().into(), reserved);
        collect_blanks(&quad.object, reserved);
        if let GraphName::BlankNode(name) = &quad.graph_name {
            reserved.insert(name.clone());
        }
        let triple = [
            self.terms.intern(&quad.subject.clone().into()),
            self.terms.intern(&quad.predicate.clone().into()),
            self.terms.intern(&quad.object),
        ];
        let known = self.store.row(&triple);
        if let Some(row) = known
            && self.store.is_held(row)
        {
            let homes = self
                .homes
                .entry(row)
                .or_insert_with(|| vec![self.scope.target.clone()]);
            if !homes.contains(&quad.graph_name) {
                homes.push(quad.graph_name.clone());
            } else if homes.len() == 1 && homes[0] == self.scope.target {
                self.homes.remove(&row);
            }
            return;
        }
        let edit = self.edit.as_mut().expect("an edit in progress");
        edit.changed.insert(triple[1]);
        edit.held.insert(triple[1]);
        edit.touch(&self.store, triple);
        let row = match known {
            Some(row) => self.store.hold_derived(row),
            None => self.store.hold(triple),
        };
        if quad.graph_name != self.scope.target {
            self.homes.insert(row, vec![quad.graph_name.clone()]);
        }
    }

    /// Takes away a statement and all that was only known through it. Each is asked about again, a
    /// held one for whether a rule still derives it.
    fn withdraw(&mut self, row: RowId) {
        let edit = self.edit.as_mut().expect("an edit in progress");
        let mut waiting = vec![row];
        let mut readers = Vec::new();
        while let Some(row) = waiting.pop() {
            let triple = self.store.triple(row);
            if self.store.row(&triple) != Some(row) {
                continue;
            }
            edit.touch(&self.store, triple);
            edit.changed.insert(triple[1]);
            edit.unproven.push((triple, 0));
            self.store.readers(row, &mut readers);
            self.store.withdraw(row);
            for &reader in &readers {
                if self.store.is_held(reader) {
                    let triple = self.store.triple(reader);
                    edit.touch(&self.store, triple);
                    edit.unproven.push((triple, 0));
                    self.store.forget_proof(reader);
                } else {
                    waiting.push(reader);
                }
            }
        }
    }

    /// Prepares a stratum for an edit: starts over the rules that read as a whole something that
    /// changed, then looks for another proof of what lost its own.
    pub(super) fn reopen(&mut self, stratum: usize, rules: &[usize]) -> Result<(), RuleEvalError> {
        self.note_new();
        loop {
            let edit = self.edit.as_ref().expect("an edit in progress");
            let reopened = rules.iter().copied().find(|&index| {
                let rule = &self.rules[index];
                rule.seen.is_some()
                    && (rule.volatile && edit.clock
                        || rule.closed.iter().any(|input| edit.affects(input)))
            });
            let Some(index) = reopened else { break };
            self.retract(index);
        }

        let edit = self.edit.as_mut().expect("an edit in progress");
        let mut unproven = std::mem::take(&mut edit.unproven);
        unproven.retain(|(triple, _)| {
            let row = self.store.row(triple);
            row.is_none_or(|row| self.store.proof(row).is_none())
        });
        // One found through another that is found here turns up when the rules run on from those.
        let found = self.other_uses(&unproven, stratum)?;
        for ((triple, from), found) in unproven.iter_mut().zip(found) {
            match found {
                Some((rule, premises)) => {
                    let row = self.store.row(triple);
                    if row.is_none_or(|row| self.store.proof(row).is_none()) {
                        self.add(*triple, rule, &premises);
                    }
                    *from = usize::MAX;
                },
                None => *from = stratum + 1,
            }
        }
        unproven.retain(|(_, from)| *from != usize::MAX);
        let edit = self.edit.as_mut().expect("an edit in progress");
        edit.unproven.extend(unproven);
        Ok(())
    }

    /// For each statement, a use of a rule that still concludes it, from the stratum it names up to
    /// `last`.
    fn other_uses(
        &self,
        unproven: &[([Id; 3], usize)],
        last: usize,
    ) -> Result<Vec<Option<OtherUse>>, RuleEvalError> {
        // A recorded use still stands: had its premises changed, its rule would have started over.
        let recorded = |triple: &[Id; 3]| {
            let mut uses = self.recorded.get(triple)?.iter();
            uses.find(|(rule, _)| {
                let made_in = rule
                    .checked_sub(1)
                    .map_or(0, |index| self.rules[index].stratum);
                made_in <= last
            })
            .cloned()
        };
        let mut found: Vec<_> = unproven
            .iter()
            .map(|(triple, _)| recorded(triple))
            .collect();
        let mut by_predicate = IdMap::<Id, Vec<usize>>::default();
        for (at, (triple, _)) in unproven.iter().enumerate() {
            if found[at].is_none() {
                by_predicate.entry(triple[1]).or_default().push(at);
            }
        }
        for (index, rule) in self.rules.iter().enumerate() {
            // One that starts over will find the statement itself.
            if rule.stratum > last || rule.seen.is_none() {
                continue;
            }
            for mut backward in self.backwards(index) {
                let concluded: &mut dyn Iterator<Item = usize> = match backward.predicate() {
                    Some(id) => &mut by_predicate.get(&id).into_iter().flatten().copied(),
                    None => &mut (0..unproven.len()),
                };
                for at in concluded {
                    let (triple, from) = unproven[at];
                    if found[at].is_some() || rule.stratum < from {
                        continue;
                    }
                    backward.each(triple, &mut |premises| {
                        found[at] = Some((index + 1, premises.into()));
                        false
                    })?;
                }
            }
        }
        Ok(found)
    }

    /// Takes back everything one rule concluded and lets it run again from the start.
    fn retract(&mut self, index: usize) {
        self.rules[index].seen = None;
        self.recorded.retain(|_, uses| {
            uses.retain(|(rule, _)| *rule != index + 1);
            !uses.is_empty()
        });
        let concluded: Vec<_> = self
            .store
            .alive()
            .filter(|&row| {
                self.store
                    .proof(row)
                    .is_some_and(|(rule, _)| rule == index + 1)
            })
            .collect();
        for row in concluded {
            if self.store.is_held(row) {
                let triple = self.store.triple(row);
                let edit = self.edit.as_mut().expect("an edit in progress");
                edit.touch(&self.store, triple);
                edit.unproven.push((triple, 0));
                self.store.forget_proof(row);
            } else {
                self.withdraw(row);
            }
        }
    }

    /// Notes what earlier strata added, for the rules that read it as a whole.
    fn note_new(&mut self) {
        let edit = self.edit.as_mut().expect("an edit in progress");
        let end = self.store.end();
        for row in edit.from..end {
            edit.changed.insert(self.store.triple(row)[1]);
        }
        edit.from = end;
    }

    fn pack(&mut self) {
        let Some(numbers) = self.store.pack() else {
            return;
        };
        for premises in self
            .recorded
            .values_mut()
            .flatten()
            .map(|(_, premises)| premises)
        {
            for premise in premises {
                *premise = Premise::new(numbers[&premise.row()], premise.ground());
            }
        }
        self.homes = std::mem::take(&mut self.homes)
            .into_iter()
            .map(|(row, homes)| (numbers[&row], homes))
            .collect();
        let end = self.store.end();
        self.rules.iter_mut().for_each(|rule| rule.seen = Some(end));
    }
}
