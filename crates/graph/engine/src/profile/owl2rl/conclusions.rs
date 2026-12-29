// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Bounded, positive proofs against a selected read. This is not an OWL decision
//! procedure: absence of a proof never licenses a negative answer. A witness for
//! a class expression or list lives only in the goal, never in the stored closure.
use crate::{dataset::IndexedRead, query::CancellationToken};
use oxrdf::{
    BlankNode, GraphName, NamedNode, Quad, Term,
    vocab::{rdf, rdfs},
};
use std::collections::{HashMap, HashSet};

mod axioms;
mod expressions;
#[cfg(test)]
mod tests;

#[derive(Clone)]
pub struct Options {
    pub max_goal: usize,
    pub max_steps: usize,
    pub cancellation: Option<CancellationToken>,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            max_goal: 128,
            max_steps: 100_000,
            cancellation: None,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Premises from this read, including derived facts where selected.
    Proved {
        support: Vec<Quad>,
    },
    Unknown,
    Unsupported,
    Limit,
    Cancelled,
}

/// Check the conjunction in the default graph. Blank labels are existential
/// across the whole request. Named graphs are not silently unioned.
pub fn check(read: &IndexedRead, goal: &[Quad], options: &Options) -> Verdict {
    let mut search = Search {
        read,
        options,
        left: options.max_steps,
    };
    match search.prove(goal) {
        Ok(mut support) => {
            support.sort_by_cached_key(ToString::to_string);
            support.dedup();
            Verdict::Proved { support }
        },
        Err(v) => v,
    }
}
type Proof = Vec<Quad>;
type Answer = Result<Proof, Verdict>;
struct Search<'a> {
    read: &'a IndexedRead,
    options: &'a Options,
    left: usize,
}
fn iri(iri: &str) -> Term {
    NamedNode::new_unchecked(iri).into()
}
fn owl(local: &str) -> Term {
    iri(&format!("http://www.w3.org/2002/07/owl#{local}"))
}
fn ty() -> Term {
    rdf::TYPE.into()
}
fn subject(q: &Quad) -> Term {
    q.subject.clone().into()
}
fn pred(q: &Quad) -> Term {
    q.predicate.clone().into()
}
fn labels(q: &Quad) -> impl Iterator<Item = BlankNode> {
    [subject(q), q.object.clone()].into_iter().filter_map(|t| {
        if let Term::BlankNode(b) = t {
            Some(b)
        } else {
            None
        }
    })
}
fn bind(t: &Term, b: &HashMap<BlankNode, Term>) -> Option<Term> {
    if let Term::BlankNode(k) = t {
        b.get(k).cloned()
    } else {
        Some(t.clone())
    }
}
impl Search<'_> {
    fn step(&mut self) -> Result<(), Verdict> {
        if self
            .options
            .cancellation
            .as_ref()
            .is_some_and(CancellationToken::is_cancelled)
        {
            return Err(Verdict::Cancelled);
        }
        self.left = self.left.checked_sub(1).ok_or(Verdict::Limit)?;
        Ok(())
    }
    fn prove(&mut self, goal: &[Quad]) -> Answer {
        self.step()?;
        if goal.len() > self.options.max_goal {
            return Err(Verdict::Limit);
        }
        if goal
            .iter()
            .any(|q| q.graph_name != GraphName::DefaultGraph || matches!(q.object, Term::Triple(_)))
        {
            return Err(Verdict::Unsupported);
        }
        let mut remaining = goal.to_vec();
        let mut proof = vec![];
        while let Some(q) = remaining.pop() {
            let mut vars: HashSet<_> = labels(&q).collect();
            if vars.is_empty() {
                let mut direct = self.find(Some(&subject(&q)), Some(&pred(&q)), Some(&q.object))?;
                if direct.is_empty() {
                    direct = self.ground(&q)?;
                }
                proof.extend(direct);
                continue;
            }
            let mut component = vec![q];
            // Never split a shared witness across independent proofs.
            loop {
                let before = remaining.len();
                for i in (0..before).rev() {
                    self.step()?;
                    if labels(&remaining[i]).any(|b| vars.contains(&b)) {
                        let q = remaining.swap_remove(i);
                        vars.extend(labels(&q));
                        component.push(q);
                    }
                }
                if before == remaining.len() {
                    break;
                }
            }
            if let Some(direct) = self.join(&component)? {
                proof.extend(direct);
            } else {
                proof.extend(self.expression(&component)?);
            }
        }
        Ok(proof)
    }
    fn join(&mut self, goal: &[Quad]) -> Result<Option<Proof>, Verdict> {
        let mut stack = vec![(HashMap::new(), vec![])];
        while let Some((vars, proof)) = stack.pop() {
            let Some(q) = goal.get(proof.len()) else {
                return Ok(Some(proof));
            };
            let s = subject(q);
            for fact in self.find(
                bind(&s, &vars).as_ref(),
                Some(&pred(q)),
                bind(&q.object, &vars).as_ref(),
            )? {
                self.step()?;
                let mut row = vars.clone();
                let mut valid = true;
                for (key, t) in [(&s, subject(&fact)), (&q.object, fact.object.clone())] {
                    if let Term::BlankNode(k) = key
                        && row.insert(k.clone(), t.clone()).is_some_and(|x| x != t)
                    {
                        valid = false;
                    }
                }
                if valid {
                    let mut next = proof.clone();
                    next.push(fact);
                    stack.push((row, next));
                }
            }
        }
        Ok(None)
    }
    fn find(&mut self, s: Option<&Term>, p: Option<&Term>, o: Option<&Term>) -> Answer {
        self.step()?;
        let s = match s {
            Some(t) => match t.clone().try_into() {
                Ok(n) => Some(n),
                Err(_) => return Ok(vec![]),
            },
            None => None,
        };
        let p = match p {
            Some(Term::NamedNode(n)) => Some(n),
            Some(_) => return Ok(vec![]),
            None => None,
        };
        let mut rows = vec![];
        for q in self
            .read
            .quads_matching(s.as_ref(), p, o, Some(&GraphName::DefaultGraph))
        {
            self.step()?;
            rows.push(q);
        }
        rows.sort_by_cached_key(ToString::to_string);
        Ok(rows)
    }
    fn one(&mut self, s: &Term, p: Term, o: &Term) -> Result<Option<Quad>, Verdict> {
        Ok(self.find(Some(s), Some(&p), Some(o))?.pop())
    }
    fn objects(&mut self, s: &Term, p: Term) -> Answer {
        self.find(Some(s), Some(&p), None)
    }
    fn list(&mut self, head: &Term) -> Result<Option<(Vec<Term>, Proof)>, Verdict> {
        let mut at = head.clone();
        let mut items = vec![];
        let mut proof = vec![];
        let mut seen = HashSet::new();
        while at != Term::from(rdf::NIL) {
            if !seen.insert(at.clone()) {
                return Ok(None);
            }
            let first = self.objects(&at, rdf::FIRST.into())?;
            let rest = self.objects(&at, rdf::REST.into())?;
            if first.len() != 1 || rest.len() != 1 {
                return Ok(None);
            }
            at = rest[0].object.clone();
            items.push(first[0].object.clone());
            proof.extend(first);
            proof.extend(rest);
        }
        Ok(Some((items, proof)))
    }
}
