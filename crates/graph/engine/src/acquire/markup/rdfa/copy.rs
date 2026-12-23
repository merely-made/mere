//! [Property copying](https://www.w3.org/TR/html-rdfa/#property-copying): a page states some
//! properties once, as a pattern, and other things take them over with `rdfa:copy`.

use std::collections::{HashMap, HashSet};

use oxrdf::vocab::rdf;
use oxrdf::{NamedNodeRef, NamedOrBlankNode, Quad, Term};

use super::super::statements::Statements;

const COPY: NamedNodeRef<'_> = NamedNodeRef::new_unchecked("http://www.w3.org/ns/rdfa#copy");
const PATTERN: NamedNodeRef<'_> = NamedNodeRef::new_unchecked("http://www.w3.org/ns/rdfa#Pattern");

pub(super) fn patterns(out: &mut Statements) {
    if !out.quads.iter().any(|(_, quad)| quad.predicate == COPY) {
        return;
    }
    let mut patterns: HashMap<NamedOrBlankNode, Vec<(usize, Quad)>> = (out.quads.iter())
        .filter(|(_, quad)| is_pattern(quad))
        .map(|(_, quad)| (quad.subject.clone(), Vec::new()))
        .collect();
    let mut copies: HashMap<NamedOrBlankNode, Vec<NamedOrBlankNode>> = HashMap::new();
    for (place, quad) in &out.quads {
        if let Some(statements) = patterns.get_mut(&quad.subject) {
            statements.push((*place, quad.clone()));
        }
    }
    let target = |quad: &Quad| {
        NamedOrBlankNode::try_from(quad.object.clone())
            .ok()
            .filter(|target| quad.predicate == COPY && patterns.contains_key(target))
    };
    for (_, quad) in &out.quads {
        if let Some(target) = target(quad) {
            copies.entry(quad.subject.clone()).or_default().push(target);
        }
    }

    let used: HashSet<_> = copies.values().flatten().cloned().collect();
    let mut kept = Vec::new();
    for (place, quad) in &out.quads {
        let copied = target(quad).is_some();
        let becomes_pattern = is_pattern(quad) && copies.contains_key(&quad.subject);
        if !copied && !becomes_pattern && !used.contains(&quad.subject) {
            kept.push((*place, quad.clone()));
        }
    }
    out.quads = kept;
    for subject in copies.keys().filter(|subject| !used.contains(*subject)) {
        let mut reached = HashSet::new();
        let mut pending: Vec<_> = copies[subject].iter().collect();
        while let Some(pattern) = pending.pop() {
            out.work.step();
            if out.too_much() {
                return;
            }
            if !reached.insert(pattern) {
                continue;
            }
            pending.extend(copies.get(pattern).into_iter().flatten());
            for (place, quad) in &patterns[pattern] {
                if target(quad).is_none() && !is_pattern(quad) {
                    let Quad {
                        predicate, object, ..
                    } = quad.clone();
                    out.add(*place, subject.clone(), predicate, object);
                }
            }
        }
    }
}

fn is_pattern(quad: &Quad) -> bool {
    quad.predicate == rdf::TYPE && matches!(&quad.object, Term::NamedNode(n) if *n == PATTERN)
}
