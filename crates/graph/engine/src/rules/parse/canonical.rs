// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use std::collections::{BTreeMap, BTreeSet};

use oxrdf::BlankNode;
use spargebra::algebra::{Expression, GraphPattern};
use spargebra::term::{TermPattern, TriplePattern};

use super::lex::tokens;

/// The upstream parser mints random variables and blank nodes while expanding
/// syntactic sugar. Rename those identifiers by encounter order in its printout.
pub(super) fn stable_identifiers(
    printed: &str,
    authored: &BTreeSet<&str>,
    blanks: &mut BTreeMap<String, usize>,
) -> String {
    let mut result = String::with_capacity(printed.len());
    let mut variables = BTreeMap::new();
    let mut next_variable = 0;
    let mut offset = 0;
    for token in tokens(printed) {
        let start = token.as_ptr() as usize - printed.as_ptr() as usize;
        if let Some(label) = token.strip_prefix("_:") {
            let next = blanks.len();
            let id = blanks.entry(label.to_owned()).or_insert(next);
            result.push_str(&printed[offset..start]);
            result.push_str(&format!("_:b{id}"));
        } else if let Some(var) = token
            .strip_prefix('?')
            .filter(|var| !authored.contains(var))
        {
            let id = variables.entry(var).or_insert_with(|| {
                loop {
                    let name = format!("__mere_group{next_variable}");
                    next_variable += 1;
                    if !authored.contains(name.as_str()) {
                        break name;
                    }
                }
            });
            result.push_str(&printed[offset..start]);
            result.push('?');
            result.push_str(id);
        } else {
            continue;
        }
        offset = start + token.len();
    }
    result.push_str(&printed[offset..]);
    result
}

#[derive(Default)]
pub(super) struct RuleBlanks(BTreeMap<String, BlankNode>);

impl RuleBlanks {
    fn term(&mut self, term: &mut TermPattern) {
        match term {
            TermPattern::BlankNode(node) => {
                let next = self.0.len();
                *node = self
                    .0
                    .entry(node.as_str().to_owned())
                    .or_insert_with(|| BlankNode::new_unchecked(format!("b{next}")))
                    .clone();
            },
            TermPattern::Triple(triple) => self.triple(triple),
            _ => {},
        }
    }

    pub fn triple(&mut self, triple: &mut TriplePattern) {
        self.term(&mut triple.subject);
        self.term(&mut triple.object);
    }

    pub fn pattern(&mut self, pattern: &mut GraphPattern) {
        match pattern {
            GraphPattern::Bgp { patterns } => {
                for triple in patterns {
                    self.triple(triple);
                }
            },
            GraphPattern::Path {
                subject, object, ..
            } => {
                self.term(subject);
                self.term(object);
            },
            GraphPattern::Join { left, right } => {
                self.pattern(left);
                self.pattern(right);
            },
            GraphPattern::Graph { inner, .. }
            | GraphPattern::Extend { inner, .. }
            | GraphPattern::Group { inner, .. } => self.pattern(inner),
            GraphPattern::Filter { expr, inner } => {
                self.pattern(inner);
                if let Expression::Not(expr) = expr
                    && let Expression::Exists(pattern) = expr.as_mut()
                {
                    self.pattern(pattern);
                }
            },
            _ => {},
        }
    }
}
