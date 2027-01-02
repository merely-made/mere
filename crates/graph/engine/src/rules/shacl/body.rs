//! SPARQL graph patterns rewritten as rule bodies. A rule body has no UNION, OPTIONAL, path
//! repetition or nested SELECT, so a pattern becomes a list of alternative branches, one rule each.

use std::collections::BTreeSet;

use oxrdf::{NamedNode, Variable};
use spargebra::algebra::{Expression, PropertyPathExpression, QueryExpression};
use spargebra::term::{NamedNodePattern, TermPattern, TriplePattern, TripleTemplate};
use spargebra::vocab::sparql as op;

use super::super::WORKING;
use super::substitute::{
    Substitution, substitute_items, substitute_pattern, substitute_template, term, value,
    variables, visit,
};

#[derive(Clone, Debug)]
pub(super) enum Item {
    Triple(TriplePattern),
    Filter(Expression),
    Set(Variable, Expression),
    Not(Vec<Item>),
    /// Binds the number of distinct values the inner triples give the first variable, per key.
    Count {
        target: Variable,
        counted: Variable,
        keys: Vec<Variable>,
        inner: Vec<Item>,
    },
}

/// One conjunctive reading of a pattern. `merges` are variables that a zero-length path equates.
#[derive(Clone, Default, Debug)]
pub(super) struct Branch {
    pub items: Vec<Item>,
    pub merges: Vec<(TermPattern, TermPattern)>,
}

pub(super) type Branches = Vec<Branch>;
pub(super) type Result<T> = std::result::Result<T, String>;

/// A generated rule whose conclusion only the rule that asked for it reads.
pub(super) struct Helper {
    pub head: TripleTemplate,
    pub items: Vec<Item>,
    pub negated: bool,
}

#[derive(Default)]
pub(super) struct Lowering {
    pub helpers: Vec<Helper>,
    pub unit: usize,
    pub allocates: bool,
    fresh: usize,
    negated: bool,
}

pub(super) fn item(items: impl IntoIterator<Item = Item>) -> Branch {
    Branch {
        items: items.into_iter().collect(),
        merges: Vec::new(),
    }
}

pub(super) fn triple(
    subject: impl Into<TermPattern>,
    predicate: impl Into<NamedNodePattern>,
    object: impl Into<TermPattern>,
) -> TriplePattern {
    TriplePattern {
        subject: subject.into(),
        predicate: predicate.into(),
        object: object.into(),
    }
}

pub(super) fn cross(left: Branches, right: &[Branch]) -> Branches {
    left.into_iter()
        .flat_map(|left| {
            right.iter().map(move |right| {
                let mut joined = left.clone();
                joined.items.extend(right.items.iter().cloned());
                joined.merges.extend(right.merges.iter().cloned());
                joined
            })
        })
        .collect()
}

impl Lowering {
    pub fn new(unit: usize) -> Self {
        Self {
            unit,
            ..Self::default()
        }
    }

    pub fn fresh(&mut self) -> Variable {
        self.fresh += 1;
        Variable::new_unchecked(format!("__m{}", self.fresh))
    }

    pub fn working(&mut self, kind: &str) -> NamedNode {
        self.fresh += 1;
        NamedNode::new_unchecked(format!("{WORKING}{kind}{}x{}", self.unit, self.fresh))
    }

    /// Adds one generated rule for each branch.
    pub fn derive(&mut self, head: &TriplePattern, branches: Branches) -> Result<()> {
        for branch in branches {
            if let Some((heads, items)) = branch.settle(vec![head.clone().into()])?
                && let Some(head) = heads.into_iter().next()
            {
                self.helpers.push(Helper {
                    head,
                    items,
                    negated: self.negated,
                });
            }
        }
        Ok(())
    }

    /// Runs `inner` with its generated rules marked as read under negation.
    pub fn under_negation<T>(&mut self, inner: impl FnOnce(&mut Self) -> T) -> T {
        let outer = std::mem::replace(&mut self.negated, true);
        let result = inner(self);
        self.negated = outer;
        result
    }

    pub fn negation(
        &mut self,
        outer: &BTreeSet<Variable>,
        inner: impl FnOnce(&mut Self) -> Result<Branches>,
    ) -> Result<Branch> {
        let mut result = Branch::default();
        for branch in self.under_negation(inner)? {
            if let Some(items) = branch.settle_within(outer)? {
                if items
                    .iter()
                    .any(|item| !matches!(item, Item::Triple(_) | Item::Filter(_)))
                {
                    return Err("a negation holds another negation or an assignment".into());
                }
                result.items.push(Item::Not(items));
            }
        }
        Ok(result)
    }

