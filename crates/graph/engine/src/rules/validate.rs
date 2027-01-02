use std::collections::BTreeSet;

use oxrdf::Variable;
use spargebra::algebra::{
    AggregateExpression, Expression, PropertyPathExpression, QueryExpression,
};
use spargebra::term::{NamedNodePattern, TermTemplate, TripleTemplate};
use spargebra::vocab::sparql as op;

use super::{
    RuleError, ValidatedRule,
    parse::{expression, query_pattern},
};

pub(super) enum Element {
    Triples(String),
    Filter(String),
    Assignment(Variable, String),
    Negation {
        ground: bool,
        elements: Vec<Element>,
    },
    Group(Group),
}

pub(super) struct Group {
    pub keys: Vec<Variable>,
    pub elements: Vec<Element>,
    pub aggregations: Vec<(Variable, AggregateExpression)>,
}

pub(super) type Names = BTreeSet<String>;

fn ill_formed(message: impl Into<String>) -> RuleError {
    RuleError::IllFormed(message.into())
}

pub(super) fn express_variables(expr: &Expression, names: &mut Names) {
    use Expression::*;
    match expr {
        Variable(var) | Bound(var) => {
            names.insert(var.as_str().to_owned());
        },
        Or(a, b) | And(a, b) => {
            express_variables(a, names);
            express_variables(b, names);
        },
        If(a, b, c) => {
            express_variables(a, names);
            express_variables(b, names);
            express_variables(c, names);
        },
        In(first, others) => {
            express_variables(first, names);
            for other in others {
                express_variables(other, names);
            }
        },
        Coalesce(args) | FunctionCall(_, args) => {
            for arg in args {
                express_variables(arg, names);
            }
        },
        NamedNode(_) | Literal(_) | Exists(_) => {},
    }
}

fn triple_variables(triple: &TripleTemplate, names: &mut Names) {
    for term in [&triple.subject, &triple.object] {
        match term {
            TermTemplate::Variable(var) => {
                names.insert(var.as_str().to_owned());
            },
            TermTemplate::Triple(triple) => triple_variables(triple, names),
            _ => {},
        }
    }
    if let NamedNodePattern::Variable(var) = &triple.predicate {
        names.insert(var.as_str().to_owned());
    }
}

pub(super) fn contains_variable(triple: &TripleTemplate) -> bool {
    let mut names = Names::new();
    triple_variables(triple, &mut names);
    !names.is_empty()
}

pub(super) fn allocates_blank(triple: &TripleTemplate) -> bool {
    [&triple.subject, &triple.object]
        .iter()
        .any(|term| match term {
            TermTemplate::BlankNode(_) => true,
            TermTemplate::Triple(triple) => allocates_blank(triple),
            _ => false,
        })
}

pub(super) fn allocates_head(triple: &TripleTemplate) -> bool {
    [&triple.subject, &triple.object]
        .iter()
        .any(|term| match term {
            TermTemplate::BlankNode(_) => true,
            TermTemplate::Triple(triple) => {
                let mut names = Names::new();
                triple_variables(triple, &mut names);
                !names.is_empty() || allocates_head(triple)
            },
            _ => false,
        })
}

