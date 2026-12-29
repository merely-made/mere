// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use super::*;

/// Consume every arc of a proposed witness. Extra constraints cannot be proved
/// by recognizing just a subset of the syntax.
struct Goal(Proof);
impl Goal {
    fn take(&mut self, s: &Term, p: Term) -> Result<Term, Verdict> {
        let i = self
            .0
            .iter()
            .position(|q| subject(q) == *s && pred(q) == p)
            .ok_or(Verdict::Unsupported)?;
        Ok(self.0.swap_remove(i).object)
    }
    fn members(&mut self, root: &Term, link: &str) -> Result<Vec<Term>, Verdict> {
        let mut at = self.take(root, owl(link))?;
        let mut items = vec![];
        while at != Term::from(rdf::NIL) {
            if at == *root || !matches!(at, Term::BlankNode(_)) {
                return Err(Verdict::Unsupported);
            }
            if self.0.iter().any(|q| subject(q) == at && pred(q) == ty())
                && self.take(&at, ty())? != Term::from(rdf::LIST)
            {
                return Err(Verdict::Unsupported);
            }
            let member = self.take(&at, rdf::FIRST.into())?;
            if !matches!(member, Term::NamedNode(_)) {
                return Err(Verdict::Unsupported);
            }
            items.push(member);
            at = self.take(&at, rdf::REST.into())?;
        }
        Ok(items)
    }
}
impl Search<'_> {
    pub(super) fn expression(&mut self, goal: &[Quad]) -> Answer {
        let mut shape = Goal(goal.to_vec());
        let Some(i) = shape.0.iter().position(|q| {
            pred(q) == ty()
                && q.subject.is_blank_node()
                && [owl("Restriction"), owl("AllDifferent"), owl("Class")].contains(&q.object)
        }) else {
            return Err(Verdict::Unsupported);
        };
        let declaration = shape.0.swap_remove(i);
        let root = subject(&declaration);
        let proof = if declaration.object == owl("AllDifferent") {
            let items = shape.members(&root, "members")?;
            if items.len() < 2 {
                return Err(Verdict::Unsupported);
            }
            let mut proof = vec![];
            for (i, item) in items.iter().enumerate() {
                for other in &items[..i] {
                    proof.extend(self.different(item, other)?)
                }
            }
            proof
        } else if declaration.object == owl("Restriction") {
            let p = shape.take(&root, owl("onProperty"))?;
            if !matches!(p, Term::NamedNode(_))
                || !axioms::one(&shape.take(&root, owl("minCardinality"))?)
            {
                return Err(Verdict::Unsupported);
            }
            vec![
                self.one(&p, ty(), &owl("ObjectProperty"))?
                    .ok_or(Verdict::Unknown)?,
            ]
        } else if shape.0.iter().any(|q| pred(q) == owl("unionOf")) {
            let items = shape.members(&root, "unionOf")?;
            let [a] = items.as_slice() else {
                return Err(Verdict::Unsupported);
            };
            vec![self.one(a, ty(), &owl("Class"))?.ok_or(Verdict::Unknown)?]
        } else {
            let class = shape.take(&root, owl("complementOf"))?;
            let Some(link) = shape.0.pop() else {
                return Err(Verdict::Unsupported);
            };
            if !matches!(class, Term::NamedNode(_))
                || !link.subject.is_named_node()
                || pred(&link) != ty()
                || link.object != root
            {
                return Err(Verdict::Unsupported);
            }
            self.excluded(&subject(&link), &class)?
        };
        if !shape.0.is_empty() {
            return Err(Verdict::Unsupported);
        }
        Ok(proof)
    }
}
