//! Which rows of a `SERVICE` clause matter for the answer.
//!
//! [`known_at`] goes from the whole query down to the clause and collects a pattern about the graph here: for each
//! row of the clause that the answer needs, this pattern has a solution that is compatible with it. A server only
//! has to answer for these solutions, so no other value is worth sending.

use oxrdf::{NamedNode, Variable};
use spargebra::algebra::{Expression, QueryExpression};
use spargebra::term::NamedNodePattern;

use super::algebra::{
    Names, Part, any, asks, certain, conjuncts, each_exists_mut, expressions, in_graph, mentioned,
    open_minus, sees, steady, substituted, visible,
};

/// `None` if the clause is not in the pattern.
pub(super) fn known_at(query: &QueryExpression, clause: &NamedNode) -> Option<QueryExpression> {
    let mut place = Place::default().down(query, clause)?;
    place.check(None);
    Some(place.known)
}

/// One place on the way down.
#[derive(Default)]
struct Place {
    known: QueryExpression,
    tests: Vec<Test>,
    /// The `GRAPH` around it. If this is a variable, `known` has a value for it.
    graph: Option<NamedNodePattern>,
    /// How often its variable got another name.
    renamed: usize,
    /// Variables that may have a value from the row that an `EXISTS` or a `LATERAL` is worked out for,
    outside: Names,
    /// and those of them that have one in each row here.
    given: Names,
}

/// A condition of the query that can already be checked for what is known. It is about a whole row, of which the
/// solution of `known` is a part.
struct Test {
    check: Check,
    uses: Names,
    /// Variables that have a value in the row.
    bound: Names,
    /// Variables that only one of the two may have a value for.
    loose: Names,
}

#[derive(Clone)]
enum Check {
    Holds(Expression),
    Without(QueryExpression),
}

impl Place {
    #[expect(clippy::too_many_lines, reason = "one arm for each operator")]
    fn down(mut self, pattern: &QueryExpression, clause: &NamedNode) -> Option<Self> {
        let has = |pattern: &QueryExpression| asks(Part::Pattern(pattern), Some(clause));
        if !has(pattern) {
            return None;
        }
        let sure = certain(pattern);
        for test in &mut self.tests {
            test.bound.extend(sure.iter().cloned());
        }
        match pattern {
            QueryExpression::Service { .. } => {
                self.loosen(&visible(pattern));
                Some(self)
            },
            QueryExpression::Join { left, right } => {
                let (side, other) = if has(left) {
                    (left, right)
                } else {
                    (right, left)
                };
                self.join(relaxed(other, &self.outside));
                self.down(side, clause)
            },
            QueryExpression::Union { left, right } => {
                self.down(if has(left) { left } else { right }, clause)
            },
            QueryExpression::Lateral { left, right }
            | QueryExpression::LeftJoin { left, right, .. }
                if has(left) =>
            {
                self.loosen(&visible(right));
                self.down(left, clause)
            },
            QueryExpression::Lateral { left, right } => {
                self.join(relaxed(left, &self.outside));
                self.outside.append(&mut visible(left));
                self.given.append(&mut certain(left));
                self.down(right, clause)
            },
            QueryExpression::LeftJoin {
                left,
                right,
                expression,
            } => {
                let mut pairs = joined(left.as_ref().clone(), right.as_ref().clone());
                if let Some(expression) = expression {
                    pairs = QueryExpression::Filter {
                        expr: expression.clone(),
                        inner: Box::new(pairs),
                    };
                }
                self.beside(left, right).down(&pairs, clause)
            },
            QueryExpression::Minus { left, right } if has(left) => {
                self.require_without(right, &certain(left));
                self.down(left, clause)
            },
            QueryExpression::Minus { left, right } => {
                let pairs = joined(left.as_ref().clone(), right.as_ref().clone());
                self.beside(left, right).down(&pairs, clause)
            },
            QueryExpression::Filter { expr, inner } => match self.require_all(expr, clause) {
                Some(condition) => self.into_exists(condition, inner, clause),
                None => self.down(inner, clause),
            },
            QueryExpression::Extend {
                inner,
                variable,
                expression,
            } => {
                self.replace(variable, expression);
                if has(inner) {
                    self.down(inner, clause)
                } else {
                    self.into_exists(expression, inner, clause)
                }
            },
            QueryExpression::Graph { name, inner } => {
                self.graph = Some(name.clone());
                self.join_here(QueryExpression::default());
                self.down(inner, clause)
            },
            QueryExpression::Project { inner, variables } => {
                let names = variables.iter().cloned().collect();
                self.narrow(&names);
                self.outside.retain(|name| names.contains(name));
                self.given.retain(|name| names.contains(name));
                self.down(inner, clause)
            },
            QueryExpression::Group {
                inner,
                variables,
                aggregates: _,
            } => {
                // All rows of a needed group matter.
                self.narrow(&variables.iter().cloned().collect());
                self.through(pattern, inner, clause)
            },
            QueryExpression::Slice { inner, .. } => {
                // Also a row that is not needed takes a place among the first ones.
                self.narrow(&self.given.clone());
                self.down(inner, clause)
            },
            QueryExpression::OrderBy { inner, .. } => self.through(pattern, inner, clause),
            QueryExpression::Distinct { inner } | QueryExpression::Reduced { inner } => {
                self.down(inner, clause)
            },
            QueryExpression::Bgp { .. }
            | QueryExpression::Path { .. }
            | QueryExpression::Values { .. } => None,
        }
    }

