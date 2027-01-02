//! Shapes that extend others. The fork's own tests compare rudof's engine with the definition of `EXTENDS`, and here
//! the check is compared with that engine alone, which it also asks itself where a predicate is in several shapes.

use std::collections::BTreeSet;
use std::sync::Arc;

use mere::dataset::IndexedRead;
use mere::query::Bounds;
use mere_shapes::{IndexedGraph, Watch};
use oxrdf::Term;
use proptest::collection::{btree_set, vec};
use proptest::prelude::*;
use rudof_rdf::rdf_core::term::Object;
use shex_ast::Node;
use shex_ast::ir::shape_label;
use shex_validation::{Engine, ValidatorConfig};

use super::definition::{Expression, NODES, Name, Part, Shape};
use super::random::{
    PREDICATES, all_pairs, config, data, dataset, finding, label, of_part, of_value, shape, term,
    value,
};
use super::{read, schema};
use crate::{CompiledSchema, GraphSelector, ShapeLabel, ValidationOptions};

#[derive(Clone, Debug)]
struct Declaration {
    is_abstract: bool,
    first: Extending,
    more: Option<More>,
}

#[derive(Clone, Debug)]
struct Extending {
    extends: BTreeSet<usize>,
    shape: Shape,
}

#[derive(Clone, Debug)]
enum More {
    Usual(Expression),
    Extending(Extending),
}

impl Extending {
    fn text(&self) -> String {
        let extends: String = self
            .extends
            .iter()
            .map(|it| format!("EXTENDS @<S{it}> "))
            .collect();
        extends + &self.shape.text("")
    }
}

fn text(schema: &[Declaration]) -> String {
    let one = |(at, it): (usize, &Declaration)| {
        let start = if it.is_abstract { "ABSTRACT " } else { "" };
        let more = match &it.more {
            Some(More::Usual(more)) => format!(" AND {more}"),
            Some(More::Extending(more)) => format!(" AND ( {} )", more.text()),
            None => String::new(),
        };
        format!("{start}<S{at}> {}{more}\n", it.first.text())
    };
    schema.iter().enumerate().map(one).collect()
}

fn extending(shapes: usize) -> impl Strategy<Value = Extending> {
    let extends = btree_set(0..shapes, 0..3);
    (extends, shape(shapes, 1)).prop_map(|(extends, shape)| Extending { extends, shape })
}

/// Gives all arcs the same predicate.
fn only(predicate: char, part: &mut Part) {
    match part {
        Part::Arc { predicate: it, .. } => *it = predicate,
        Part::Group { parts, .. } => parts.iter_mut().for_each(|it| only(predicate, it)),
        Part::Included(_) => {},
    }
}

/// Declarations that only extend those before them.
fn declarations() -> impl Strategy<Value = Vec<Declaration>> {
    let some = (2..5_usize).prop_flat_map(|shapes| {
        let more = prop_oneof![
            4 => value(shapes, 2).prop_map(More::Usual),
            1 => extending(shapes).prop_map(More::Extending),
        ];
        let more = prop::option::weighted(0.4, more);
        let one = (prop::bool::weighted(0.25), extending(shapes), more);
        vec(
            one.prop_map(|(is_abstract, first, more)| Declaration {
                is_abstract,
                first,
                more,
            }),
            shapes,
        )
    });
    (some, any::<bool>()).prop_map(|(mut all, distinct)| {
        let nothing = BTreeSet::new();
        for (at, declaration) in all.iter_mut().enumerate() {
            if let Some(part) = &mut declaration.first.shape.part
                && distinct
            {
                only(PREDICATES[at % PREDICATES.len()], part);
            }
            let repair = |it: &mut Extending| {
                it.extends.retain(|it| *it < at);
                it.shape
                    .part
                    .iter_mut()
                    .for_each(|it| of_part(it, &nothing));
            };
            repair(&mut declaration.first);
            match &mut declaration.more {
                Some(More::Usual(more)) => of_value(more, &nothing),
                Some(More::Extending(more)) => repair(more),
                None => {},
            }
        }
        all
    })
}

