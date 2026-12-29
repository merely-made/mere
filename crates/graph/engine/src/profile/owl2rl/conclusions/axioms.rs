// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use super::*;

impl Search<'_> {
    pub(super) fn ground(&mut self, q: &Quad) -> Answer {
        let s = subject(q);
        let p = pred(q);
        let o = &q.object;
        if p == owl("differentFrom") {
            return self.different(&s, o);
        }
        if p == ty() && *o == owl("TransitiveProperty") {
            for edge in self.objects(&s, owl("propertyChainAxiom"))? {
                if let Some((chain, mut proof)) = self.list(&edge.object)?
                    && chain == [s.clone(), s.clone()]
                {
                    proof.push(edge);
                    return Ok(proof);
                }
            }
            return Err(Verdict::Unknown);
        }
        if p == Term::from(rdfs::RANGE) {
            let Some((low, high)) = bounds(o) else {
                return Err(Verdict::Unsupported);
            };
            let mut interval = (i128::MIN, i128::MAX);
            let mut proof = vec![];
            for r in self.objects(&s, rdfs::RANGE.into())? {
                if let Some((a, b)) = bounds(&r.object) {
                    interval = (a.max(interval.0), b.min(interval.1));
                    proof.push(r);
                }
            }
            if !proof.is_empty()
                && interval.0 <= interval.1
                && low <= interval.0
                && interval.1 <= high
            {
                return Ok(proof);
            }
            return Err(Verdict::Unknown);
        }
        if &s == o {
            if let Some(a) = self.one(&p, ty(), &owl("ReflexiveProperty"))? {
                return Ok(vec![a]);
            }
            return Err(Verdict::Unknown);
        }
        Err(Verdict::Unsupported)
    }
    pub(super) fn apart(
        &mut self,
        x: &Term,
        y: &Term,
        classes: bool,
    ) -> Result<Option<Proof>, Verdict> {
        if x == y {
            return Ok(None);
        }
        let (relation, kind) = if classes {
            ("disjointWith", "AllDisjointClasses")
        } else {
            ("propertyDisjointWith", "AllDisjointProperties")
        };
        for (a, b) in [(x, y), (y, x)] {
            if let Some(q) = self.one(a, owl(relation), b)? {
                return Ok(Some(vec![q]));
            }
        }
        for set in self.find(None, Some(&ty()), Some(&owl(kind)))? {
            for link in self.objects(&subject(&set), owl("members"))? {
                if let Some((items, mut proof)) = self.list(&link.object)?
                    && items.contains(x)
                    && items.contains(y)
                {
                    proof.extend([link, set]);
                    return Ok(Some(proof));
                }
            }
        }
        Ok(None)
    }
    fn distinct_pair(&mut self, x: &Term, y: &Term) -> Result<Option<Quad>, Verdict> {
        if let Some(q) = self.one(x, owl("differentFrom"), y)? {
            return Ok(Some(q));
        }
        self.one(y, owl("differentFrom"), x)
    }
    pub(super) fn different(&mut self, x: &Term, y: &Term) -> Answer {
        if let Some(q) = self.distinct_pair(x, y)? {
            return Ok(vec![q]);
        }
        // In each orientation compare edges with a common far end (disjoint
        // properties) or with demonstrably different far ends (functionality).
        for inverse in [false, true] {
            let mut edges = |t: &Term| {
                if inverse {
                    self.find(None, None, Some(t))
                } else {
                    self.find(Some(t), None, None)
                }
            };
            let left = edges(x)?;
            let right = edges(y)?;
            let far = |q: &Quad| {
                if inverse {
                    subject(q)
                } else {
                    q.object.clone()
                }
            };
            for a in &left {
                for b in &right {
                    self.step()?;
                    let (u, v) = (far(a), far(b));
                    if u == v && a.predicate != b.predicate {
                        if let Some(mut proof) = self.apart(&pred(a), &pred(b), false)? {
                            proof.extend([a.clone(), b.clone()]);
                            return Ok(proof);
                        }
                    } else if u != v && a.predicate == b.predicate {
                        let kind = if inverse {
                            "InverseFunctionalProperty"
                        } else {
                            "FunctionalProperty"
                        };
                        if let Some(f) = self.one(&pred(a), ty(), &owl(kind))?
                            && let Some(d) = self.distinct_pair(&u, &v)?
                        {
                            return Ok(vec![a.clone(), b.clone(), f, d]);
                        }
                    }
                }
            }
        }
        Err(Verdict::Unknown)
    }

    pub(super) fn excluded(&mut self, x: &Term, class: &Term) -> Answer {
        for a in self.objects(x, ty())? {
            if let Some(mut proof) = self.apart(&a.object, class, true)? {
                proof.push(a);
                return Ok(proof);
            }
        }
        // A qualified bound of one and an already distinct qualifying filler
        // exclude x. Lack of positive membership alone is never evidence.
        for edge in self.find(None, None, Some(x))? {
            let parent = subject(&edge);
            for link in self.objects(&parent, ty())? {
                let r = &link.object;
                let Some(on) = self.one(r, owl("onClass"), class)? else {
                    continue;
                };
                let Some(prop) = self.one(r, owl("onProperty"), &pred(&edge))? else {
                    continue;
                };
                let Some(kind) = self.one(r, ty(), &owl("Restriction"))? else {
                    continue;
                };
                let Some(max) = self
                    .objects(r, owl("maxQualifiedCardinality"))?
                    .into_iter()
                    .find(|q| one(&q.object))
                else {
                    continue;
                };
                for sibling in self.objects(&parent, pred(&edge))? {
                    if let Some(member) = self.one(&sibling.object, ty(), class)?
                        && let Some(d) = self.distinct_pair(x, &sibling.object)?
                    {
                        return Ok(vec![edge, link, on, prop, kind, max, sibling, member, d]);
                    }
                }
            }
        }
        Err(Verdict::Unknown)
    }
}
pub(super) fn one(t: &Term) -> bool {
    matches!(t,Term::Literal(l) if l.value()=="1"&&bounds(&Term::from(l.datatype())).is_some_and(|(lo,hi)|lo<=1&&hi>=1))
}
// Value spaces, not the lexical bounds of the strings naming them.
fn bounds(t: &Term) -> Option<(i128, i128)> {
    let Term::NamedNode(n) = t else { return None };
    let (min, max) = (i128::MIN, i128::MAX);
    Some(
        match n
            .as_str()
            .strip_prefix("http://www.w3.org/2001/XMLSchema#")?
        {
            "integer" => (min, max),
            "positiveInteger" => (1, max),
            "negativeInteger" => (min, -1),
            "nonPositiveInteger" => (min, 0),
            "nonNegativeInteger" => (0, max),
            "byte" => (i8::MIN.into(), i8::MAX.into()),
            "unsignedByte" => (0, u8::MAX.into()),
            "short" => (i16::MIN.into(), i16::MAX.into()),
            "unsignedShort" => (0, u16::MAX.into()),
            "int" => (i32::MIN.into(), i32::MAX.into()),
            "unsignedInt" => (0, u32::MAX.into()),
            "long" => (i64::MIN.into(), i64::MAX.into()),
            "unsignedLong" => (0, u64::MAX.into()),
            _ => return None,
        },
    )
}