    /// Into the pattern inside, or into an `EXISTS` in what is worked out for its rows.
    fn through(
        self,
        pattern: &QueryExpression,
        inner: &QueryExpression,
        clause: &NamedNode,
    ) -> Option<Self> {
        if asks(Part::Pattern(inner), Some(clause)) {
            return self.down(inner, clause);
        }
        let mut found = None;
        expressions(pattern, &mut |expression| {
            if found.is_none() && asks(Part::Expression(expression), Some(clause)) {
                found = Some(expression.clone());
            }
        });
        self.into_exists(&found?, inner, clause)
    }

    /// Into an `EXISTS` in an expression about the rows of `about`.
    fn into_exists(
        self,
        expression: &Expression,
        about: &QueryExpression,
        clause: &NamedNode,
    ) -> Option<Self> {
        let mut found = None;
        any(Part::Expression(expression), &mut |part| {
            if let Part::Expression(Expression::Exists(inner)) = part
                && asks(Part::Pattern(inner), Some(clause))
            {
                found = Some(inner);
            }
            found.is_some()
        });
        let inner = found?;
        let each = QueryExpression::Lateral {
            left: Box::new(about.clone()),
            right: inner.clone(),
        };
        self.beside(about, inner).down(&each, clause)
    }

    /// To all pairs of a needed row on the left and one on the right that fits it. They matter also where they do not
    /// fit the rest of the query: without its pairs, a row on the left would stay as it is.
    fn beside(mut self, left: &QueryExpression, right: &QueryExpression) -> Self {
        let open = &(&visible(right) - &certain(left)) - &self.given;
        self.forget(&open);
        self.tests.retain(|test| test.uses.is_disjoint(&open));
        self
    }

    fn join(&mut self, row: Relaxed) {
        if row.pattern != QueryExpression::default() {
            self.join_here(row.pattern);
        }
        self.loosen(&row.lost);
    }

    fn join_here(&mut self, pattern: QueryExpression) {
        let known = std::mem::take(&mut self.known);
        self.known = joined(known, in_graph(pattern, self.graph.as_ref()));
    }

    fn loosen(&mut self, names: &Names) {
        for test in &mut self.tests {
            test.loose.extend(names.iter().cloned());
        }
    }

    fn forget(&mut self, names: &Names) {
        let shown = visible(&self.known);
        if !shown.is_disjoint(names) {
            self.keep(&shown - names);
        }
    }

    /// From here on only these variables are the same as before.
    fn narrow(&mut self, names: &Names) {
        let shown = visible(&self.known);
        if !shown.is_subset(names) {
            self.keep(&shown & names);
        }
        self.tests.retain(|test| test.uses.is_subset(names));
        for test in &mut self.tests {
            test.loose.retain(|name| names.contains(name));
        }
    }

    fn keep(&mut self, mut names: Names) {
        self.check(Some(&names));
        if let Some(NamedNodePattern::Variable(graph)) = &mut self.graph
            && !names.contains(graph)
        {
            // Further inside, the name can be that of another variable. One with a space is nobody's.
            self.renamed += 1;
            let name = Variable::new_unchecked(format!("graph {}", self.renamed));
            names.insert(name.clone());
            self.known = QueryExpression::Extend {
                inner: Box::new(std::mem::take(&mut self.known)),
                variable: name.clone(),
                expression: std::mem::replace(graph, name).into(),
            };
        }
        self.known = QueryExpression::Distinct {
            inner: Box::new(QueryExpression::Project {
                inner: Box::new(std::mem::take(&mut self.known)),
                variables: names.into_iter().collect(),
            }),
        };
    }