/// rudof's engine without help. What it finds out for one question it still knows for the next ones.
pub(super) struct Alone<'a> {
    schema: &'a CompiledSchema,
    graph: IndexedGraph,
    engine: Engine,
}

impl<'a> Alone<'a> {
    pub(super) fn new(schema: &'a CompiledSchema, read: &IndexedRead) -> Self {
        let watch = Arc::new(Watch::new(Bounds::default()));
        let graph = IndexedGraph::new(read.clone(), &GraphSelector::Default, None, watch);
        let engine = Engine::new(&ValidatorConfig::new());
        Self {
            schema,
            graph,
            engine,
        }
    }

    /// Whether a node conforms, if that does not take too many steps.
    pub(super) fn conforms(&mut self, node: Term, shape: &ShapeLabel) -> Option<bool> {
        let ir = &self.schema.ir;
        let shape = ir.find_shape_label_idx(&shape_label::ShapeLabel::from(shape));
        let node = Node::from(Object::try_from(node).unwrap());
        self.engine.set_max_steps(self.engine.steps() + 20_000);
        let result = self.engine.check(&node, shape.unwrap(), ir, &self.graph);
        result.ok().map(|it| it.is_right())
    }
}

#[test]
fn inverse_extra_agrees_with_the_engine() {
    let incoming = [(0, 'p', 0), (1, 'p', 0)];
    for (text, triples, expected) in [
        ("<S0> { ^<p> LITERAL ? }", &incoming[..1], false),
        ("<S0> EXTRA <q> { ^<p> LITERAL ? }", &incoming[..1], false),
        ("<S0> EXTRA <p> { ^<p> IRI ? }", &incoming[..], false),
        ("<S0> EXTRA <p> { ^<p> LITERAL }", &incoming[..1], false),
        (
            "<S0> EXTRA <p> { ( ^<p> LITERAL {0,1} ) }",
            &incoming[..1],
            true,
        ),
        ("<S0> EXTRA <p> { ^<p> [ <x> ] }", &incoming[..], true),
        (
            "<S0> EXTRA <p> { <p> LITERAL ? ; ^<p> IRI }",
            &incoming[..1],
            true,
        ),
        (
            "<S0> EXTENDS @<T> EXTRA <p> { } <T> { ^<p> LITERAL ? }",
            &incoming[..1],
            true,
        ),
    ] {
        let schema = schema(text).unwrap();
        let read = read(dataset(triples));
        let options = ValidationOptions::default();
        let report = schema
            .validate(
                read.clone(),
                GraphSelector::Default,
                &all_pairs(1),
                &options,
            )
            .unwrap();
        let mut engine = Alone::new(&schema, &read);
        let conforms = engine.conforms(term(0), &label(0)).unwrap();
        assert_eq!(conforms, expected, "{text}");
        assert_eq!(finding(&report, 0, &label(0)).is_none(), expected, "{text}");
    }
}

proptest! {
    #![proptest_config(config(512))]

    #[test]
    fn answers_as_rudof_alone(declarations in declarations(), triples in data()) {
        let text = text(&declarations);
        // The fork accepts more schemas.
        let Ok(schema) = schema(&text) else {
            return Ok(());
        };
        let read = read(dataset(&triples));
        let map = all_pairs(declarations.len());
        let options = ValidationOptions::default();
        let report = schema
            .validate(read.clone(), GraphSelector::Default, &map, &options)
            .unwrap();
        let mut alone = Alone::new(&schema, &read);
        for (shape, node) in (0..declarations.len()).flat_map(|it| (0..NODES).map(move |node| (it, node))) {
            let label = label(shape);
            let finding = finding(&report, node, &label);
            if let Some(conforms) = alone.conforms(term(node), &label) {
                prop_assert_eq!(
                    finding.is_none(), conforms,
                    "{} {}\n{}\n{:?}\n{:?}", Name(node), label, text, triples, finding
                );
            }
            prop_assert!(finding.is_none_or(|it| !it.reasons.is_empty()), "{}\n{:?}", text, finding);
        }
    }
}
