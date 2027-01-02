//! Shapes as the quick check reads them: every term of theirs is a number of the dataset.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::AtomicUsize;

use mere::dataset::TermId;
use mere_shapes::{Checked, Datatype, Ticks, Value};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::SHACLPath;
use rudof_rdf::rdf_core::term::Object;
use rudof_rdf::rdf_core::term::literal::{ConcreteLiteral, Literal as _};
use shacl::ir::components::Pattern;
use shacl::ir::{IRComponent, IRNodeExpr, IRShape, ShapeLabelIdx};
use shacl::types::NodeKind;
use shacl::validator::ConformanceDisallows;

use super::data::Data;
use super::links;
use super::path::Path;

#[derive(Debug, Default)]
pub(super) struct Shape {
    pub(super) path: Option<Path>,
    /// A node that does not conform to all of these is left alone.
    pub(super) conditions: Vec<usize>,
    pub(super) constraints: Vec<Constraint>,
    pub(super) properties: Vec<usize>,
    /// Whether only rudof can check something of it that cannot be checked alone.
    pub(super) own_unknown: bool,
    /// Whether only rudof can check something of it or below it.
    pub(super) unknown: bool,
    /// Whether its verdicts are settled one by one and kept. Every circle of shapes goes through such a shape.
    pub(super) cut: bool,
    /// Whether it is one of those or leads to one.
    pub(super) circular: bool,
    /// Whether it leads to a circle of property shapes. Only rudof can follow that for the results of a node.
    pub(super) entangled: bool,
    /// Whether something of it or below it makes rudof look at all nodes, however few it has to check.
    pub(super) gathers: bool,
    /// Whether it reads several properties of the same value.
    pub(super) wide: bool,
}

impl Shape {
    /// The property shapes that can be checked alone, as their focus nodes are those of the shape.
    pub(super) fn separate(&self) -> &[usize] {
        if self.path.is_none() {
            &self.properties
        } else {
            &[]
        }
    }
}

#[derive(Debug)]
pub(super) struct Constraint {
    pub(super) rule: Rule,
    /// Whether a node that breaks it does not conform.
    pub(super) counts: bool,
}

#[derive(Debug)]
pub(super) enum Rule {
    Nothing,
    Count {
        least: usize,
        most: usize,
    },
    Class(Classes),
    Datatype(Vec<Datatype>),
    Kind(Vec<NodeKind>),
    Range {
        limit: Value,
        accepts: fn(Ordering) -> bool,
    },
    Length {
        least: usize,
        most: usize,
    },
    Pattern(Pattern),
    SingleLine,
    LanguageIn(Vec<String>),
    UniqueLanguage,
    /// The values are some of these.
    In(Vec<TermId>),
    Has(Option<TermId>),
    ClassBelow(Vec<TermId>),
    /// The value has no other properties than these.
    Closed(Vec<TermId>),
    Equals(Path),
    Disjoint(Path),
    Within(Path),
    Before {
        path: Path,
        accepts: fn(Ordering) -> bool,
    },
    All(Vec<usize>),
    Any(Vec<usize>),
    One(Vec<usize>),
    Not(usize),
    Some(usize),
    Qualified {
        shape: usize,
        /// Values that conform to one of these do not count.
        others: Vec<usize>,
        least: isize,
        most: isize,
    },
    Members(usize),
    ListLength {
        least: usize,
        most: usize,
    },
    UniqueMembers(bool),
    Reifiers {
        predicate: Option<TermId>,
        shape: usize,
        required: bool,
    },
}

/// The classes that a value may be of.
#[derive(Debug)]
pub(super) struct Classes {
    /// With all that are below them.
    pub(super) all: Vec<TermId>,
    /// No fewer than they have instances.
    pub(super) instances_at_most: usize,
    /// How often it was asked of what class a value is.
    pub(super) asked: AtomicUsize,
    /// A bit for each term that is an instance, once it was asked often.
    pub(super) instances: OnceLock<Vec<u64>>,
}

pub(super) struct Compiler<'a> {
    pub(super) data: &'a Data,
    pub(super) disallows: &'a ConformanceDisallows,
    /// Where each shape is in the list of all.
    pub(super) places: &'a HashMap<ShapeLabelIdx, usize>,
    pub(super) ticks: Ticks<'a>,
}

/// What a constant expression says, and `None` for another one.
fn constant(expression: &IRNodeExpr) -> Option<bool> {
    let value = expression.as_constant()?;
    Some(matches!(value, Object::Literal(literal) if literal_is_true(&literal)))
}

fn literal_is_true(literal: &ConcreteLiteral) -> bool {
    oxrdf::Literal::from(literal.clone()).to_bool() == Some(true)
}