    /// Takes each part of a condition as a test, but for the one that has the clause in it, which it gives back.
    fn require_all<'e>(
        &mut self,
        condition: &'e Expression,
        clause: &NamedNode,
    ) -> Option<&'e Expression> {
        let mut asking = None;
        for one in conjuncts(condition) {
            if asks(Part::Expression(one), Some(clause)) {
                asking = Some(one);
            } else {
                self.require(one);
            }
        }
        asking
    }

    fn require(&mut self, condition: &Expression) {
        let part = Part::Expression(condition);
        if asks(part, None) || !steady(part) || open_minus(part) {
            return;
        }
        let mut uses = mentioned(part);
        let mut bound = self.given.clone();
        let mut condition = condition.clone();
        let mut inside = false;
        each_exists_mut(&mut condition, &mut |inner| {
            inside = true;
            let pattern = std::mem::take(inner);
            *inner = in_graph(pattern, self.graph.as_ref());
        });
        if let Some(NamedNodePattern::Variable(graph)) = &self.graph
            && inside
        {
            // In the condition itself the variable has no value.
            if !uses.insert(graph.clone()) {
                return;
            }
            bound.insert(graph.clone());
        }
        self.test(Check::Holds(condition), uses, bound);
    }

    fn require_without(&mut self, right: &QueryExpression, sure: &Names) {
        let part = Part::Pattern(right);
        if asks(part, None) || !steady(part) || sees(part, &self.outside) {
            return;
        }
        let mut uses = visible(right);
        let mut bound = Names::new();
        if let Some(NamedNodePattern::Variable(graph)) = &self.graph {
            // `MINUS` takes away nothing that it shares no variable with, and here it would share this one.
            if certain(right).is_disjoint(sure) {
                return;
            }
            uses.insert(graph.clone());
            bound.insert(graph.clone());
        }
        let right = in_graph(right.clone(), self.graph.as_ref());
        self.test(Check::Without(right), uses, bound);
    }

    fn test(&mut self, check: Check, uses: Names, bound: Names) {
        let loose = &visible(&self.known) | &self.outside;
        self.tests.push(Test {
            check,
            uses,
            bound,
            loose,
        });
    }

    /// Below a `BIND`, its expression stands for its variable, but not if another part can have a value for this one:
    /// where the expression is an error, the row would have that value.
    fn replace(&mut self, variable: &Variable, expression: &Expression) {
        let around = visible(&self.known);
        self.forget(&Names::from([variable.clone()]));
        let part = Part::Expression(expression);
        let exists = any(part, &mut |part| {
            matches!(part, Part::Expression(Expression::Exists(_)))
        });
        let usable = !exists && steady(part) && !around.contains(variable);
        let names = mentioned(part);
        self.tests.retain_mut(|test| {
            if !test.uses.remove(variable) {
                return true;
            }
            let check = match &test.check {
                Check::Holds(check) if usable && !test.loose.contains(variable) => {
                    substituted(check, variable, expression)
                },
                _ => None,
            };
            let Some(check) = check else { return false };
            test.check = Check::Holds(check);
            // Its variables have the values that they have inside.
            test.bound
                .retain(|name| !names.contains(name) || self.given.contains(name));
            test.loose.extend(&names & &around);
            test.uses.extend(names.iter().cloned());
            true
        });
    }

    /// Takes out what a condition rules out, before only the variables `kept` are left. At the clause itself, a
    /// variable that no pattern so far has says that the row has no value for it either.
    fn check(&mut self, kept: Option<&Names>) {
        let sure = certain(&self.known);
        for test in &self.tests {
            let same = |name: &Variable| {
                test.bound.contains(name) && sure.contains(name)
                    || kept.is_none() && !test.loose.contains(name)
            };
            let later = kept.is_some_and(|kept| test.uses.is_subset(kept));
            if later || !test.uses.iter().all(same) {
                continue;
            }
            let known = Box::new(std::mem::take(&mut self.known));
            self.known = match test.check.clone() {
                Check::Holds(expr) => QueryExpression::Filter { expr, inner: known },
                Check::Without(right) => QueryExpression::Minus {
                    left: known,
                    right: Box::new(right),
                },
            };
        }
    }
}

/// A pattern without the clauses that wait for an answer. Each row of the first one has a part that is a row here.
struct Relaxed {
    pattern: QueryExpression,
    /// Variables that the part may lack a value for. All others are the same.
    lost: Names,
}

