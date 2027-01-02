//! Shape targets and `sh:condition` shapes as rule bodies over the focus node.

use std::collections::BTreeSet;

use oxrdf::vocab::{rdf, rdfs};
use oxrdf::{NamedNode, NamedOrBlankNode, Term, Variable};
use spargebra::algebra::{Expression, PropertyPathExpression};
use spargebra::term::TermPattern;
use spargebra::vocab::sparql as op;

use super::super::WORKING;
use super::body::{Branch, Branches, Item, Lowering, Result, cross, item, triple};
use super::graph::{SH, Shapes, sh};

/// Counts above this are refused, since each one is a join.
const MAX_COUNT: usize = 8;

const DESCRIPTIVE: &[&str] = &[
    "deactivated",
    "defaultValue",
    "description",
    "group",
    "message",
    "name",
    "order",
    "path",
    "rule",
    "severity",
    "targetClass",
    "targetNode",
    "targetObjectsOf",
    "targetSubjectsOf",
    "unit",
];

pub(super) fn constant(value: &Term) -> Result<TermPattern> {
    match value {
        Term::NamedNode(name) => Ok(name.clone().into()),
        Term::Literal(literal) => Ok(literal.clone().into()),
        _ => Err("a blank node or triple term as a constant".into()),
    }
}

impl Lowering {
    pub fn targets(&mut self, shapes: &Shapes<'_>, shape: &NamedOrBlankNode) -> Result<Branches> {
        for name in ["target", "targetWhere"] {
            if !shapes.objects(shape, &sh(name)).is_empty() {
                return Err(format!("sh:{name}"));
            }
        }
        let this = Variable::new_unchecked("this");
        let mut branches: Branches = shapes
            .objects(shape, &sh("targetNode"))
            .iter()
            .map(|node| {
                Ok(Branch {
                    items: Vec::new(),
                    merges: vec![(this.clone().into(), constant(node)?)],
                })
            })
            .collect::<Result<_>>()?;
        let mut classes = shapes.objects(shape, &sh("targetClass"));
        if shapes.is_a(shape, rdfs::CLASS) {
            classes.push(shape.clone().into());
        }
        for class in classes {
            branches.extend(self.instances(this.clone(), &class)?);
        }
        for (name, forward) in [("targetSubjectsOf", true), ("targetObjectsOf", false)] {
            for predicate in shapes.objects(shape, &sh(name)) {
                let Term::NamedNode(predicate) = predicate else {
                    return Err(format!("sh:{name} without an IRI"));
                };
                let other = self.fresh();
                let (from, to) = if forward {
                    (this.clone(), other)
                } else {
                    (other, this.clone())
                };
                branches.push(item([Item::Triple(triple(from, predicate, to))]));
            }
        }
        Ok(branches)
    }

    /// The SHACL instances of a class: its direct type or any subclass of it in the data.
    pub fn instances(&mut self, node: Variable, class: &Term) -> Result<Branches> {
        let above = PropertyPathExpression::from(rdfs::SUB_CLASS_OF);
        let path = PropertyPathExpression::Seq(
            Box::new(rdf::TYPE.into()),
            Box::new(PropertyPathExpression::ZeroOrMorePath(Box::new(above))),
        );
        self.path(node.into(), &path, constant(class)?)
    }

    /// Conformance to a condition, and to the superclass shapes of one that is also a class.
    pub fn condition_shape(
        &mut self,
        shapes: &Shapes<'_>,
        condition: &NamedOrBlankNode,
    ) -> Result<Branches> {
        let node_shape = sh("NodeShape");
        let is_both = |node: &NamedOrBlankNode| {
            shapes.is_a(node, node_shape.clone()) && shapes.is_a(node, rdfs::CLASS)
        };
        let mut required = vec![condition.clone()];
        if is_both(condition) {
            required.extend(
                shapes
                    .superclasses(&condition.clone().into())
                    .into_iter()
                    .skip(1)
                    .filter_map(|class| NamedOrBlankNode::try_from(class).ok())
                    .filter(is_both),
            );
        }
        let mut branches = vec![Branch::default()];
        for shape in required {
            if !flag(shapes, &shape)? {
                branches = cross(branches, &self.conforms(shapes, &shape)?);
            }
        }
        Ok(branches)
    }

    fn conforms(&mut self, shapes: &Shapes<'_>, shape: &NamedOrBlankNode) -> Result<Branches> {
        if !shapes.objects(shape, &sh("path")).is_empty() {
            return self.property(shapes, shape);
        }
        let mut branches = vec![Branch::default()];
        for (name, value) in parameters(shapes, shape) {
            if name != "property" {
                return Err(format!("sh:{name} on a condition's node shape"));
            }
            let property =
                NamedOrBlankNode::try_from(value).map_err(|_| "a literal property shape")?;
            if !flag(shapes, &property)? {
                branches = cross(branches, &self.property(shapes, &property)?);
            }
        }
        Ok(branches)
    }