fn scope(
    elements: &[Element],
    mut visible: Names,
    mut used: Names,
    prologue: &str,
    base: Option<&str>,
) -> Result<(Names, Names), RuleError> {
    use Element::*;
    for element in elements {
        match element {
            Triples(text) => {
                let pattern = query_pattern(prologue, text, base)?;
                let visible_in_text = super::parse::canonical::variables(text);
                let mut vars = Names::new();
                pattern.on_in_scope_variable(|var| {
                    if visible_in_text.contains(var.as_str()) {
                        vars.insert(var.as_str().to_owned());
                    }
                });
                if let Some(var) = vars.intersection(&used).next() {
                    return Err(ill_formed(format!(
                        "?{var} was already used in another pattern"
                    )));
                }
                visible.extend(vars);
            },
            Filter(_) | Assignment(..) => {
                let (text, target) = match element {
                    Filter(text) => (text, None),
                    Assignment(var, expression) => (expression, Some(var)),
                    _ => unreachable!(),
                };
                let expression = expression(target, text, prologue, base)?;
                let mut names = Names::new();
                express_variables(&expression, &mut names);
                if let Some(var) = names.difference(&visible).next() {
                    return Err(ill_formed(format!(
                        "?{var} has no value at this expression"
                    )));
                }
                if let Some(var) = target {
                    if used.contains(var.as_str()) || !visible.insert(var.as_str().to_owned()) {
                        return Err(ill_formed(format!("{var} is already bound")));
                    }
                }
            },
            Negation { elements, .. } => {
                let (inside, nested_used) =
                    scope(elements, visible.clone(), used.clone(), prologue, base)?;
                used.extend(
                    inside
                        .union(&nested_used)
                        .filter(|var| !visible.contains(*var))
                        .cloned(),
                );
            },
            Group(group) => {
                let keys: Names = group
                    .keys
                    .iter()
                    .map(|key| key.as_str().to_owned())
                    .collect();
                let group_in_scope: Names = visible.intersection(&keys).cloned().collect();
                let mut group_in_use = used.clone();
                group_in_use.extend(visible.difference(&keys).cloned());
                let (inside, nested_used) = scope(
                    &group.elements,
                    group_in_scope,
                    group_in_use,
                    prologue,
                    base,
                )?;
                if let Some(var) = keys.difference(&inside).next() {
                    return Err(ill_formed(format!("group key ?{var} is unbound")));
                }
                let mut targets = Names::new();
                for (target, source) in &group.aggregations {
                    let target = target.as_str().to_owned();
                    if used.contains(&target)
                        || visible.contains(&target)
                        || inside.contains(&target)
                        || nested_used.contains(&target)
                        || !targets.insert(target.clone())
                    {
                        return Err(ill_formed(format!(
                            "aggregation target ?{target} is already in use"
                        )));
                    }
                    if let AggregateExpression::FunctionCall {
                        expr: Expression::Variable(var),
                        ..
                    } = source
                        && !inside.contains(var.as_str())
                    {
                        return Err(ill_formed(format!("aggregation argument {var} is unbound")));
                    }
                }
                visible.extend(keys);
                visible.extend(targets);
                used.extend(
                    inside
                        .union(&nested_used)
                        .filter(|var| !visible.contains(*var))
                        .cloned(),
                );
            },
        }
    }
    Ok((visible, used))
}

pub(super) fn well_formed(
    head: &[TripleTemplate],
    elements: &[Element],
    prologue: &str,
    base: Option<&str>,
) -> Result<(), RuleError> {
    let (visible, _) = scope(elements, Names::new(), Names::new(), prologue, base)?;
    let mut names = Names::new();
    for triple in head {
        triple_variables(triple, &mut names);
    }
    if let Some(var) = names.difference(&visible).next() {
        return Err(ill_formed(format!("head variable ?{var} has no value")));
    }
    Ok(())
}

fn path_matches(path: &PropertyPathExpression, predicate: &NamedNodePattern) -> bool {
    use PropertyPathExpression::*;
    let NamedNodePattern::NamedNode(predicate) = predicate else {
        return true;
    };
    match path {
        Link(node) => predicate == node,
        Inv(path) | ZeroOrMorePath(path) | OneOrMorePath(path) | ZeroOrOnePath(path) => {
            path_matches(path, &predicate.clone().into())
        },
        Seq(a, b) | Alt(a, b) => {
            path_matches(a, &predicate.clone().into()) || path_matches(b, &predicate.clone().into())
        },
        Nps(excluded) => !excluded.contains(predicate),
    }
}

#[derive(Clone, PartialEq, Eq)]
enum Operand {
    Variable(bool, String),
    Constant(String),
    Triple(Box<[Operand; 3]>),
}

fn operands(triple: &TripleTemplate, head: bool) -> [Operand; 3] {
    let predicate = match &triple.predicate {
        NamedNodePattern::Variable(var) => Operand::Variable(head, var.to_string()),
        NamedNodePattern::NamedNode(node) => Operand::Constant(node.to_string()),
    };
    [
        operand(&triple.subject, head),
        predicate,
        operand(&triple.object, head),
    ]
}

