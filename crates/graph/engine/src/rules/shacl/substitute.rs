//! Replacing variables in patterns and expressions.

use std::collections::{BTreeMap, BTreeSet};

use oxrdf::Variable;
use spargebra::algebra::{Expression, GraphPattern};
use spargebra::term::{NamedNodePattern, TermPattern, TriplePattern};

use super::body::{Item, Result, triple};

pub(super) type Substitution = BTreeMap<Variable, TermPattern>;

/// Starts the name that stands for a template parameter the rule leaves out.
pub(super) const ABSENT: &str = "__absent";

pub(super) fn value(term: &TermPattern) -> Option<Expression> {
    Some(match term {
        TermPattern::NamedNode(name) => name.clone().into(),
        TermPattern::Literal(literal) => literal.clone().into(),
        TermPattern::Variable(variable) => variable.clone().into(),
        _ => return None,
    })
}

pub(super) fn term(pattern: &TermPattern, map: &Substitution) -> TermPattern {
    match pattern {
        TermPattern::Variable(variable) => map.get(variable).unwrap_or(pattern).clone(),
        TermPattern::Triple(inner) => substitute(inner, map).map_or_else(
            || pattern.clone(),
            |inner| TermPattern::Triple(Box::new(inner)),
        ),
        _ => pattern.clone(),
    }
}

/// `None` when the result could not be a triple, so nothing can match it.
pub(super) fn substitute(pattern: &TriplePattern, map: &Substitution) -> Option<TriplePattern> {
    let subject = term(&pattern.subject, map);
    if matches!(subject, TermPattern::Literal(_) | TermPattern::Triple(_)) {
        return None;
    }
    let predicate = match &pattern.predicate {
        NamedNodePattern::Variable(variable) => match map.get(variable) {
            Some(TermPattern::NamedNode(name)) => name.clone().into(),
            Some(TermPattern::Variable(variable)) => variable.clone().into(),
            Some(_) => return None,
            None => variable.clone().into(),
        },
        named => named.clone(),
    };
    Some(triple(subject, predicate, term(&pattern.object, map)))
}

pub(super) fn substitute_items(items: &[Item], map: &Substitution) -> Result<Option<Vec<Item>>> {
    let mut result = Vec::new();
    for item in items {
        result.push(match item {
            Item::Triple(triple) => match substitute(triple, map) {
                Some(triple) => Item::Triple(triple),
                None => return Ok(None),
            },
            Item::Filter(expr) => Item::Filter(substitute_expression(expr, map)?),
            Item::Set(variable, _) if map.contains_key(variable) => {
                return Err("a path that equates an assigned variable".into());
            },
            Item::Set(variable, expr) => {
                Item::Set(variable.clone(), substitute_expression(expr, map)?)
            },
            Item::Not(inner) => match substitute_items(inner, map)? {
                Some(inner) => Item::Not(inner),
                None => continue,
            },
            Item::Count { .. } => return Err("a path beside a count".into()),
        });
    }
    Ok(Some(result))
}

/// Replaces variables in a parsed query. Used for template parameters and hidden variables.
pub(super) fn substitute_pattern(
    pattern: &GraphPattern,
    map: &Substitution,
) -> Result<GraphPattern> {
    if map.is_empty() {
        return Ok(pattern.clone());
    }
    let nested = |inner: &GraphPattern| substitute_pattern(inner, map).map(Box::new);
    let target = |variable: &Variable| match map.get(variable) {
        Some(TermPattern::Variable(variable)) => Ok(variable.clone()),
        Some(_) => Err(format!("{variable} is a parameter and is assigned")),
        None => Ok(variable.clone()),
    };
    Ok(match pattern {
        GraphPattern::Bgp { patterns } => {
            let replaced: Option<Vec<_>> = patterns
                .iter()
                .map(|triple| substitute(triple, map))
                .collect();
            match replaced {
                Some(patterns) => GraphPattern::Bgp { patterns },
                None => return Err("a parameter that cannot stand in its triple".into()),
            }
        },
        GraphPattern::Path {
            subject,
            path,
            object,
        } => GraphPattern::Path {
            subject: term(subject, map),
            path: path.clone(),
            object: term(object, map),
        },
        GraphPattern::Join { left, right } => GraphPattern::Join {
            left: nested(left)?,
            right: nested(right)?,
        },
        GraphPattern::Union { left, right } => GraphPattern::Union {
            left: nested(left)?,
            right: nested(right)?,
        },
        GraphPattern::Filter { expr, inner } => GraphPattern::Filter {
            expr: substitute_expression(expr, map)?,
            inner: nested(inner)?,
        },
        GraphPattern::Extend {
            inner,
            variable,
            expression,
        } => GraphPattern::Extend {
            inner: nested(inner)?,
            variable: target(variable)?,
            expression: substitute_expression(expression, map)?,
        },
        GraphPattern::Project { inner, variables } => GraphPattern::Project {
            inner: nested(inner)?,
            variables: variables
                .iter()
                .filter(|variable| {
                    !matches!(map.get(variable), Some(replaced) if value(replaced)
                        .is_some_and(|value| !matches!(value, Expression::Variable(_))))
                })
                .map(target)
                .collect::<Result<_>>()?,
        },
        GraphPattern::Distinct { inner } => GraphPattern::Distinct {
            inner: nested(inner)?,
        },
        GraphPattern::Reduced { inner } => GraphPattern::Reduced {
            inner: nested(inner)?,
        },
        GraphPattern::Graph { name, inner } => GraphPattern::Graph {
            name: name.clone(),
            inner: nested(inner)?,
        },
        other => other.clone(),
    })
}