    fn property(&mut self, shapes: &Shapes<'_>, shape: &NamedOrBlankNode) -> Result<Branches> {
        let this = Variable::new_unchecked("this");
        let outer = BTreeSet::from([this.clone()]);
        let [path] = shapes
            .objects(shape, &sh("path"))
            .try_into()
            .map_err(|_| "a property shape without one path")?;
        let path = property_path(shapes, &path)?;
        let mut branches = vec![Branch::default()];
        for (name, parameter) in parameters(shapes, shape) {
            let check = match name.as_str() {
                "minCount" => self.at_least(&path, count(&parameter)?)?,
                "maxCount" => {
                    let most = count(&parameter)?;
                    vec![self.negation(&outer, |lowering| lowering.at_least(&path, most + 1))?]
                },
                "hasValue" => self.path(this.clone().into(), &path, constant(&parameter)?)?,
                "datatype" | "nodeKind" => {
                    let value = self.fresh();
                    let wrong = if name == "datatype" {
                        other_datatype(shapes, &value, &parameter)?
                    } else {
                        other_kind(&value, &parameter)?
                    };
                    let wrong = [item(wrong.into_iter().map(Item::Filter))];
                    vec![self.negation(&outer, |lowering| {
                        let values = lowering.path(this.clone().into(), &path, value.into())?;
                        Ok(cross(values, &wrong))
                    })?]
                },
                "class" => self.under_negation(|lowering| {
                    let instance = lowering.working("instance");
                    let node = lowering.fresh();
                    let known = triple(instance.clone(), instance.clone(), node.clone());
                    let members = lowering.instances(node, &parameter)?;
                    lowering.derive(&known, members)?;
                    let member = |value: Variable| {
                        item([Item::Triple(triple(
                            instance.clone(),
                            instance.clone(),
                            value,
                        ))])
                    };
                    lowering.none_outside(&path, |_, value| Ok(vec![member(value)]))
                })?,
                "equals" => {
                    let Term::NamedNode(other) = parameter else {
                        return Err("sh:equals without an IRI".into());
                    };
                    let direct = PropertyPathExpression::from(other);
                    let missing = self.none_outside(&path, |lowering, value| {
                        lowering.path(
                            Variable::new_unchecked("this").into(),
                            &direct,
                            value.into(),
                        )
                    })?;
                    let extra = self.none_outside(&direct, |lowering, value| {
                        lowering.path(Variable::new_unchecked("this").into(), &path, value.into())
                    })?;
                    cross(missing, &extra)
                },
                _ => return Err(format!("sh:{name} in a condition")),
            };
            branches = cross(branches, &check);
        }
        Ok(branches)
    }

    /// Holds when every value of `path` is also given by `allowed`.
    fn none_outside(
        &mut self,
        path: &PropertyPathExpression,
        allowed: impl FnOnce(&mut Self, Variable) -> Result<Branches>,
    ) -> Result<Branches> {
        let this = Variable::new_unchecked("this");
        let value = self.fresh();
        let outside = self.working("outside");
        let head = triple(this.clone(), outside.clone(), value.clone());
        let bound = BTreeSet::from([this.clone(), value.clone()]);
        self.under_negation(|lowering| {
            let values = lowering.path(this.clone().into(), path, value.clone().into())?;
            let not = lowering.negation(&bound, |lowering| allowed(lowering, value))?;
            lowering.derive(&head, cross(values, &[not]))
        })?;
        let any = self.fresh();
        let found = item([Item::Triple(triple(this.clone(), outside, any))]);
        Ok(vec![
            self.negation(&BTreeSet::from([this]), |_| Ok(vec![found]))?,
        ])
    }

    fn at_least(&mut self, path: &PropertyPathExpression, least: usize) -> Result<Branches> {
        let mut branches = vec![Branch::default()];
        let mut values: Vec<Variable> = Vec::new();
        for _ in 0..least {
            let value = self.fresh();
            let this = Variable::new_unchecked("this");
            let next = self.path(this.into(), path, value.clone().into())?;
            let apart = values.iter().map(|other| {
                let same = Expression::FunctionCall(
                    op::SAME_TERM,
                    vec![other.clone().into(), value.clone().into()],
                );
                Item::Filter(Expression::FunctionCall(op::LOGICAL_NOT, vec![same]))
            });
            branches = cross(cross(branches, &next), &[item(apart)]);
            values.push(value);
        }
        Ok(branches)
    }
}

