use std::collections::{BTreeMap, BTreeSet};

use oxrdf::{BlankNode, Variable};
use spargebra::algebra::QueryExpression;
use spargebra::term::TermPattern;
use spargebra::term::{TermTemplate, TripleTemplate};

use super::lex::tokens;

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
pub(super) struct RuleBlanks {
    labels: BTreeMap<String, BlankNode>,
    pub anonymous: BTreeMap<Variable, String>,
    next: usize,
    next_label: usize,
    named: BTreeMap<String, Variable>,
}

impl RuleBlanks {
    fn term(&mut self, term: &mut TermTemplate) {
        match term {
            TermTemplate::BlankNode(node) => {
                let next = self.labels.len();
                *node = self
                    .labels
                    .entry(node.as_str().to_owned())
                    .or_insert_with(|| BlankNode::new_unchecked(format!("b{next}")))
                    .clone();
                self.next_label = self.labels.len();
            },
            TermTemplate::Triple(triple) => self.triple(triple),
            _ => {},
        }
    }

    pub fn triple(&mut self, triple: &mut TripleTemplate) {
        self.term(&mut triple.subject);
        self.term(&mut triple.object);
    }
}

// The query parser lowers blank nodes and path intermediates to variables.
// RL parses each block separately: keep two generated variables in separate
// blocks apart, and never expose one to a later authored expression.
pub(in crate::rules) fn variables(source: &str) -> BTreeSet<&str> {
    spargebra::variable_and_keyword_tokens(source)
        .filter_map(|(_, token)| token.strip_prefix(['?', '$']))
        .collect()
}

impl RuleBlanks {
    pub fn body(&mut self, part: &mut QueryExpression, source: &str, authored: &BTreeSet<&str>) {
        let visible = variables(source);
        let mut local = BTreeMap::<Variable, Variable>::new();
        let labels: BTreeSet<_> = tokens(source)
            .into_iter()
            .filter_map(|token| token.strip_prefix("_:"))
            .collect();
        walk(part, &mut |v| {
            if visible.contains(v.as_str()) {
                return;
            }
            *v = local
                .entry(v.clone())
                .or_insert_with(|| {
                    let named = labels.contains(v.as_str());
                    if named && let Some(known) = self.named.get(v.as_str()) {
                        return known.clone();
                    }
                    let label = if named && let Some(head) = self.labels.get(v.as_str()) {
                        head.as_str().to_owned()
                    } else {
                        let next = self.next_label;
                        self.next_label += 1;
                        format!("b{next}")
                    };
                    loop {
                        let text = format!("__mere_blank{}", self.next);
                        self.next += 1;
                        if !authored.contains(text.as_str()) {
                            let key = Variable::new_unchecked(text);
                            if named {
                                self.named.insert(v.as_str().to_owned(), key.clone());
                            }
                            self.anonymous.insert(key.clone(), label);
                            break key;
                        }
                    }
                })
                .clone();
        });
    }

    pub fn restore(&self, rendered: &str) -> String {
        if self.anonymous.is_empty() {
            return rendered.to_owned();
        }
        let mut out = String::new();
        let mut offset = 0;
        for (span, word) in spargebra::variable_and_keyword_tokens(rendered) {
            if let Some(var) = word.strip_prefix('?')
                && let Some(id) = self.anonymous.get(&Variable::new_unchecked(var.to_owned()))
            {
                out.push_str(&rendered[offset..span.start]);
                out.push_str("_:");
                out.push_str(id);
                offset = span.end;
            }
        }
        out.push_str(&rendered[offset..]);
        out
    }
}

fn walk(part: &mut QueryExpression, visit: &mut impl FnMut(&mut Variable)) {
    fn term(node: &mut TermPattern, visit: &mut impl FnMut(&mut Variable)) {
        match node {
            TermPattern::Variable(v) => visit(v),
            TermPattern::Triple(t) => {
                term(&mut t.subject, visit);
                term(&mut t.object, visit);
            },
            _ => {},
        }
    }
    match part {
        QueryExpression::Bgp { patterns } => {
            for t in patterns {
                term(&mut t.subject, visit);
                term(&mut t.object, visit);
            }
        },
        QueryExpression::Path {
            subject, object, ..
        } => {
            term(subject, visit);
            term(object, visit);
        },
        QueryExpression::Join { left, right } => {
            walk(left, visit);
            walk(right, visit);
        },
        _ => {},
    }
}
