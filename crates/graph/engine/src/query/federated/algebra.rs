//! What can be read from the algebra of a query.

use std::collections::BTreeSet;

use oxrdf::{NamedNode, Variable};
use spargebra::algebra::{AggregateExpression, Expression, OrderExpression, QueryExpression};
use spargebra::term::NamedNodePattern;
use spargebra::vocab::sparql as op;

pub(super) type Names = BTreeSet<Variable>;

/// Begins the name of a clause that no server has answered.
const ASKING: &str = "mere:asking/";

macro_rules! walkers {
    ($patterns:ident, $expressions:ident, $parts:ident $(, $mut:tt)?) => {
        /// The patterns directly inside of this one. A `SERVICE` has none: what is in it is its server's.
        pub(super) fn $patterns<'a>(
            pattern: &'a $($mut)? QueryExpression,
            each: &mut dyn FnMut(&'a $($mut)? QueryExpression),
        ) {
            match pattern {
                QueryExpression::Bgp { .. }
                | QueryExpression::Path { .. }
                | QueryExpression::Values { .. }
                | QueryExpression::Service { .. } => {},
                QueryExpression::Join { left, right }
                | QueryExpression::LeftJoin { left, right, .. }
                | QueryExpression::Lateral { left, right }
                | QueryExpression::Union { left, right }
                | QueryExpression::Minus { left, right } => {
                    each(left);
                    each(right);
                },
                QueryExpression::Filter { inner, .. }
                | QueryExpression::Graph { inner, .. }
                | QueryExpression::Extend { inner, .. }
                | QueryExpression::OrderBy { inner, .. }
                | QueryExpression::Project { inner, .. }
                | QueryExpression::Distinct { inner }
                | QueryExpression::Reduced { inner }
                | QueryExpression::Slice { inner, .. }
                | QueryExpression::Group { inner, .. } => each(inner),
            }
        }

        /// The expressions that this pattern itself works out.
        pub(super) fn $expressions<'a>(
            pattern: &'a $($mut)? QueryExpression,
            each: &mut dyn FnMut(&'a $($mut)? Expression),
        ) {
            match pattern {
                QueryExpression::Filter { expr: expression, .. }
                | QueryExpression::Extend { expression, .. }
                | QueryExpression::LeftJoin { expression: Some(expression), .. } => each(expression),
                QueryExpression::OrderBy { expression: orders, .. } => {
                    for order in orders {
                        let (OrderExpression::Asc(expression) | OrderExpression::Desc(expression)) =
                            order;
                        each(expression);
                    }
                },
                QueryExpression::Group { aggregates, .. } => {
                    for (_, aggregate) in aggregates {
                        if let AggregateExpression::FunctionCall { expr, .. } = aggregate {
                            each(expr);
                        }
                    }
                },
                _ => {},
            }
        }

        /// The expressions directly inside of this one. The pattern of an `EXISTS` is none of them.
        pub(super) fn $parts<'a>(
            expression: &'a $($mut)? Expression,
            each: &mut dyn FnMut(&'a $($mut)? Expression),
        ) {
            match expression {
                Expression::NamedNode(_)
                | Expression::Literal(_)
                | Expression::Variable(_)
                | Expression::Bound(_)
                | Expression::Exists(_) => {},
                Expression::Or(a, b)
                | Expression::And(a, b) => {
                    each(a);
                    each(b);
                },
                Expression::In(a, list) => {
                    each(a);
                    list.into_iter().for_each(each);
                },
                Expression::If(a, b, c) => {
                    each(a);
                    each(b);
                    each(c);
                },
                Expression::Coalesce(list) | Expression::FunctionCall(_, list) => {
                    list.into_iter().for_each(each);
                },
            }
        }
    };
}

walkers!(patterns, expressions, parts);
walkers!(patterns_mut, expressions_mut, parts_mut, mut);

