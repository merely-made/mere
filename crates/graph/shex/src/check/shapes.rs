//! The shapes of a schema, as the numbers of one dataset say them.

use std::collections::HashMap;
use std::ops::Range;
use std::slice;

use mere::dataset::TermId;
use mere_shapes::{Data, links};
use rbe::{Component, MatchCond};
use shex_ast::ir::shape;
use shex_ast::ir::shape_expr::ShapeExpr;
use shex_ast::{Cond, Expr, Pred, ShapeLabelIdx};

use super::counts::Counts;
use super::extended::{Step, Way, ways};
use super::values::Rule;
use crate::CompiledSchema;

#[derive(Debug)]
pub(super) struct Shape<'a> {
    pub(super) form: Form<'a>,
    /// The shapes that extend this one, each with those that have to hold beside it.
    pub(super) children: Vec<Vec<usize>>,
    /// Whether a node only conforms by one of the children.
    pub(super) is_abstract: bool,
    /// See [`links::cuts`]. The verdicts of such a shape are kept.
    pub(super) cut: bool,
    /// Whether it reads several properties of a node.
    pub(super) wide: bool,
}

#[derive(Debug)]
pub(super) enum Form<'a> {
    Any,
    /// `EXTERNAL`, and nothing says what it is.
    Never,
    All(Vec<usize>),
    Some(Vec<usize>),
    Not(usize),
    Same(usize),
    Value(Vec<Rule<'a>>),
    Arcs(Arcs<'a>),
    Extended(Vec<Way<'a>>),
    /// Only rudof can check it, with its children.
    Unknown,
}

/// A shape with triple constraints.
#[derive(Debug)]
pub(super) struct Arcs<'a> {
    /// The only predicates that a node can have, in order.
    pub(super) closed: Option<Vec<TermId>>,
    /// Whether every value has to fit the only constraint of its property.
    pub(super) plain: bool,
    pub(super) properties: Vec<Property<'a>>,
    /// In the order of the properties.
    pub(super) constraints: Vec<Constraint<'a>>,
    pub(super) counts: Counts,
    pub(super) table: &'a Expr,
}

#[derive(Debug)]
pub(super) struct Property<'a> {
    pub(super) name: &'a Pred,
    /// `None` if the dataset does not have the predicate.
    pub(super) predicate: Option<TermId>,
    /// Whether values can fit none of the constraints.
    pub(super) extra: bool,
    pub(super) constraints: Range<usize>,
}

/// What a value has to be like.
#[derive(Debug)]
pub(super) struct Constraint<'a> {
    pub(super) component: Component,
    pub(super) rules: Vec<Rule<'a>>,
    pub(super) references: Vec<usize>,
}

pub(super) fn shapes<'a>(schema: &'a CompiledSchema, data: &Data) -> Vec<Shape<'a>> {
    let mut shapes: Vec<_> = (0..schema.len())
        .map(|at| Shape::new(schema, data, at))
        .collect();
    let links: Vec<_> = shapes.iter().map(Shape::links).collect();
    let of_values: Vec<_> = shapes.iter().flat_map(Shape::of_values).collect();
    for (shape, cut) in shapes.iter_mut().zip(links::cuts(&links, &of_values)) {
        shape.cut |= cut;
    }
    let mut read = vec![None; shapes.len()];
    for at in 0..shapes.len() {
        shapes[at].wide = properties(&shapes, at, &mut read) > 1;
    }
    shapes
}

/// How many properties a check of a node reads before it comes to other nodes.
fn properties(shapes: &[Shape<'_>], at: usize, read: &mut Vec<Option<usize>>) -> usize {
    if let Some(known) = read[at] {
        return known;
    }
    // Without cuts there are no circles, and only so many levels.
    let mut below = |&part: &usize| match shapes[part].cut {
        true => 0,
        false => properties(shapes, part, read),
    };
    let of_arcs = |arcs: &Arcs<'_>| match arcs.closed {
        Some(_) => 2,
        None => arcs
            .properties
            .iter()
            .filter(|it| it.name.is_direct())
            .count(),
    };
    let own = match &shapes[at].form {
        Form::All(parts) | Form::Some(parts) => parts.iter().map(below).sum(),
        Form::Not(part) | Form::Same(part) => [part].into_iter().map(below).sum(),
        Form::Arcs(arcs) => of_arcs(arcs),
        Form::Extended(ways) => {
            let steps = ways.iter().flat_map(Way::steps);
            steps
                .map(|step| match step {
                    Step::Part(arcs) => of_arcs(arcs),
                    Step::Beside(part) => below(&part),
                })
                .sum()
        },
        Form::Any | Form::Never | Form::Value(_) | Form::Unknown => 0,
    };
    let own = own.min(2);
    read[at] = Some(own);
    own
}

pub(super) fn number(shape: &ShapeLabelIdx) -> usize {
    usize::from(*shape)
}

impl<'a> Shape<'a> {
    fn new(schema: &'a CompiledSchema, data: &Data, at: usize) -> Self {
        let form = Form::new(schema, data, at);
        let unknown = matches!(form, Form::Unknown);
        let index = ShapeLabelIdx::from(at);
        let children = schema.ir.children(&index).into_iter().map(|child| {
            let beside = schema.ir.besides(&child);
            [child].iter().chain(&beside).map(number).collect()
        });
        Self {
            children: children.filter(|_| !unknown).collect(),
            is_abstract: schema.ir.is_abstract(&index),
            cut: unknown,
            wide: false,
            form,
        }
    }

