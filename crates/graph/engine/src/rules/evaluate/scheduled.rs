// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! SHACL order barriers on the shared rule store, algebra and proof rows.
//! A scheduled evaluation owns its closure until every layer has converged.
use super::closure::Walk;
use super::store::{Premise, RowId};
use super::*;
use crate::rules::shacl::{
    Construct,
    schedule::{Operation, Selector},
    sh,
};
use oxrdf::{Literal, vocab::rdf};
use std::collections::HashMap;

type Pending = Vec<(Triple, usize, Vec<Premise>)>;
struct Run<'a> {
    closure: Closure,
    options: &'a EvalOptions,
    seed: uuid::Uuid,
    now: Literal,
    reserved: Arc<HashSet<BlankNode>>,
}

pub(in crate::rules) fn run(
    data: &IndexedDataset,
    ops: &[Operation],
    options: &EvalOptions,
    context: &RuleReplayContext,
) -> Result<Vec<DerivedFact>, RuleEvalError> {
    let (seed, now) = context.clock()?;
    let empty = crate::rules::admit("", None).map_err(|_| RuleEvalError::UnsupportedPattern)?;
    let mut closure = Closure::run(data, &empty, &RuleGraphScope::default(), options, None)?;
    let reserved = Arc::new(held::blanks(data, &closure.terms));
    closure.methods.extend(ops.iter().map(|op| op.name.clone()));
    let mut session = Run {
        closure,
        options,
        seed,
        now,
        reserved,
    };
    session.check()?;
    let mut start = 0;
    for (stratum, layer) in ops.chunk_by(|a, b| a.layer == b.layer).enumerate() {
        session.layer(stratum, start, layer)?;
        start += layer.len();
    }
    let mut facts: Vec<_> = session.closure.facts().collect();
    let temp = sh("tempTriple");
    let reifies = rdf::REIFIES;
    let marked:HashSet<_>=facts.iter().filter(|f| {
        f.quad.predicate==temp && matches!(&f.quad.object,Term::Literal(l) if l.datatype()==&oxrdf::vocab::xsd::BOOLEAN && matches!(l.value(),"true"|"1"))
    }).map(|f|f.quad.subject.clone()).collect();
    let hidden: HashSet<_> = facts
        .iter()
        .filter(|f| f.quad.predicate == reifies && marked.contains(&f.quad.subject))
        .filter_map(|f| match &f.quad.object {
            Term::Triple(t) => Some(t.as_ref().clone().in_graph(oxrdf::GraphName::DefaultGraph)),
            _ => None,
        })
        .collect();
    facts.retain(|f| !hidden.contains(&f.quad) && !marked.contains(&f.quad.subject));
    session.check()?;
    Ok(facts)
}

