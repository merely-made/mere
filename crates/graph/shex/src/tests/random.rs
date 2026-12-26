//! Generated schemas and data, checked by the definition too.

use std::collections::BTreeSet;
use std::env;

use mere::dataset::IndexedDataset;
use oxrdf::{GraphName, Literal, NamedNode, Quad, Term};
use proptest::collection::{btree_set, vec};
use proptest::prelude::*;
use proptest::sample::select;

use super::definition::{
    Definition, Expression, IRIS, NODES, Name, Node, Part, Shape, Times, Triple, part_of, text,
};
use super::{BASE, read, schema};
use crate::{
    Finding, GraphSelector, Nodes, ShapeLabel, ShapeMap, ValidationOptions, ValidationReport,
};

pub(super) const PREDICATES: [char; 3] = ['p', 'q', 'r'];

/// `PROPTEST_CASES` asks for more, or for fewer.
pub(super) fn config(usual: u32) -> ProptestConfig {
    let cases = env::var("PROPTEST_CASES").ok();
    ProptestConfig {
        cases: cases.and_then(|it| it.parse().ok()).unwrap_or(usual),
        failure_persistence: None,
        ..ProptestConfig::default()
    }
}

fn times() -> impl Strategy<Value = Times> {
    let others = vec![
        (0, Some(1)),
        (0, None),
        (1, None),
        (0, Some(2)),
        (2, Some(3)),
        (2, None),
        (0, Some(0)),
    ];
    prop_oneof![1 => Just((1, Some(1))), 1 => select(others)]
}

fn not(expression: Expression) -> Expression {
    Expression::Not(Box::new(expression))
}

pub(super) fn value(shapes: usize, depth: usize) -> BoxedStrategy<Expression> {
    let nodes = btree_set(0..NODES, 1..4);
    let simple = prop_oneof![
        3 => Just(Expression::Any),
        1 => any::<bool>().prop_map(Expression::IsIri),
        3 => nodes.prop_map(Expression::One),
        6 => (0..shapes).prop_map(Expression::Has),
    ];
    if depth == 0 {
        return simple.boxed();
    }
    let below = || value(shapes, depth - 1);
    prop_oneof![
        6 => simple,
        1 => below().prop_map(not),
        // Shapes that lead back to themselves can only be below an even number of `NOT`s.
        1 => vec(below().prop_map(not), 1..3).prop_map(|it| not(Expression::Or(it))),
        1 => vec(below(), 2..4).prop_map(Expression::And),
        1 => vec(below(), 2..4).prop_map(Expression::Or),
        2 => shape(shapes, depth - 1).prop_map(|it| Expression::Shape(Box::new(it))),
    ]
    .boxed()
}

fn part(shapes: usize, depth: usize, levels: usize) -> BoxedStrategy<Part> {
    let arc = (
        prop::bool::weighted(0.25),
        select(&PREDICATES[..]),
        value(shapes, depth),
        times(),
    );
    let arc = arc.prop_map(|(inverse, predicate, value, times)| Part::Arc {
        inverse,
        predicate,
        value,
        times,
    });
    if levels == 0 {
        return prop_oneof![6 => arc, 1 => (0..shapes).prop_map(Part::Included)].boxed();
    }
    let parts = vec(part(shapes, depth, levels - 1), 1..4);
    let group = (any::<bool>(), parts, times());
    let group = group.prop_map(|(all, parts, times)| Part::Group { all, parts, times });
    prop_oneof![2 => arc, 3 => group].boxed()
}

pub(super) fn shape(shapes: usize, depth: usize) -> BoxedStrategy<Shape> {
    let extra = btree_set(select(&PREDICATES[..]), 0..2);
    let part = prop::option::weighted(0.95, part(shapes, depth, 2));
    (prop::bool::weighted(0.2), extra, part)
        .prop_map(|(closed, extra, part)| Shape {
            closed,
            extra,
            part,
        })
        .boxed()
}

/// Only leaves the parts that can be included.
pub(super) fn of_part(part: &mut Part, can: &BTreeSet<usize>) {
    match part {
        Part::Arc { value, .. } => of_value(value, can),
        Part::Group { parts, times, .. } => {
            parts.iter_mut().for_each(|it| of_part(it, can));
            if parts.len() == 1 && parts[0].only_includes() {
                *times = (1, Some(1));
            }
        },
        Part::Included(shape) if can.contains(shape) => {},
        Part::Included(_) => {
            *part = Part::Arc {
                inverse: false,
                predicate: PREDICATES[0],
                value: Expression::Any,
                times: (0, None),
            };
        },
    }
}

pub(super) fn of_value(value: &mut Expression, can: &BTreeSet<usize>) {
    match value {
        Expression::Not(inner) => of_value(inner, can),
        Expression::And(inner) | Expression::Or(inner) => {
            inner.iter_mut().for_each(|it| of_value(it, can));
        },
        Expression::Shape(shape) => shape.part.iter_mut().for_each(|it| of_part(it, can)),
        Expression::Any | Expression::IsIri(_) | Expression::One(_) | Expression::Has(_) => {},
    }
}

