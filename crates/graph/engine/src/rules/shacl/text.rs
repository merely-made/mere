//! Lowered rules written as SPARQL 1.2 RL text.

use std::collections::BTreeSet;

use oxrdf::{NamedNode, Variable};
use spargebra::algebra::Expression;
use spargebra::term::{NamedNodePattern, TermPattern, TermTemplate, TriplePattern, TripleTemplate};
use spargebra::vocab::sparql as op;

use super::super::validate::allocates_blank;
use super::body::{Item, Result};
use super::substitute::variables;

pub(super) struct RuleText {
    pub name: Option<NamedNode>,
    pub heads: Vec<TripleTemplate>,
    pub items: Vec<Item>,
    pub ground: bool,
    pub negated: bool,
}

type Names = BTreeSet<Variable>;

impl RuleText {
    pub fn text(&self) -> String {
        let name = self
            .name
            .as_ref()
            .map_or_else(String::new, |name| format!("{name} "));
        let heads: String = self.heads.iter().map(|head| format!("{head} . ")).collect();
        let ground = if self.ground { "GROUND " } else { "" };
        format!(
            "RULE {name}{{ {heads}}} WHERE {ground}{{ {}}}\n",
            elements(&self.items)
        )
    }
}

fn elements(items: &[Item]) -> String {
    items.iter().map(element).collect()
}

fn element(item: &Item) -> String {
    match item {
        Item::Triple(triple) => format!("{triple} . "),
        Item::Filter(expr) => format!("FILTER({expr}) "),
        Item::Set(variable, expr) => format!("SET({variable} := {expr}) "),
        Item::Not(items) => format!("NOT {{ {}}} ", elements(items)),
        Item::Count {
            target,
            counted,
            keys,
            inner,
        } => {
            let keys: String = keys.iter().map(|key| format!("{key} ")).collect();
            format!(
                "GROUP BY {keys}{{ {}}} [{target} := COUNT(DISTINCT {counted})] ",
                elements(inner)
            )
        },
    }
}

/// One rule per branch, or one per head triple where an assignment can fail: SPARQL then leaves
/// the variable unbound and still builds the triples that do not use it.
pub(super) fn rules(
    name: Option<NamedNode>,
    heads: Vec<TripleTemplate>,
    items: Vec<Item>,
    ground: bool,
) -> Result<Vec<RuleText>> {
    let mut bound = Names::new();
    for item in &items {
        match item {
            Item::Triple(triple) => triple_variables(triple, &mut bound),
            Item::Set(variable, _) => {
                bound.insert(variable.clone());
            },
            Item::Count { target, keys, .. } => {
                bound.insert(target.clone());
                bound.extend(keys.iter().cloned());
            },
            Item::Filter(_) | Item::Not(_) => {},
        }
    }
    let heads: Vec<_> = heads
        .into_iter()
        .filter(|head| names(head).is_subset(&bound))
        .collect();
    let needed: Vec<_> = heads
        .iter()
        .map(|head| needed(names(head), &items))
        .collect();
    let fallible = |variable: &Variable, expr: &Expression| {
        !total(expr, &items) && { needed.iter().any(|names| !names.contains(variable)) }
    };
    let split = items
        .iter()
        .any(|item| matches!(item, Item::Set(variable, expr) if fallible(variable, expr)));
    let rule = |heads, items| RuleText {
        name: name.clone(),
        heads,
        items,
        ground,
        negated: false,
    };
    if heads.is_empty() {
        return Ok(Vec::new());
    }
    if !split {
        return Ok(vec![rule(heads, items)]);
    }
    if heads.iter().any(allocates_blank)
        || items
            .iter()
            .any(|item| matches!(item, Item::Set(_, expr) if super::new_term(expr)))
    {
        return Err("an assignment that may fail in a rule that creates nodes".into());
    }
    Ok(heads
        .into_iter()
        .zip(needed)
        .map(|(head, needed)| {
            let kept = items
                .iter()
                .filter(
                    |item| !matches!(item, Item::Set(variable, _) if !needed.contains(variable)),
                )
                .cloned()
                .collect();
            rule(vec![head], kept)
        })
        .collect())
}

/// Whether the expression has a value in every solution of the items.
fn total(expr: &Expression, items: &[Item]) -> bool {
    match expr {
        Expression::Literal(_) | Expression::NamedNode(_) => true,
        Expression::FunctionCall(name, args) if *name == op::BNODE => args.is_empty(),
        Expression::FunctionCall(name, args) if *name == op::TRIPLE => {
            let [
                Expression::Variable(subject),
                Expression::NamedNode(_),
                object,
            ] = args.as_slice()
            else {
                return false;
            };
            // Whatever matched as a subject can be one again.
            let matched = items.iter().any(|item| {
                matches!(item, Item::Triple(triple)
                    if triple.subject == TermPattern::Variable(subject.clone()))
            });
            let mut bound = Names::new();
            for item in items {
                if let Item::Triple(triple) = item {
                    triple_variables(triple, &mut bound);
                }
            }
            matched && matches!(object, Expression::Variable(name) if bound.contains(name))
        },
        _ => false,
    }
}

/// The variables a head triple depends on, through filters, negations and assignments.
fn needed(mut names: Names, items: &[Item]) -> Names {
    for item in items.iter().rev() {
        match item {
            Item::Set(variable, expr) if names.contains(variable) => variables(expr, &mut names),
            Item::Set(..) => {},
            item => item_variables(item, &mut names),
        }
    }
    names
}

fn item_variables(item: &Item, names: &mut Names) {
    match item {
        Item::Triple(triple) => triple_variables(triple, names),
        Item::Filter(expr) => variables(expr, names),
        Item::Set(variable, expr) => {
            names.insert(variable.clone());
            variables(expr, names);
        },
        Item::Not(items) | Item::Count { inner: items, .. } => {
            for item in items {
                item_variables(item, names);
            }
        },
    }
}

fn names(triple: &TripleTemplate) -> Names {
    let mut names = Names::new();
    template_variables(triple, &mut names);
    names
}

fn template_variables(triple: &TripleTemplate, names: &mut Names) {
    for term in [&triple.subject, &triple.object] {
        match term {
            TermTemplate::Variable(name) => {
                names.insert(name.clone());
            },
            TermTemplate::Triple(inner) => template_variables(inner, names),
            _ => {},
        }
    }
    if let NamedNodePattern::Variable(name) = &triple.predicate {
        names.insert(name.clone());
    }
}

fn triple_variables(triple: &TriplePattern, names: &mut Names) {
    for term in [&triple.subject, &triple.object] {
        match term {
            TermPattern::Variable(name) => {
                names.insert(name.clone());
            },
            TermPattern::Triple(inner) => triple_variables(inner, names),
            _ => {},
        }
    }
    if let NamedNodePattern::Variable(name) = &triple.predicate {
        names.insert(name.clone());
    }
}