impl Run<'_> {
    fn check(&self) -> Result<(), RuleEvalError> {
        if self
            .options
            .cancellation
            .as_ref()
            .is_some_and(CancellationToken::is_cancelled)
        {
            return Err(RuleEvalError::Cancelled);
        }
        if let Some(max) = self.options.max_statements
            && self.closure.store.end() as usize > max
        {
            return Err(RuleEvalError::StatementLimit { max });
        }
        Ok(())
    }
    fn layer(
        &mut self,
        stratum: usize,
        start: usize,
        ops: &[Operation],
    ) -> Result<(), RuleEvalError> {
        // Expected values belong to one layer. An explicit inference of the
        // very same triple promotes it out of the temporary set.
        let mut computed = self.compute(start, ops)?;
        let passes = self.options.max_passes_per_stratum;
        // Run-once rules have their own iteration, even when their order
        // is numerically later than that of a repeating rule.
        for pass in 0..=passes {
            let mut changed = false;
            let mut index = start;
            for group in ops.chunk_by(|a, b| a.order == b.order) {
                let mut pending = vec![];
                for op in group {
                    self.check()?;
                    index += 1;
                    if op.once != (pass == 0) {
                        continue;
                    }
                    let focus = match &op.targets {
                        None => vec![Solution::new(Bindings::default(), vec![])],
                        Some(selector) => self.focus(selector)?,
                    };
                    for seed in focus {
                        for (q, query) in op.queries.iter().enumerate() {
                            self.apply(
                                query,
                                index,
                                &format!("pass:{pass}:{q}"),
                                &seed,
                                &mut pending,
                            )?;
                        }
                    }
                }
                // Nothing in this group could read a peer's output.
                for (triple, rule, proof) in pending {
                    let ids = self.closure.terms.intern_triple(&triple);
                    if let Some(row) = self.closure.store.row(&ids)
                        && computed.remove(&row)
                    {
                        self.closure.store.forget_proof(row);
                    }
                    changed |= self.closure.conclude(&triple, rule, proof);
                    self.check()?;
                }
            }
            if pass != 0 && !changed {
                for row in computed {
                    self.closure.store.withdraw(row)
                }
                return Ok(());
            }
        }
        Err(RuleEvalError::FixedPointLimit { stratum, passes })
    }
    fn compute(
        &mut self,
        start: usize,
        ops: &[Operation],
    ) -> Result<HashSet<RowId>, RuleEvalError> {
        let mut pending = vec![];
        let mut defaults = vec![];
        let this = Variable::new_unchecked("this");
        for (i, op) in ops.iter().enumerate() {
            let method = start + i + 1;
            for property in &op.computed {
                for focus in self.focus(&property.targets)? {
                    for (q, value) in property.values.iter().enumerate() {
                        self.apply(value, method, &format!("compute:{q}"), &focus, &mut pending)?;
                    }
                    if let Some(value) = &property.default
                        && let Ok(s) =
                            NamedOrBlankNode::try_from(focus.bindings.variables[&this].clone())
                    {
                        defaults.push((
                            Triple::new(s, property.path.clone(), value.clone()),
                            method,
                            focus.premises,
                        ));
                    }
                }
            }
        }
        let mut added = HashSet::new();
        for (default, batch) in [(false, pending), (true, defaults)] {
            for (triple, method, proof) in batch {
                let ids = self.closure.terms.intern_triple(&triple);
                if default {
                    let reach = store::Reach {
                        rows: 0..self.closure.store.end(),
                        ground: false,
                        working: true,
                    };
                    if self
                        .closure
                        .store
                        .matching([Some(ids[0]), Some(ids[1]), None], &reach)
                        .next()
                        .is_some()
                    {
                        continue;
                    }
                }
                if self.closure.store.row(&ids).is_none() {
                    self.closure.conclude(&triple, method, proof);
                    added.insert(self.closure.store.row(&ids).expect("new value"));
                    self.check()?;
                }
            }
        }
        Ok(added)
    }

    /// Run only the lowered selector in an isolated copy of this order's
    /// snapshot. Its numbered held rows are shared with the parent. Working
    /// predicates and negative condition caches never escape the selector.
    fn focus(&self, selector: &Selector) -> Result<Vec<Solution>, RuleEvalError> {
        self.check()?;
        let mut snapshot = self.closure.clone();
        let base = snapshot.store.end();
        snapshot.compile(&selector.helpers);
        snapshot.settle(self.options)?;
        let Some(p) = snapshot.terms.get(selector.focus.clone()) else {
            return Ok(vec![]);
        };
        let mut walk = Walk::default();
        let mut focus = vec![];
        for row in base..snapshot.store.end() {
            let [s, pred, o] = snapshot.store.triple(row);
            if s != p || pred != p {
                continue;
            }
            let mut bindings = Bindings::default();
            bindings
                .variables
                .insert(Variable::new_unchecked("this"), snapshot.terms.term(o));
            let premises = snapshot
                .kept_rows(row, &mut walk)
                .into_iter()
                .map(|row| Premise::new(row, false))
                .collect();
            focus.push(Solution::new(bindings, premises));
        }
        focus.sort_by_cached_key(|s| s.bindings.replay_key());
        Ok(focus)
    }

    fn apply(
        &self,
        query: &Construct,
        index: usize,
        site: &str,
        focus: &Solution,
        pending: &mut Pending,
    ) -> Result<(), RuleEvalError> {
        self.check()?;
        let closure = &self.closure;
        let key = format!(
            "shacl:{site}:{}:{}",
            closure.methods[index],
            focus.bindings.replay_key()
        );
        let context = algebra::Context {
            store: &closure.store,
            scheduled: Some(self.options),
            anonymous: None,
            terms: &closure.terms,
            base_iri: None,
            replay: Some(replay::Site::new(
                self.seed,
                &self.now,
                &self.reserved,
                &key,
                index,
            )),
        };
        let mut solutions = context.run(&query.pattern, false, &focus.bindings)?;
        // Stabilize fresh labels without altering which rows survived LIMIT.
        solutions.sort_by_cached_key(|s| s.bindings.order_key());
        let mut walk = Walk::default();
        for (i, solution) in solutions.into_iter().enumerate() {
            self.check()?;
            let mut allocated = HashMap::new();
            let mut blank = |label: &BlankNode| {
                let j = allocated.len();
                allocated
                    .entry(label.clone())
                    .or_insert_with(|| {
                        fresh_blank(
                            &format!("{}:{key}:{index}:{i}:{j}", self.seed),
                            &self.reserved,
                        )
                    })
                    .clone()
            };
            // Resolve to held premises before temporary rows can disappear.
            let mut proof = focus.premises.clone();
            for premise in solution.premises {
                if closure.store.is_held(premise.row()) {
                    proof.push(premise)
                } else {
                    proof.extend(
                        closure
                            .kept_rows(premise.row(), &mut walk)
                            .into_iter()
                            .map(|r| Premise::new(r, false)),
                    )
                }
            }
            proof.sort_unstable();
            proof.dedup();
            for head in &query.template {
                if let Some(triple) = instantiate(head, &solution.bindings, &mut blank) {
                    pending.push((triple, index, proof.clone()));
                }
            }
        }
        Ok(())
    }
}