fn flag(shapes: &Shapes<'_>, shape: &NamedOrBlankNode) -> Result<bool> {
    shapes
        .flag(shape, "deactivated")
        .map_err(|error| error.to_string())
}

fn parameters(shapes: &Shapes<'_>, shape: &NamedOrBlankNode) -> Vec<(String, Term)> {
    let mut found: Vec<_> = shapes
        .0
        .triples_for_subject(shape)
        .filter_map(|triple| {
            let name = triple.predicate.as_str().strip_prefix(SH)?;
            (!DESCRIPTIVE.contains(&name)).then(|| (name.to_owned(), triple.object))
        })
        .collect();
    found.sort_by_cached_key(|(name, value)| (name.clone(), value.to_string()));
    found
}

fn count(value: &Term) -> Result<usize> {
    match value {
        Term::Literal(literal) => literal.value().parse().ok(),
        _ => None,
    }
    .filter(|count| *count <= MAX_COUNT)
    .ok_or_else(|| format!("a count above {MAX_COUNT}, or one that is not a number"))
}

fn call(function: NamedNode, value: &Variable) -> Expression {
    Expression::FunctionCall(function, vec![value.clone().into()])
}

fn other_datatype(
    shapes: &Shapes<'_>,
    value: &Variable,
    allowed: &Term,
) -> Result<Vec<Expression>> {
    let allowed = match allowed {
        Term::NamedNode(_) => vec![allowed.clone()],
        list => shapes.list(list).ok_or("a malformed datatype list")?,
    };
    allowed
        .into_iter()
        .map(|datatype| {
            let Term::NamedNode(datatype) = datatype else {
                return Err("sh:datatype without an IRI".into());
            };
            let test = NamedNode::new_unchecked(format!("{WORKING}datatype"));
            Ok(Expression::FunctionCall(
                op::LOGICAL_NOT,
                vec![Expression::FunctionCall(
                    test,
                    vec![value.clone().into(), datatype.into()],
                )],
            ))
        })
        .collect()
}

fn other_kind(value: &Variable, kind: &Term) -> Result<Vec<Expression>> {
    let Term::NamedNode(kind) = kind else {
        return Err("sh:nodeKind without an IRI".into());
    };
    let allowed = match kind.as_str().strip_prefix(SH) {
        Some("IRI") => vec![op::IS_IRI],
        Some("BlankNode") => vec![op::IS_BLANK],
        Some("Literal") => vec![op::IS_LITERAL],
        Some("BlankNodeOrIRI") => vec![op::IS_BLANK, op::IS_IRI],
        Some("BlankNodeOrLiteral") => vec![op::IS_BLANK, op::IS_LITERAL],
        Some("IRIOrLiteral") => vec![op::IS_IRI, op::IS_LITERAL],
        _ => return Err(format!("sh:nodeKind {kind}")),
    };
    Ok(allowed
        .into_iter()
        .map(|kind| Expression::FunctionCall(op::LOGICAL_NOT, vec![call(kind, value)]))
        .collect())
}

pub(super) fn property_path(shapes: &Shapes<'_>, path: &Term) -> Result<PropertyPathExpression> {
    use PropertyPathExpression::*;
    let node = match path {
        Term::NamedNode(name) => return Ok(name.clone().into()),
        Term::BlankNode(node) => NamedOrBlankNode::from(node.clone()),
        _ => return Err("a malformed property path".into()),
    };
    let chain = |list: &Term,
                 join: fn(
        Box<PropertyPathExpression>,
        Box<PropertyPathExpression>,
    ) -> PropertyPathExpression| {
        let steps = shapes.list(list).ok_or("a malformed property path list")?;
        let steps = steps
            .iter()
            .map(|step| property_path(shapes, step))
            .collect::<Result<Vec<_>>>()?;
        steps
            .into_iter()
            .reduce(|left, right| join(Box::new(left), Box::new(right)))
            .ok_or_else(|| "an empty property path".to_owned())
    };
    if let Some(list) = shapes.objects(&node, &sh("alternativePath")).first() {
        return chain(list, Alt);
    }
    for (name, wrap) in [
        ("inversePath", Inv as fn(Box<PropertyPathExpression>) -> _),
        ("zeroOrMorePath", ZeroOrMorePath),
        ("oneOrMorePath", OneOrMorePath),
        ("zeroOrOnePath", ZeroOrOnePath),
    ] {
        if let Some(inner) = shapes.objects(&node, &sh(name)).first() {
            return Ok(wrap(Box::new(property_path(shapes, inner)?)));
        }
    }
    chain(path, Seq)
}
