use std::sync::Arc;

use mere::dataset::{IndexedDataset, IndexedRead, View};
use oxrdf::NamedNode;

use crate::{
    CompiledSchema, GraphSelector, Parts, Schema, SchemaError, SchemaFormat, ValidationOptions,
    ValidationReport,
};

mod acting;
mod altered;
mod definition;
mod extending;
mod given;
mod random;
mod reasons;
mod running;
mod suite;
mod values;

pub(crate) const BASE: &str = "http://a.example/";

fn address() -> NamedNode {
    NamedNode::new_unchecked(BASE)
}

fn name(relative: &str) -> NamedNode {
    NamedNode::new_unchecked(format!("{BASE}{relative}"))
}

pub(crate) fn schema(text: &str) -> Result<CompiledSchema, SchemaError> {
    let schema = Schema::parse(text, SchemaFormat::ShExC, address())?;
    CompiledSchema::new(&schema, Parts::default())
}

pub(crate) fn read(dataset: IndexedDataset) -> IndexedRead {
    IndexedRead::asserted(Arc::new(dataset), View::Live)
}

fn report(schema: &CompiledSchema, turtle: &str, map: &str) -> ValidationReport {
    let data = read(mere::parse_turtle(turtle, Some(BASE)).unwrap());
    let map = schema.shape_map(map, &[], Some(&address())).unwrap();
    let options = ValidationOptions::default();
    let report = schema.validate(data, GraphSelector::Default, &map, &options);
    report.unwrap()
}

/// The nodes of a map that do not conform, each with its shape.
pub(crate) fn failing(schema: &CompiledSchema, turtle: &str, map: &str) -> Vec<String> {
    let findings = report(schema, turtle, map).findings.into_iter();
    let text = |it: crate::Finding| format!("{} {}", it.node, it.shape);
    findings.map(text).collect()
}