#[derive(Clone, Copy)]
pub(super) enum Part<'a> {
    Pattern(&'a QueryExpression),
    Expression(&'a Expression),
}

/// Whether `test` holds for this or for something inside, also in an `EXISTS`.
pub(super) fn any<'a>(part: Part<'a>, test: &mut dyn FnMut(Part<'a>) -> bool) -> bool {
    let mut found = test(part);
    let mut look = |part: Part<'a>| found = found || any(part, test);
    match part {
        Part::Pattern(pattern) => {
            patterns(pattern, &mut |inner| look(Part::Pattern(inner)));
            expressions(pattern, &mut |inner| look(Part::Expression(inner)));
        },
        Part::Expression(Expression::Exists(pattern)) => look(Part::Pattern(pattern)),
        Part::Expression(expression) => {
            parts(expression, &mut |inner| look(Part::Expression(inner)));
        },
    }
    found
}

/// The same, and also in the clauses that this server or a later one asks.
pub(super) fn any_there(pattern: &QueryExpression, test: &mut dyn FnMut(Part<'_>) -> bool) -> bool {
    any(Part::Pattern(pattern), &mut |part| {
        let further = matches!(
            part,
            Part::Pattern(QueryExpression::Service { inner, .. }) if any_there(inner, test)
        );
        further || test(part)
    })
}

/// Calls back for each expression, also inside of an `EXISTS`, with the parts of an expression before it.
pub(super) fn each_expression_mut(
    pattern: &mut QueryExpression,
    each: &mut dyn FnMut(&mut Expression),
) {
    patterns_mut(pattern, &mut |inner| each_expression_mut(inner, each));
    expressions_mut(pattern, &mut |expression| each_part_mut(expression, each));
}

fn each_part_mut(expression: &mut Expression, each: &mut dyn FnMut(&mut Expression)) {
    if let Expression::Exists(pattern) = expression {
        each_expression_mut(pattern, each);
    }
    parts_mut(expression, &mut |part| each_part_mut(part, each));
    each(expression);
}

/// Calls back for each pattern, also inside of an `EXISTS`, in the order of the text. It goes on with what
/// `each` puts there.
pub(super) fn each_pattern_mut(
    pattern: &mut QueryExpression,
    each: &mut dyn FnMut(&mut QueryExpression),
) {
    each(pattern);
    patterns_mut(pattern, &mut |inner| each_pattern_mut(inner, each));
    expressions_mut(pattern, &mut |expression| {
        each_exists_mut(expression, &mut |inner| each_pattern_mut(inner, each));
    });
}

/// The patterns of the `EXISTS` in this expression, without those inside of them.
pub(super) fn each_exists_mut(
    expression: &mut Expression,
    each: &mut dyn FnMut(&mut QueryExpression),
) {
    if let Expression::Exists(pattern) = expression {
        each(pattern);
    }
    parts_mut(expression, &mut |part| each_exists_mut(part, each));
}

pub(super) fn visible(pattern: &QueryExpression) -> Names {
    let mut names = Names::new();
    pattern.on_in_scope_variable(|name| {
        if !names.contains(name) {
            names.insert(name.clone());
        }
    });
    names
}

/// Everything that this has a name for, also where nobody outside can see it.
pub(super) fn mentioned(part: Part<'_>) -> Names {
    let mut names = Names::new();
    any(part, &mut |part| {
        match part {
            Part::Pattern(pattern) => names.append(&mut visible(pattern)),
            Part::Expression(Expression::Variable(name) | Expression::Bound(name)) => {
                names.insert(name.clone());
            },
            Part::Expression(_) => {},
        }
        false
    });
    names
}

/// Whether it can matter for this that a row with these variables is around it, as for an `EXISTS` or a `LATERAL`.
pub(super) fn sees(part: Part<'_>, outside: &Names) -> bool {
    !outside.is_empty() && (open_minus(part) || !mentioned(part).is_disjoint(outside))
}

/// Whether the two sides of a `MINUS` in here may have no variable in common. Then it takes something away only if
/// there is a row with any value around it, which is a part of both sides.
pub(super) fn open_minus(part: Part<'_>) -> bool {
    any(part, &mut |part| match part {
        Part::Pattern(QueryExpression::Minus { left, right }) => {
            certain(left).is_disjoint(&certain(right))
        },
        _ => false,
    })
}

/// The variables that have a value in every row.
pub(super) fn certain(pattern: &QueryExpression) -> Names {
    match pattern {
        QueryExpression::Bgp { .. } | QueryExpression::Path { .. } => visible(pattern),
        QueryExpression::Join { left, right } | QueryExpression::Lateral { left, right } => {
            &certain(left) | &certain(right)
        },
        QueryExpression::Union { left, right } => &certain(left) & &certain(right),
        QueryExpression::LeftJoin { left: inner, .. }
        | QueryExpression::Minus { left: inner, .. }
        | QueryExpression::Filter { inner, .. }
        | QueryExpression::OrderBy { inner, .. }
        | QueryExpression::Distinct { inner }
        | QueryExpression::Reduced { inner }
        | QueryExpression::Slice { inner, .. } => certain(inner),
        QueryExpression::Graph { name, inner } => {
            let mut names = certain(inner);
            if let NamedNodePattern::Variable(name) = name {
                names.insert(name.clone());
            }
            names
        },
        QueryExpression::Extend {
            inner,
            variable,
            expression,
        } => {
            let mut names = certain(inner);
            let sure = match expression {
                Expression::NamedNode(_) | Expression::Literal(_) => true,
                Expression::Variable(other) => names.contains(other),
                _ => false,
            };
            if sure {
                names.insert(variable.clone());
            }
            names
        },
        QueryExpression::Values {
            variables,
            bindings,
        } => (0..variables.len())
            .filter(|&column| bindings.iter().all(|row| row[column].is_some()))
            .map(|column| variables[column].clone())
            .collect(),
        QueryExpression::Project { inner, variables }
        | QueryExpression::Group {
            inner, variables, ..
        } => {
            let mut names = certain(inner);
            names.retain(|name| variables.contains(name));
            names
        },
        // When it fails, it says nothing.
        QueryExpression::Service { silent: true, .. } => Names::new(),
        QueryExpression::Service { inner, .. } => certain(inner),
    }
}

/// The name for a clause while it waits for its answer.
pub(super) fn asking(number: usize) -> NamedNode {
    NamedNode::new_unchecked(format!("{ASKING}{number}"))
}

/// Whether there is a clause inside that waits for its answer: this one, or any.
pub(super) fn asks(part: Part<'_>, clause: Option<&NamedNode>) -> bool {
    any(part, &mut |part| {
        let Part::Pattern(QueryExpression::Service { name, .. }) = part else {
            return false;
        };
        let NamedNodePattern::NamedNode(name) = name else {
            return false;
        };
        clause.map_or_else(
            || name.as_str().starts_with(ASKING),
            |clause| clause == name,
        )
    })
}

/// Whether a second evaluation gives the same rows for sure.
pub(super) fn steady(part: Part<'_>) -> bool {
    !any(part, &mut |part| match part {
        Part::Pattern(pattern) => chooses(pattern, |function| {
            // Of two equal numbers `MAX` takes one, and a sum can depend on its order.
            *function != op::AGG_COUNT
        }),
        Part::Expression(expression) => draws(expression) || makes_nodes(expression),
    })
}

/// Whether this pattern, and not one inside of it, can give other rows a second time.
fn varies(pattern: &QueryExpression) -> bool {
    let mut found = chooses(pattern, |function| *function != op::AGG_COUNT);
    expressions(pattern, &mut |expression| {
        found = found || !steady(Part::Expression(expression));
    });
    found
}

/// Whether a server gives the same rows for this pattern in each of several requests.
pub(super) fn steady_there(pattern: &QueryExpression) -> bool {
    !any_there(pattern, &mut |part| match part {
        Part::Pattern(pattern) => chooses(pattern, |function| {
            ![
                op::AGG_COUNT,
                op::AGG_SUM,
                op::AGG_AVG,
                op::AGG_MIN,
                op::AGG_MAX,
            ]
            .contains(function)
        }),
        Part::Expression(expression) => draws(expression),
    })
}

fn chooses(pattern: &QueryExpression, picks: impl Fn(&oxrdf::NamedNode) -> bool) -> bool {
    match pattern {
        QueryExpression::Slice { .. } => true,
        QueryExpression::Group { aggregates, .. } => {
            aggregates.iter().any(|(_, aggregate)| match aggregate {
                AggregateExpression::CountSolutions { .. } => false,
                AggregateExpression::FunctionCall { name, .. } => picks(name),
            })
        },
        _ => false,
    }
}

fn draws(expression: &Expression) -> bool {
    matches!(
        expression,
        Expression::FunctionCall(name, _) if [op::RAND,op::UUID,op::STRUUID].contains(name)
    )
}

fn makes_nodes(expression: &Expression) -> bool {
    matches!(expression, Expression::FunctionCall(name, _) if *name==op::BNODE)
}

/// Calls back for the outermost parts that would give other rows each time, and puts what it gets into their place.
/// They have to stand on their own, without a clause that waits and without values from outside.
pub(super) fn settle<E>(
    pattern: &mut QueryExpression,
    graph: Option<&NamedNodePattern>,
    each: &mut dyn FnMut(QueryExpression) -> Result<Option<QueryExpression>, E>,
) -> Result<(), E> {
    if varies(pattern)
        && !asks(Part::Pattern(pattern), None)
        && let Some(settled) = each(in_graph(pattern.clone(), graph))?
    {
        *pattern = settled;
        return Ok(());
    }
    match pattern {
        QueryExpression::Graph {
            name: NamedNodePattern::Variable(_),
            ..
        } => Ok(()),
        QueryExpression::Graph { name, inner } => settle(inner, Some(name), each),
        QueryExpression::Lateral { left, .. } => settle(left, graph, each),
        pattern => {
            let mut result = Ok(());
            patterns_mut(pattern, &mut |inner| {
                if result.is_ok() {
                    result = settle(inner, graph, each);
                }
            });
            result
        },
    }
}

pub(super) fn in_graph(
    pattern: QueryExpression,
    graph: Option<&NamedNodePattern>,
) -> QueryExpression {
    match graph {
        Some(name) => QueryExpression::Graph {
            name: name.clone(),
            inner: Box::new(pattern),
        },
        None => pattern,
    }
}

pub(super) fn conjuncts(expression: &Expression) -> Vec<&Expression> {
    match expression {
        Expression::And(a, b) => {
            let mut all = conjuncts(a);
            all.extend(conjuncts(b));
            all
        },
        expression => vec![expression],
    }
}

/// The expression with another one in the place of a variable. `None` where only the variable itself will do.
pub(super) fn substituted(
    expression: &Expression,
    variable: &Variable,
    value: &Expression,
) -> Option<Expression> {
    let stuck = any(Part::Expression(expression), &mut |part| match part {
        Part::Expression(Expression::Bound(name)) => name == variable,
        Part::Expression(Expression::Exists(pattern)) => {
            mentioned(Part::Pattern(pattern)).contains(variable)
        },
        _ => false,
    });
    if stuck {
        return None;
    }
    let mut expression = expression.clone();
    each_part_mut(&mut expression, &mut |part| {
        if matches!(part, Expression::Variable(name) if name == variable) {
            *part = value.clone();
        }
    });
    Some(expression)
}