    pub fn pattern(
        &mut self,
        pattern: &QueryExpression,
        outer: &BTreeSet<Variable>,
    ) -> Result<Branches> {
        Ok(match pattern {
            QueryExpression::Bgp { patterns } => {
                vec![item(patterns.iter().cloned().map(Item::Triple))]
            },
            QueryExpression::Path {
                subject,
                path,
                object,
            } => self.path(subject.clone(), path, object.clone())?,
            QueryExpression::Join { left, right } => {
                let left = self.pattern(left, outer)?;
                cross(left, &self.pattern(right, outer)?)
            },
            QueryExpression::Union { left, right } => {
                let mut branches = self.pattern(left, outer)?;
                branches.extend(self.pattern(right, outer)?);
                branches
            },
            QueryExpression::Filter { expr, inner } => {
                let mut visible = outer.clone();
                inner.on_in_scope_variable(|variable| {
                    visible.insert(variable.clone());
                });
                let branches = self.pattern(inner, outer)?;
                cross(branches, &self.condition(expr, &visible)?)
            },
            QueryExpression::Extend {
                inner,
                variable,
                expression,
            } => {
                self.scalar(expression)?;
                let branches = self.pattern(inner, outer)?;
                let set = Item::Set(variable.clone(), expression.clone());
                cross(branches, &[item([set])])
            },
            QueryExpression::Project { inner, variables } => {
                let mut kept = outer.clone();
                kept.extend(variables.iter().cloned());
                let inner = self.localize(inner, &kept)?;
                self.pattern(&inner, outer)?
            },
            QueryExpression::Distinct { inner } | QueryExpression::Reduced { inner }
                if !self.allocates =>
            {
                self.pattern(inner, outer)?
            },
            QueryExpression::LeftJoin { .. } => return Err("OPTIONAL".into()),
            QueryExpression::Minus { .. } => return Err("MINUS".into()),
            QueryExpression::Values { .. } => return Err("VALUES".into()),
            QueryExpression::Slice { .. } | QueryExpression::OrderBy { .. } => {
                return Err("ORDER BY, LIMIT or OFFSET".into());
            },
            QueryExpression::Group { .. } => return Err("a SPARQL aggregate".into()),
            QueryExpression::Graph { .. } => return Err("GRAPH around part of a query".into()),
            _ => return Err("this SPARQL pattern".into()),
        })
    }

    fn condition(&mut self, expr: &Expression, visible: &BTreeSet<Variable>) -> Result<Branches> {
        Ok(match expr {
            Expression::And(left, right) => {
                let left = self.condition(left, visible)?;
                cross(left, &self.condition(right, visible)?)
            },
            Expression::FunctionCall(name, args)
                if *name == op::LOGICAL_NOT
                    && matches!(args.as_slice(), [Expression::Exists(_)]) =>
            {
                let [Expression::Exists(pattern)] = args.as_slice() else {
                    unreachable!()
                };
                let pattern = &self.localize(pattern, visible)?;
                vec![self.negation(visible, |lowering| lowering.pattern(pattern, visible))?]
            },
            Expression::Exists(pattern) => {
                if self.allocates {
                    return Err("EXISTS in a rule that creates nodes".into());
                }
                let pattern = self.localize(pattern, visible)?;
                self.pattern(&pattern, visible)?
            },
            expr => {
                self.scalar(expr)?;
                let mut names = BTreeSet::new();
                variables(expr, &mut names);
                if let Some(name) = names.difference(visible).next() {
                    return Err(format!("a filter on {name}, which its group does not bind"));
                }
                vec![item([Item::Filter(expr.clone())])]
            },
        })
    }

    /// Gives every variable outside `kept` a name nothing else uses.
    fn localize(
        &mut self,
        pattern: &QueryExpression,
        kept: &BTreeSet<Variable>,
    ) -> Result<QueryExpression> {
        let mut names = BTreeSet::new();
        pattern.on_in_scope_variable(|variable| {
            names.insert(variable.clone());
        });
        let local = names
            .difference(kept)
            .map(|name| (name.clone(), self.fresh().into()))
            .collect();
        substitute_pattern(pattern, &local)
    }

    fn scalar(&self, expr: &Expression) -> Result<()> {
        let mut nested = false;
        visit(expr, &mut |expr| {
            nested |= matches!(expr, Expression::Exists(_))
        });
        if nested {
            return Err("EXISTS inside an expression".into());
        }
        Ok(())
    }

