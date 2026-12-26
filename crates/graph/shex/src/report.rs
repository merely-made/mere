//! What a check says.

use std::cmp::Ordering;
use std::fmt;

use mere::query::Ended;
use mere_shapes::order;
use oxrdf::{NamedNode, Term};

use crate::ShapeLabel;

#[derive(Clone, Debug)]
pub struct ValidationReport {
    /// Whether every node of the map conforms to its shape. Never so if the check has ended early.
    pub conforms: bool,
    /// How many pairs of a node and a shape were checked.
    pub checked: usize,
    pub findings: Vec<Finding>,
    pub ended: Ended,
}

/// A node that does not conform to its shape.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub node: Term,
    pub shape: ShapeLabel,
    pub reasons: Vec<Reason>,
    /// Whether there are more reasons than these.
    pub more: bool,
}

impl Finding {
    /// The order of a report.
    pub(crate) fn order(&self, other: &Self) -> Ordering {
        let shapes = self.shape.cmp(&other.shape);
        shapes.then_with(|| order(&self.node, &other.node))
    }
}

/// The statements of a node with a predicate, or those that have the node as their object.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Property {
    pub predicate: NamedNode,
    pub inverse: bool,
}

/// Why a node does not conform to a shape.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    /// A node breaks a rule about single nodes, which is written as in ShExC.
    Rule { node: Term, rule: String },
    /// A property has too few or too many values. For an `EXTRA` one, `found` only counts those that fit.
    Count {
        property: Property,
        found: usize,
        least: usize,
        most: Option<usize>,
    },
    /// Each property can have as many values, but not all of them together.
    Numbers(Vec<(Property, usize)>),
    /// A value fits none of the constraints of its property.
    Value {
        property: Property,
        value: Term,
        reasons: Vec<Reason>,
    },
    /// The shape is closed and does not name this predicate.
    Closed(NamedNode),
    /// A node does not conform to another shape. A check of that pair says why.
    Shape { node: Term, shape: ShapeLabel },
    /// A node conforms to a shape, and must not. A ShExPath says which one.
    Not { node: Term, shape: String },
    /// None of the alternatives holds, each for its own reasons.
    Or(Vec<Vec<Reason>>),
    /// The shape is `EXTERNAL`, and has no definition.
    External,
    /// The shape is `ABSTRACT`, and no other one extends it.
    Abstract,
    /// A start action of the schema has failed.
    StartAction(NamedNode),
    /// In the words of rudof, for shapes that extend others or run semantic actions.
    Other(String),
}

impl fmt::Display for Property {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let inverse = if self.inverse { "^" } else { "" };
        write!(f, "{inverse}{}", self.predicate)
    }
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} does not conform to {}", self.node, self.shape)?;
        if !self.reasons.is_empty() {
            f.write_str(": ")?;
            list(f, &self.reasons)?;
        }
        if self.more {
            f.write_str("; and more")?;
        }
        Ok(())
    }
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rule { node, rule } => write!(f, "{node} does not fit {rule}"),
            Self::Count {
                property,
                found,
                least,
                most,
            } => {
                let values = if *found == 1 { "value" } else { "values" };
                write!(f, "{property} has {found} {values}, and needs ")?;
                match most {
                    Some(most) if most == least => write!(f, "{least}"),
                    Some(most) => write!(f, "{least} to {most}"),
                    None => write!(f, "at least {least}"),
                }
            },
            Self::Numbers(numbers) => {
                f.write_str("these numbers of values do not go together:")?;
                numbers
                    .iter()
                    .try_for_each(|(property, number)| write!(f, " {property} {number}"))
            },
            Self::Value {
                property,
                value,
                reasons,
            } => {
                write!(f, "{property} has the value {value} (")?;
                list(f, reasons)?;
                f.write_str(")")
            },
            Self::Closed(predicate) => write!(f, "{predicate} is not in the closed shape"),
            Self::Shape { node, shape } => write!(f, "{node} does not conform to {shape}"),
            Self::Not { node, shape } => write!(f, "{node} conforms to {shape}, and must not"),
            Self::Or(alternatives) => {
                f.write_str("no alternative holds")?;
                for reasons in alternatives {
                    f.write_str(" (")?;
                    list(f, reasons)?;
                    f.write_str(")")?;
                }
                Ok(())
            },
            Self::External => f.write_str("the shape is EXTERNAL and has no definition"),
            Self::Abstract => f.write_str("the shape is ABSTRACT and no other one extends it"),
            Self::StartAction(name) => write!(f, "the start action {name} has failed"),
            Self::Other(text) => f.write_str(text),
        }
    }
}

fn list(f: &mut fmt::Formatter<'_>, reasons: &[Reason]) -> fmt::Result {
    for (at, reason) in reasons.iter().enumerate() {
        if at > 0 {
            f.write_str("; ")?;
        }
        write!(f, "{reason}")?;
    }
    Ok(())
}