fn operand(term: &TermTemplate, head: bool) -> Operand {
    match term {
        TermTemplate::Variable(var) => Operand::Variable(head, var.to_string()),
        TermTemplate::BlankNode(node) if !head => Operand::Variable(head, node.to_string()),
        TermTemplate::Triple(triple) => Operand::Triple(Box::new(operands(triple, head))),
        term => Operand::Constant(term.to_string()),
    }
}

fn resolve(operand: Operand, bindings: &[(Operand, Operand)]) -> Operand {
    if let Some((_, value)) = bindings.iter().find(|(var, _)| var == &operand) {
        return resolve(value.clone(), bindings);
    }
    if let Operand::Triple(terms) = operand {
        return Operand::Triple(Box::new(terms.map(|term| resolve(term, bindings))));
    }
    operand
}

fn contains(operand: &Operand, variable: &Operand) -> bool {
    operand == variable
        || matches!(operand, Operand::Triple(terms) if terms.iter().any(|term| contains(term, variable)))
}

fn triples_match(body: &spargebra::term::TriplePattern, head: &TripleTemplate) -> bool {
    if let (NamedNodePattern::Variable(_), NamedNodePattern::NamedNode(name)) =
        (&body.predicate, &head.predicate)
        && name.as_str().starts_with(super::WORKING)
    {
        return false;
    }
    let mut pending: Vec<_> = operands(&body.clone().into(), false)
        .into_iter()
        .zip(operands(head, true))
        .collect();
    let mut bindings = Vec::new();
    while let Some((a, b)) = pending.pop() {
        let a = resolve(a, &bindings);
        let b = resolve(b, &bindings);
        if a == b {
            continue;
        }
        match (a, b) {
            (variable @ Operand::Variable(..), value)
            | (value, variable @ Operand::Variable(..))
                if !contains(&value, &variable) =>
            {
                bindings.push((variable, value))
            },
            (Operand::Triple(a), Operand::Triple(b)) => pending.extend(a.into_iter().zip(*b)),
            _ => return false,
        }
    }
    true
}

fn negative_dependencies(expression: &Expression, head: &[TripleTemplate]) -> Option<usize> {
    match expression {
        Expression::And(left, right) => {
            negative_dependencies(left, head).max(negative_dependencies(right, head))
        },
        Expression::FunctionCall(name, args) if *name == op::LOGICAL_NOT => match args.as_slice() {
            [Expression::Exists(pattern)] => dependency(pattern, head, true),
            _ => None,
        },
        _ => None,
    }
}

pub(super) fn dependency(
    body: &QueryExpression,
    head: &[TripleTemplate],
    closed: bool,
) -> Option<usize> {
    use QueryExpression::*;
    match body {
        Bgp { patterns } => patterns
            .iter()
            .any(|p| head.iter().any(|h| triples_match(p, h)))
            .then_some(usize::from(closed)),
        Path { path, .. } => head
            .iter()
            .any(|h| path_matches(path, &h.predicate))
            .then_some(usize::from(closed)),
        Join { left, right } => dependency(left, head, closed).max(dependency(right, head, closed)),
        Extend { inner, .. } => dependency(inner, head, closed),
        Filter { expr, inner } => {
            dependency(inner, head, closed).max(negative_dependencies(expr, head))
        },
        Group { inner, .. } | Project { inner, .. } => dependency(inner, head, true),
        Graph { .. } => None,
        _ => None,
    }
}

pub(super) fn stratify(rules: &mut [ValidatedRule]) -> Result<(), RuleError> {
    let edges: Vec<_> = rules
        .iter()
        .enumerate()
        .flat_map(|(to, rule)| {
            rules
                .iter()
                .enumerate()
                .filter_map(move |(from, predecessor)| {
                    dependency(&rule.body, &predecessor.head, rule.run_once)
                        .map(|distance| (from, to, distance))
                })
        })
        .collect();
    for _ in 0..rules.len() {
        let mut changed = false;
        for &(from, to, distance) in &edges {
            let level = rules[from].stratum + distance;
            if level > rules[to].stratum {
                changed = true;
                rules[to].stratum = level;
            }
        }
        if !changed {
            return Ok(());
        }
    }
    if rules.is_empty() {
        Ok(())
    } else {
        Err(RuleError::Unstratified)
    }
}