    pub fn path(
        &mut self,
        subject: TermPattern,
        path: &PropertyPathExpression,
        object: TermPattern,
    ) -> Result<Branches> {
        use PropertyPathExpression::*;
        Ok(match path {
            Link(name) => vec![item([Item::Triple(triple(subject, name.clone(), object))])],
            Inv(inner) => self.path(object, inner, subject)?,
            Seq(first, second) => {
                let middle = self.fresh();
                let first = self.path(subject, first, middle.clone().into())?;
                cross(first, &self.path(middle.into(), second, object)?)
            },
            Alt(first, second) => {
                let mut branches = self.path(subject.clone(), first, object.clone())?;
                branches.extend(self.path(subject, second, object)?);
                branches
            },
            ZeroOrOnePath(inner) => {
                if self.allocates {
                    return Err("an optional path in a rule that creates nodes".into());
                }
                let mut branches = vec![Branch {
                    items: Vec::new(),
                    merges: vec![(object.clone(), subject.clone())],
                }];
                branches.extend(self.path(subject, inner, object)?);
                branches
            },
            ZeroOrMorePath(inner) => {
                let repeated = OneOrMorePath(inner.clone());
                self.path(subject, &ZeroOrOnePath(Box::new(repeated)), object)?
            },
            OneOrMorePath(inner) => {
                let name = self.working("path");
                let [from, over, to] = [self.fresh(), self.fresh(), self.fresh()];
                let start = self.path(from.clone().into(), inner, to.clone().into())?;
                let step = self.path(over.clone().into(), inner, to.clone().into())?;
                if start
                    .iter()
                    .chain(&step)
                    .any(|branch| !branch.merges.is_empty())
                {
                    return Err("a repeated path that can be empty".into());
                }
                let head = triple(from.clone(), name.clone(), to);
                self.derive(&head, start)?;
                let reached = item([Item::Triple(triple(from, name.clone(), over))]);
                self.derive(&head, cross(vec![reached], &step))?;
                vec![item([Item::Triple(triple(subject, name, object))])]
            },
            Nps(names) => {
                let predicate = self.fresh();
                let names = names.iter().cloned().map(Expression::NamedNode).collect();
                let listed = Expression::In(Box::new(predicate.clone().into()), names);
                vec![item([
                    Item::Triple(triple(subject, predicate, object)),
                    Item::Filter(Expression::FunctionCall(op::LOGICAL_NOT, vec![listed])),
                ])]
            },
        })
    }
}

impl Branch {
    /// Applies the merges, or drops the branch when two different constants are equated.
    pub fn settle(
        self,
        heads: Vec<TripleTemplate>,
    ) -> Result<Option<(Vec<TripleTemplate>, Vec<Item>)>> {
        self.settle_around(heads, &BTreeSet::new())
    }

    /// As `settle`, for a branch inside a negation: an outer variable keeps its own binding.
    fn settle_within(self, outer: &BTreeSet<Variable>) -> Result<Option<Vec<Item>>> {
        let settled = self.settle_around(Vec::new(), outer)?;
        Ok(settled.map(|(_, items)| items))
    }

    fn settle_around(
        self,
        mut heads: Vec<TripleTemplate>,
        outer: &BTreeSet<Variable>,
    ) -> Result<Option<(Vec<TripleTemplate>, Vec<Item>)>> {
        let this = Variable::new_unchecked("this");
        let kept = |term: &TermPattern| match term {
            TermPattern::Variable(name) => *name == this || outer.contains(name),
            _ => true,
        };
        let mut items = self.items;
        let mut merges = self.merges;
        while let Some((left, right)) = merges.pop() {
            if left == right {
                continue;
            }
            let bound = |term: &TermPattern| matches!(term, TermPattern::Variable(name) if outer.contains(name));
            let map = match (left, right) {
                (left, right) if kept(&left) && kept(&right) && (bound(&left) || bound(&right)) => {
                    let (Some(left), Some(right)) = (value(&left), value(&right)) else {
                        return Err("a path between triple terms".into());
                    };
                    items.push(Item::Filter(Expression::FunctionCall(
                        op::SAME_TERM,
                        vec![left, right],
                    )));
                    continue;
                },
                (TermPattern::Variable(name), other) if name != this && !outer.contains(&name) => {
                    Substitution::from([(name, other)])
                },
                (other, TermPattern::Variable(name)) | (TermPattern::Variable(name), other) => {
                    Substitution::from([(name, other)])
                },
                _ => return Ok(None),
            };
            for (left, right) in &mut merges {
                *left = term(left, &map);
                *right = term(right, &map);
            }
            heads = heads
                .iter()
                .filter_map(|head| substitute_template(head, &map))
                .collect();
            let Some(replaced) = substitute_items(&items, &map)? else {
                return Ok(None);
            };
            items = replaced;
        }
        Ok(Some((heads, items)))
    }
}