pub(super) fn schemas() -> impl Strategy<Value = Vec<Expression>> {
    (1..5_usize)
        .prop_flat_map(|shapes| {
            let top = prop_oneof![
                4 => shape(shapes, 1).prop_map(|it| Expression::Shape(Box::new(it))),
                1 => value(shapes, 2),
            ];
            vec(top, shapes)
        })
        .prop_map(|mut schema| {
            let mut can = BTreeSet::new();
            for at in 0..schema.len() {
                of_value(&mut schema[at], &can);
                if part_of(&schema, at).is_some() {
                    can.insert(at);
                }
            }
            schema
        })
}

pub(super) fn data() -> impl Strategy<Value = Vec<Triple>> {
    let triple = (0..IRIS, select(&PREDICATES[..]), 0..NODES);
    btree_set(triple, 0..8).prop_map(|it| it.into_iter().collect())
}

pub(super) fn term(node: Node) -> Term {
    let name = Name(node).to_string();
    match name.strip_prefix('<') {
        Some(name) => {
            NamedNode::new_unchecked(format!("{BASE}{}", name.trim_end_matches('>'))).into()
        },
        None => Literal::new_typed_literal(name, oxrdf::vocab::xsd::INTEGER.into_owned()).into(),
    }
}

pub(super) fn dataset(triples: &[Triple]) -> IndexedDataset {
    let quad = |&(subject, predicate, object): &Triple| {
        let Term::NamedNode(subject) = term(subject) else {
            unreachable!("numbers are no subjects");
        };
        let predicate = NamedNode::new_unchecked(format!("{BASE}{predicate}"));
        let quad = Quad::new(subject, predicate, term(object), GraphName::DefaultGraph);
        (quad, true)
    };
    IndexedDataset::from_quads(triples.iter().map(quad))
}

pub(super) fn label(shape: usize) -> ShapeLabel {
    ShapeLabel::Named(NamedNode::new_unchecked(format!("{BASE}S{shape}")).into())
}

/// Every node with every shape that has a label.
pub(super) fn all_pairs(shapes: usize) -> ShapeMap {
    let of_shape = |shape| (0..NODES).map(move |node| (Nodes::Node(term(node)), label(shape)));
    ShapeMap((0..shapes).flat_map(of_shape).collect())
}

pub(super) fn finding<'a>(
    report: &'a ValidationReport,
    node: Node,
    shape: &ShapeLabel,
) -> Option<&'a Finding> {
    let node = term(node);
    let mut findings = report.findings.iter();
    findings.find(|it| it.node == node && it.shape == *shape)
}

/// Compares the check with the definition.
fn agrees(expressions: &[Expression], triples: &[Triple]) -> Result<(), TestCaseError> {
    let text = text(expressions);
    let definition = Definition::new(expressions);
    let compiled = schema(&text);
    let refused = compiled.as_ref().err().map(ToString::to_string);
    prop_assert_eq!(
        definition.is_none(),
        refused.is_some(),
        "{}\n{:?}",
        text,
        refused
    );
    let (Some(definition), Ok(compiled)) = (definition, compiled) else {
        return Ok(());
    };

    let expected = definition.check(triples);
    let map = all_pairs(expressions.len());
    let options = ValidationOptions::default();
    let report = compiled.validate(
        read(dataset(triples)),
        GraphSelector::Default,
        &map,
        &options,
    );
    let report = report.unwrap();
    prop_assert_eq!(report.checked, map.0.len());
    for (shape, expected) in expected.iter().enumerate() {
        for node in 0..NODES {
            let label = label(shape);
            let finding = finding(&report, node, &label);
            prop_assert_eq!(
                finding.is_none(),
                expected[usize::from(node)],
                "{} {}\n{}\n{:?}\n{:?}",
                Name(node),
                label,
                text,
                triples,
                finding
            );
            prop_assert!(finding.is_none_or(|it| !it.reasons.is_empty()));
        }
    }
    prop_assert_eq!(report.conforms, report.findings.is_empty());
    Ok(())
}

proptest! {
    #![proptest_config(config(512))]

    #[test]
    fn answers_as_the_definition(expressions in schemas(), triples in data()) {
        agrees(&expressions, &triples)?;
    }

    /// The first shape leads into the circle of the other two at the one that is below a `NOT`.
    #[test]
    fn a_circle_can_begin_below_a_not(triples in data()) {
        let shape = |predicate, value, times| {
            let part = Some(Part::Arc { inverse: false, predicate, value, times });
            Expression::Shape(Box::new(Shape { closed: false, extra: BTreeSet::new(), part }))
        };
        let expressions = [
            shape('q', Expression::Has(1), (0, None)),
            not(Expression::Has(2)),
            shape('p', not(Expression::Has(1)), (1, None)),
        ];
        agrees(&expressions, &triples)?;
    }
}
