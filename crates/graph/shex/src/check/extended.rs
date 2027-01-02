//! Shapes that extend others, if each predicate says which of them a statement is for. rudof checks those where the
//! statements have to be divided.

use std::collections::{HashMap, HashSet};

use mere_shapes::Data;
use shex_ast::ir::extend_alternative::ExtendAlternative;
use shex_ast::ir::shape::Shape;
use shex_ast::ir::shape_expr::ShapeExpr;
use shex_ast::{Pred, ShapeLabelIdx};

use super::shapes::{Arcs, number};
use crate::CompiledSchema;

/// The most parts that the ways for one shape have together.
const PARTS: usize = 1 << 8;

/// One alternative for each shape that a shape extends.
#[derive(Debug)]
pub(super) struct Way<'a> {
    /// The shape itself and those that it extends, with its `EXTRA` and its `CLOSED`.
    pub(super) parts: Vec<Arcs<'a>>,
    /// What the extended ones say after their `AND`.
    pub(super) beside: Vec<usize>,
}

/// All that has to hold for a [`Way`].
#[derive(Clone, Copy)]
pub(super) enum Step<'a> {
    Part(&'a Arcs<'a>),
    Beside(usize),
}

impl<'a> Way<'a> {
    pub(super) fn steps(&'a self) -> impl Iterator<Item = Step<'a>> {
        let beside = self.beside.iter().copied().map(Step::Beside);
        self.parts.iter().map(Step::Part).chain(beside)
    }

    fn new(
        schema: &'a CompiledSchema,
        data: &Data,
        shape: &'a Shape,
        chosen: &ExtendAlternative,
    ) -> Option<Self> {
        let labels = chosen.bucket_shapes().iter();
        let shapes = labels.filter_map(|label| match schema.expression(number(label)) {
            ShapeExpr::Shape(shape) => Some((label, &**shape)),
            _ => None,
        });
        let shapes: Vec<_> = shapes.collect();
        let mut owners = HashMap::new();
        for &(label, part) in &shapes {
            let mut names = names(part);
            let is_alone = names.all(|it| *owners.entry(it).or_insert(label) == label);
            if !is_alone || schema.needs_engine(part) {
                return None;
            }
        }
        for constraint in chosen.constraints() {
            let scope = constraint.scope();
            // Such a shape only sees the statements of its scope, and those that no part is about.
            let sees = |name: &Pred| {
                let in_scope = |owner: &&_| scope.contains(owner);
                owners.get(name).is_none_or(in_scope) && !shape.is_extra(name)
            };
            let sees_all = |it: &Shape| {
                let mut names = names(it);
                scope.is_empty() || !it.is_closed() && names.all(sees)
            };
            if !stands_alone(schema, *constraint.expr(), sees_all) {
                return None;
            }
        }
        let arcs = |(_, it): &(_, &'a Shape)| Arcs::new(schema, data, it, shape);
        let mut parts: Vec<_> = shapes.iter().map(arcs).collect();
        if shape.is_closed() {
            parts[0].closed = Some(Arcs::named(&parts));
        }
        let beside = chosen.constraints().iter();
        Some(Self {
            parts,
            beside: beside.map(|it| number(it.expr())).collect(),
        })
    }
}

/// The ways in which a node can conform to a shape that extends others. `None` if only rudof can check one of them.
pub(super) fn ways<'a>(
    schema: &'a CompiledSchema,
    data: &Data,
    at: usize,
    shape: &'a Shape,
) -> Option<Vec<Way<'a>>> {
    // The first part of each is the shape itself.
    let chosen = schema.ir.extend_alternatives(&ShapeLabelIdx::from(at));
    let parts = chosen.iter().map(|it| it.bucket_shapes().len());
    if parts.sum::<usize>() > PARTS {
        return None;
    }
    let ways = chosen.iter().map(|it| Way::new(schema, data, shape, it));
    ways.collect()
}

fn names(shape: &Shape) -> impl Iterator<Item = &Pred> {
    shape.triple_expr().components().map(|(_, name, _)| name)
}

/// Whether an expression after an `AND` says the same as anywhere else. There, a reference means the shape itself, and
/// not one that extends it.
fn stands_alone(
    schema: &CompiledSchema,
    expression: ShapeLabelIdx,
    sees_all: impl Fn(&Shape) -> bool,
) -> bool {
    let mut seen = HashSet::new();
    let mut next = vec![expression];
    while let Some(at) = next.pop() {
        if !seen.insert(at) {
            continue;
        }
        if schema.ir.is_abstract(&at) || !schema.ir.children(&at).is_empty() {
            return false;
        }
        let alone = match schema.expression(number(&at)) {
            ShapeExpr::ShapeAnd { exprs } | ShapeExpr::ShapeOr { exprs } => {
                next.extend(exprs);
                true
            },
            ShapeExpr::ShapeNot { expr } | ShapeExpr::Ref { idx: expr } => {
                next.push(*expr);
                true
            },
            ShapeExpr::Shape(shape) => shape.extends().is_empty() && sees_all(shape),
            ShapeExpr::NodeConstraint(_) | ShapeExpr::External {} | ShapeExpr::Empty => true,
            ShapeExpr::TripleTerm(_) => false,
        };
        if !alone {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests;