fn substitute_expression(expr: &Expression, map: &Substitution) -> Result<Expression> {
    rewrite(expr, &mut |expr| {
        Ok(match expr {
            Expression::Variable(variable) => match map.get(variable) {
                Some(term) => Some(value(term).ok_or("a triple term in an expression")?),
                None => None,
            },
            Expression::Bound(variable) => match map.get(variable) {
                Some(TermPattern::Variable(name)) if name.as_str().starts_with(ABSENT) => {
                    Some(Expression::Literal(false.into()))
                },
                Some(TermPattern::Variable(name)) => Some(Expression::Bound(name.clone())),
                Some(_) => Some(Expression::Literal(true.into())),
                None => None,
            },
            Expression::Coalesce(args) => {
                let absent = |arg: &&Expression| {
                    !matches!(arg, Expression::Variable(name) if matches!(
                        map.get(name),
                        Some(TermPattern::Variable(name)) if name.as_str().starts_with(ABSENT)
                    ))
                };
                let present = args.iter().filter(absent);
                Some(Expression::Coalesce(
                    present
                        .map(|arg| substitute_expression(arg, map))
                        .collect::<Result<_>>()?,
                ))
            },
            Expression::Exists(pattern) => Some(Expression::Exists(Box::new(substitute_pattern(
                pattern, map,
            )?))),
            _ => None,
        })
    })
}

/// Rebuilds an expression bottom-up around the parts `replace` returns.
pub(super) fn rewrite(
    expr: &Expression,
    replace: &mut impl FnMut(&Expression) -> Result<Option<Expression>>,
) -> Result<Expression> {
    use Expression::*;
    if let Some(replaced) = replace(expr)? {
        return Ok(replaced);
    }
    let mut one = |inner: &Expression| rewrite(inner, replace).map(Box::new);
    Ok(match expr {
        Or(a, b) => Or(one(a)?, one(b)?),
        And(a, b) => And(one(a)?, one(b)?),
        Equal(a, b) => Equal(one(a)?, one(b)?),
        SameTerm(a, b) => SameTerm(one(a)?, one(b)?),
        Greater(a, b) => Greater(one(a)?, one(b)?),
        GreaterOrEqual(a, b) => GreaterOrEqual(one(a)?, one(b)?),
        Less(a, b) => Less(one(a)?, one(b)?),
        LessOrEqual(a, b) => LessOrEqual(one(a)?, one(b)?),
        Add(a, b) => Add(one(a)?, one(b)?),
        Subtract(a, b) => Subtract(one(a)?, one(b)?),
        Multiply(a, b) => Multiply(one(a)?, one(b)?),
        Divide(a, b) => Divide(one(a)?, one(b)?),
        UnaryPlus(a) => UnaryPlus(one(a)?),
        UnaryMinus(a) => UnaryMinus(one(a)?),
        Not(a) => Not(one(a)?),
        If(a, b, c) => If(one(a)?, one(b)?, one(c)?),
        In(a, rest) => In(one(a)?, many(rest, replace)?),
        Coalesce(args) => Coalesce(many(args, replace)?),
        FunctionCall(function, args) => FunctionCall(function.clone(), many(args, replace)?),
        leaf => leaf.clone(),
    })
}

fn many(
    exprs: &[Expression],
    replace: &mut impl FnMut(&Expression) -> Result<Option<Expression>>,
) -> Result<Vec<Expression>> {
    exprs.iter().map(|expr| rewrite(expr, replace)).collect()
}

pub(super) fn visit(expr: &Expression, seen: &mut impl FnMut(&Expression)) {
    let _ = rewrite(expr, &mut |expr| {
        seen(expr);
        Ok(None)
    });
}

pub(super) fn variables(expr: &Expression, names: &mut BTreeSet<Variable>) {
    visit(expr, &mut |expr| {
        if let Expression::Variable(name) | Expression::Bound(name) = expr {
            names.insert(name.clone());
        }
    });
}