/// Whether one of these is true. `None` if only rudof can say so.
fn switched_off<'a>(expressions: impl IntoIterator<Item = &'a IRNodeExpr>) -> Option<bool> {
    let values: Option<Vec<bool>> = expressions.into_iter().map(constant).collect();
    Some(values?.contains(&true))
}

impl Compiler<'_> {
    pub(super) fn shapes(&mut self, shapes: &[&IRShape]) -> Vec<Shape> {
        let mut compiled: Vec<_> = shapes.iter().map(|shape| self.shape(shape)).collect();
        links::link(&mut compiled);
        compiled
    }

    fn shape(&mut self, shape: &IRShape) -> Shape {
        let off = switched_off(shape.deactivated());
        if off == Some(true) {
            return Shape::default();
        }
        let path = shape.path().map(|path| self.path(path));
        let mut gathers = off.is_none();
        let mut unknown = false;
        let annotations = shape.annotations();
        let mut constraints = Vec::new();
        for (at, component) in shape.components().iter().enumerate() {
            let all = annotations.of_component(at);
            // Partial overrides apply only to the min or max part. Let the full engine
            // distinguish these, including their individual severity.
            if all.len() > 1
                || (!all.is_empty() && matches!(component, IRComponent::QualifiedValueShape(_)))
            {
                unknown = true;
                continue;
            }
            let overrides = all.first();
            let off = switched_off(overrides.into_iter().flat_map(|it| &it.deactivated));
            if off == Some(true) {
                continue;
            }
            gathers |= off.is_none()
                || matches!(
                    component,
                    IRComponent::UniqueValuesFor(_)
                        | IRComponent::Expression(_)
                        | IRComponent::NodeByExpression(_)
                );
            let Some(rule) = self.rule(component, shape) else {
                unknown = true;
                continue;
            };
            let severity = overrides.and_then(|it| it.severity.as_ref());
            let severity = severity.unwrap_or(shape.severity());
            let counts = self.disallows.contains(severity);
            constraints.push(Constraint { rule, counts });
        }
        if let Some(info) = shape.reifier_info() {
            let predicate = self.data.iri(info.predicate());
            let counts = self.disallows.contains(shape.severity());
            for idx in info.reifier_shape() {
                let rule = Rule::Reifiers {
                    predicate,
                    shape: self.place(idx),
                    required: info.reification_required(),
                };
                constraints.push(Constraint { rule, counts });
            }
        }
        let mut properties = Vec::new();
        for (at, property) in shape.property_shapes().iter().enumerate() {
            let off = switched_off(annotations.of_property_shape(at));
            gathers |= off.is_none();
            if off != Some(true) {
                properties.push(self.place(property));
            }
        }
        if let IRShape::PropertyShape(shape) = shape {
            gathers |= shape.values().is_some() || shape.default_value().is_some();
        }
        Shape {
            path,
            conditions: shape.conditions().iter().map(|it| self.place(it)).collect(),
            constraints,
            properties,
            own_unknown: unknown || gathers,
            gathers,
            ..Shape::default()
        }
    }

    fn place(&self, shape: &ShapeLabelIdx) -> usize {
        self.places[shape]
    }

    fn places(&self, shapes: &[ShapeLabelIdx]) -> Vec<usize> {
        shapes.iter().map(|shape| self.place(shape)).collect()
    }

    fn path(&self, path: &SHACLPath) -> Path {
        Path::new(path, self.data)
    }

    fn classes(&mut self, classes: &[IriS]) -> Vec<TermId> {
        let classes: Vec<_> = classes.iter().filter_map(|it| self.data.iri(it)).collect();
        self.data.with_subclasses(&classes, &mut self.ticks)
    }

    fn numbers<'o>(&self, objects: impl IntoIterator<Item = &'o Object>) -> Vec<TermId> {
        let objects = objects.into_iter();
        let mut numbers: Vec<_> = objects.filter_map(|it| self.data.object(it)).collect();
        numbers.sort_unstable();
        numbers
    }

    fn class_rule(&mut self, classes: &[TermId]) -> Rule {
        let all = self.data.with_subclasses(classes, &mut self.ticks);
        let a = self.data.names.a;
        let rows = |class: &TermId| self.data.rows_at_most(None, a, Some(*class));
        Rule::Class(Classes {
            instances_at_most: all.iter().map(rows).sum(),
            all,
            asked: AtomicUsize::new(0),
            instances: OnceLock::new(),
        })
    }

    /// `None` for what only rudof can check.
    fn rule(&mut self, component: &IRComponent, shape: &IRShape) -> Option<Rule> {
        use IRComponent as C;
        let range = |limit: &ConcreteLiteral, accepts| {
            let limit = Value::new((&oxrdf::Literal::from(limit.clone())).into());
            Rule::Range { limit, accepts }
        };
        let most = usize::MAX;
        let nothing_unless = |rule, holds: bool| if holds { rule } else { Rule::Nothing };
        Some(match component {
            C::MinCount(it) => Rule::Count {
                least: it.min_count(),
                most,
            },
            C::MaxCount(it) => Rule::Count {
                least: 0,
                most: it.max_count(),
            },
            C::Class(it) => self.class_rule(&self.numbers(it.classes())),
            C::Datatype(it) => {
                let datatype = |iri| Datatype::new(iri, Checked::Operands);
                Rule::Datatype(it.datatypes().iter().map(datatype).collect())
            },
            C::NodeKind(it) => Rule::Kind(it.node_kinds().to_vec()),
            C::MinExclusive(it) => range(it.min_exclusive(), Ordering::is_gt),
            C::MaxExclusive(it) => range(it.max_exclusive(), Ordering::is_lt),
            C::MinInclusive(it) => range(it.min_inclusive(), Ordering::is_ge),
            C::MaxInclusive(it) => range(it.max_inclusive(), Ordering::is_le),
            // rudof takes a negative length for a very large one.
            C::MinLength(it) => Rule::Length {
                least: it.min_length() as usize,
                most,
            },
            C::MaxLength(it) => Rule::Length {
                least: 0,
                most: it.max_length() as usize,
            },
            C::Pattern(it) => Rule::Pattern(it.clone()),
            C::SingleLine(it) => nothing_unless(Rule::SingleLine, it.single_line()),
            C::LanguageIn(it) => Rule::LanguageIn(
                it.langs()
                    .iter()
                    .map(|it| it.as_str().to_lowercase())
                    .collect(),
            ),
            C::UniqueLang(it) => nothing_unless(Rule::UniqueLanguage, it.unique_lang()),
            C::In(it) => Rule::In(self.numbers(it.values())),
            C::HasValue(it) => Rule::Has(self.data.object(it.value())),
            C::RootClass(it) => Rule::ClassBelow(self.classes(it.classes())),
            C::Closed(it) if it.by_types() => return None,
            C::Closed(it) if !it.is_closed() => Rule::Nothing,
            C::Closed(_) => {
                let allowed = shape.allowed_properties();
                let mut allowed: Vec<_> =
                    allowed.iter().filter_map(|it| self.data.iri(it)).collect();
                allowed.sort_unstable();
                Rule::Closed(allowed)
            },
            C::Equals(it) => Rule::Equals(self.path(it.path())),
            C::Disjoint(it) => Rule::Disjoint(self.path(it.path())),
            C::SubsetOf(it) => Rule::Within(self.path(it.path())),
            C::LessThan(it) => Rule::Before {
                path: self.path(it.path()),
                accepts: Ordering::is_lt,
            },
            C::LessThanOrEquals(it) => Rule::Before {
                path: self.path(it.path()),
                accepts: Ordering::is_le,
            },
            C::Node(it) => Rule::All(vec![self.place(it.shape())]),
            C::And(it) => Rule::All(self.places(it.shapes())),
            C::Or(it) => Rule::Any(self.places(it.shapes())),
            C::Xone(it) => Rule::One(self.places(it.shapes())),
            C::Not(it) => Rule::Not(self.place(it.shape())),
            C::SomeValue(it) => Rule::Some(self.place(&it.shape())),
            C::QualifiedValueShape(it) => Rule::Qualified {
                shape: self.place(it.shape()),
                others: self.places(it.siblings()),
                least: it.qualified_min_count().unwrap_or(isize::MIN),
                most: it.qualified_max_count().unwrap_or(isize::MAX),
            },
            C::MemberShape(it) => Rule::Members(self.place(&it.shape())),
            C::MinListLength(it) => Rule::ListLength {
                least: it.min_list_length().try_into().ok()?,
                most,
            },
            C::MaxListLength(it) => Rule::ListLength {
                least: 0,
                most: it.max_list_length().try_into().ok()?,
            },
            C::UniqueMembers(it) => Rule::UniqueMembers(it.unique_members()),
            C::Custom(_) => return None,
            C::Deactivated(_) => Rule::Nothing,
            C::UniqueValuesFor(_)
            | C::Expression(_)
            | C::NodeByExpression(_)
            | C::BasicSparql(_) => return None,
        })
    }
}

impl Rule {
    /// The shapes that it refers to.
    pub(super) fn shapes(&self) -> Vec<usize> {
        match self {
            Self::All(shapes) | Self::Any(shapes) | Self::One(shapes) => shapes.clone(),
            Self::Not(shape)
            | Self::Some(shape)
            | Self::Members(shape)
            | Self::Reifiers { shape, .. } => vec![*shape],
            Self::Qualified { shape, others, .. } => {
                others.iter().copied().chain([*shape]).collect()
            },
            _ => Vec::new(),
        }
    }
}