    /// The shapes that a check goes on to.
    fn links(&self) -> Vec<usize> {
        let mut links = match &self.form {
            Form::All(parts) | Form::Some(parts) => parts.clone(),
            Form::Not(part) | Form::Same(part) => vec![*part],
            Form::Arcs(_) => self.of_values(),
            Form::Extended(ways) => {
                let beside = ways.iter().flat_map(|it| &it.beside).copied();
                beside.chain(self.of_values()).collect()
            },
            Form::Any | Form::Never | Form::Value(_) | Form::Unknown => Vec::new(),
        };
        links.extend(self.children.iter().flatten());
        links
    }

    /// The shapes of values.
    fn of_values(&self) -> Vec<usize> {
        let parts: Vec<_> = match &self.form {
            Form::Arcs(arcs) => vec![arcs],
            Form::Extended(ways) => ways.iter().flat_map(|it| &it.parts).collect(),
            _ => Vec::new(),
        };
        let constraints = parts.iter().flat_map(|it| &it.constraints);
        constraints.flat_map(|it| &it.references).copied().collect()
    }
}

impl<'a> Form<'a> {
    fn new(schema: &'a CompiledSchema, data: &Data, at: usize) -> Self {
        let numbers = |shapes: &[ShapeLabelIdx]| shapes.iter().map(number).collect();
        match schema.expression(at) {
            ShapeExpr::Empty => Self::Any,
            ShapeExpr::TripleTerm(_) => Self::Unknown,
            ShapeExpr::External {} => Self::Never,
            ShapeExpr::ShapeAnd { exprs } => Self::All(numbers(exprs)),
            ShapeExpr::ShapeOr { exprs } => Self::Some(numbers(exprs)),
            ShapeExpr::ShapeNot { expr } => Self::Not(number(expr)),
            ShapeExpr::Ref { idx } => Self::Same(number(idx)),
            ShapeExpr::NodeConstraint(_) => {
                let cond = &schema.constraints[&at];
                if schema.acts(cond) {
                    return Self::Unknown;
                }
                let mut rules = Vec::new();
                add(cond, schema, data, &mut rules, &mut Vec::new());
                Self::Value(rules)
            },
            ShapeExpr::Shape(shape) if schema.needs_engine(shape) => Self::Unknown,
            ShapeExpr::Shape(shape) if shape.extends().is_empty() => {
                let mut arcs = Arcs::new(schema, data, shape, shape);
                if shape.is_closed() {
                    arcs.closed = Some(Arcs::named(slice::from_ref(&arcs)));
                }
                Self::Arcs(arcs)
            },
            ShapeExpr::Shape(shape) => {
                ways(schema, data, at, shape).map_or(Self::Unknown, Self::Extended)
            },
        }
    }
}

impl<'a> Arcs<'a> {
    /// The constraints of a shape, which is not closed yet.
    pub(super) fn new(
        schema: &'a CompiledSchema,
        data: &Data,
        shape: &'a shape::Shape,
        enclosing: &shape::Shape,
    ) -> Self {
        let table = shape.triple_expr();
        let mut components: Vec<_> = table.components().collect();
        components.sort_by_key(|(_, name, _)| (name.iri().as_str(), name.is_direct()));
        let mut properties: Vec<Property<'a>> = Vec::new();
        let mut constraints = Vec::new();
        let mut places = HashMap::new();
        for (at, (component, name, cond)) in components.into_iter().enumerate() {
            match properties.last_mut().filter(|last| last.name == name) {
                Some(last) => last.constraints.end = at + 1,
                None => properties.push(Property {
                    name,
                    predicate: data.iri(name.iri()),
                    extra: enclosing.is_extra(name),
                    constraints: at..at + 1,
                }),
            }
            let mut constraint = Constraint {
                component,
                rules: Vec::new(),
                references: Vec::new(),
            };
            let Constraint {
                rules, references, ..
            } = &mut constraint;
            add(cond, schema, data, rules, references);
            constraints.push(constraint);
            places.insert(component, at);
        }
        Self {
            closed: None,
            plain: properties
                .iter()
                .all(|it| !it.extra && it.constraints.len() == 1),
            properties,
            constraints,
            counts: Counts::new(table.expression(), &places),
            table,
        }
    }

    /// The predicates that these parts name and the dataset has.
    pub(super) fn named(parts: &[Self]) -> Vec<TermId> {
        let properties = parts.iter().flat_map(|it| &it.properties);
        let direct = properties.filter(|it| it.name.is_direct());
        let mut named: Vec<_> = direct.filter_map(|it| it.predicate).collect();
        named.sort_unstable();
        named
    }
}

/// Adds what a condition asks for.
fn add<'a>(
    cond: &'a Cond,
    schema: &'a CompiledSchema,
    data: &Data,
    rules: &mut Vec<Rule<'a>>,
    references: &mut Vec<usize>,
) {
    match cond {
        MatchCond::Single(one) => {
            let rule = one.kind().and_then(|kind| Rule::new(kind, schema, data));
            rules.extend(rule);
        },
        MatchCond::Ref(shape) => references.push(number(shape)),
        MatchCond::And(conds) => {
            let conds = conds.iter();
            conds.for_each(|it| add(it, schema, data, rules, references));
        },
    }
}