#[expect(clippy::too_many_lines, reason = "one arm for each operator")]
fn relaxed(pattern: &QueryExpression, outside: &Names) -> Relaxed {
    let part = Part::Pattern(pattern);
    let alone = |part: Part<'_>| !asks(part, None) && steady(part) && !sees(part, outside);
    let same = |pattern: QueryExpression| Relaxed {
        pattern,
        lost: Names::new(),
    };
    if alone(part) {
        return same(pattern.clone());
    }
    // Whether an expression gives the same for the part of a row as for all of it.
    let usable = |expression: &Expression, inner: &Relaxed| {
        let part = Part::Expression(expression);
        let sure = certain(&inner.pattern);
        !asks(part, None)
            && steady(part)
            && !open_minus(part)
            && mentioned(part).iter().all(|name| {
                sure.contains(name) || !inner.lost.contains(name) && !outside.contains(name)
            })
    };
    match pattern {
        QueryExpression::Bgp { .. } | QueryExpression::Values { .. } => same(pattern.clone()),
        QueryExpression::Service { .. } if !asks(part, None) => same(pattern.clone()),
        // A path of no steps also leads from a value outside of the graph to itself.
        QueryExpression::Service { .. } | QueryExpression::Path { .. } => Relaxed {
            pattern: QueryExpression::default(),
            lost: visible(pattern),
        },
        QueryExpression::Join { left, right } => {
            let (left, right) = (relaxed(left, outside), relaxed(right, outside));
            Relaxed {
                lost: &left.lost | &right.lost,
                pattern: joined(left.pattern, right.pattern),
            }
        },
        QueryExpression::Union { left, right } => {
            let (left, right) = (relaxed(left, outside), relaxed(right, outside));
            Relaxed {
                lost: &left.lost | &right.lost,
                pattern: QueryExpression::Union {
                    left: Box::new(left.pattern),
                    right: Box::new(right.pattern),
                },
            }
        },
        QueryExpression::LeftJoin { left, right, .. }
        | QueryExpression::Lateral { left, right } => {
            let mut row = relaxed(left, outside);
            row.lost.append(&mut visible(right));
            row
        },
        QueryExpression::Minus { left, right } => {
            let mut row = relaxed(left, outside);
            let shared = &visible(left) & &visible(right);
            if alone(Part::Pattern(right)) && shared.is_subset(&certain(&row.pattern)) {
                row.pattern = QueryExpression::Minus {
                    left: Box::new(row.pattern),
                    right: right.clone(),
                };
            }
            row
        },
        QueryExpression::Filter { expr, inner } => {
            let mut row = relaxed(inner, outside);
            for condition in conjuncts(expr) {
                if usable(condition, &row) {
                    row.pattern = QueryExpression::Filter {
                        expr: condition.clone(),
                        inner: Box::new(row.pattern),
                    };
                }
            }
            row
        },
        QueryExpression::Extend {
            inner,
            variable,
            expression,
        } => {
            let mut row = relaxed(inner, outside);
            if usable(expression, &row) {
                row.pattern = QueryExpression::Extend {
                    inner: Box::new(row.pattern),
                    variable: variable.clone(),
                    expression: expression.clone(),
                };
            } else {
                row.lost.insert(variable.clone());
            }
            row
        },
        QueryExpression::Graph { name, inner } => {
            let row = relaxed(inner, outside);
            Relaxed {
                pattern: in_graph(row.pattern, Some(name)),
                lost: row.lost,
            }
        },
        QueryExpression::OrderBy { inner, .. }
        | QueryExpression::Distinct { inner }
        | QueryExpression::Reduced { inner }
        | QueryExpression::Slice { inner, .. } => relaxed(inner, outside),
        QueryExpression::Project { inner, variables } => {
            let names: Names = variables.iter().cloned().collect();
            let row = relaxed(inner, &(outside & &names));
            shown(row, &names)
        },
        // Without a key there always is one group.
        QueryExpression::Group { variables, .. } if variables.is_empty() => Relaxed {
            pattern: QueryExpression::default(),
            lost: visible(pattern),
        },
        QueryExpression::Group {
            inner,
            variables,
            aggregates,
        } => {
            let names: Names = variables.iter().cloned().collect();
            let mut row = shown(relaxed(inner, outside), &names);
            row.lost
                .extend(aggregates.iter().map(|(name, _)| name.clone()));
            row
        },
    }
}

/// The rows with only these variables, and only those of them that may have a value.
fn shown(row: Relaxed, names: &Names) -> Relaxed {
    let variables = names & &visible(&row.pattern);
    Relaxed {
        pattern: QueryExpression::Distinct {
            inner: Box::new(QueryExpression::Project {
                inner: Box::new(row.pattern),
                variables: variables.into_iter().collect(),
            }),
        },
        lost: &row.lost & names,
    }
}

fn joined(left: QueryExpression, right: QueryExpression) -> QueryExpression {
    if left == QueryExpression::default() {
        right
    } else if right == QueryExpression::default() {
        left
    } else {
        QueryExpression::Join {
            left: Box::new(left),
            right: Box::new(right),
        }
    }
}
