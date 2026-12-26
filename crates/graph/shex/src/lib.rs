//! Checks data in Mere's packed index against ShEx schemas.
//!
//! The numbers of the index say fast whether a node conforms. rudof's own engine only looks at shapes that run semantic
//! actions, and at those that extend others if the same predicate is in several of them. It asks the fast check about
//! all that these refer to.

use mere::dataset::IndexedRead;
use mere::query::{CancellationToken, QueryLimits};
use oxrdf::Literal;
use rudof_rdf::rdf_core::term::literal::ConcreteLiteral;

pub use mere_shapes::GraphSelector;
/// How the names of semantic actions are given.
pub use rudof_iri::IriS;

mod check;
mod forbidden;
mod map;
mod report;
mod run;
mod schema;
#[cfg(test)]
mod tests;

pub use map::{Nodes, ShapeLabel, ShapeMap};
pub use report::{Finding, Property, Reason, ValidationReport};
pub use schema::{
    CompiledSchema, Parts, Schema, SchemaError, SchemaFormat, SemanticActionContext,
    SemanticActionError, SemanticActionExtension,
};

#[derive(Clone)]
pub struct ValidationOptions {
    /// The rows are findings. The report itself is not counted as memory.
    pub limits: QueryLimits,
    pub cancellation: Option<CancellationToken>,
    /// How many reasons a finding gives at most.
    pub reasons: usize,
}

impl Default for ValidationOptions {
    fn default() -> Self {
        Self {
            limits: QueryLimits::default(),
            cancellation: None,
            reasons: 8,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidationError(String);

impl std::fmt::Display for ValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ValidationError {}

fn validation_error(error: impl std::fmt::Display) -> ValidationError {
    ValidationError(error.to_string())
}

impl CompiledSchema {
    /// Checks each node of the map against its shape.
    ///
    /// # Errors
    ///
    /// If the schema does not have a shape of the map, or if rudof cannot read something in the data.
    pub fn validate(
        &self,
        data: IndexedRead,
        selector: GraphSelector,
        map: &ShapeMap,
        options: &ValidationOptions,
    ) -> Result<ValidationReport, ValidationError> {
        run::Run::new(self, data, selector, options).go(map)
    }
}

/// A literal of a schema or a map, with its language in lower case as in all data that Mere has read.
fn literal(literal: ConcreteLiteral) -> Literal {
    let literal = Literal::from(literal);
    let Some(language) = literal.language().map(str::to_lowercase) else {
        return literal;
    };
    let text = literal.value();
    match literal.direction() {
        Some(direction) => {
            Literal::new_directional_language_tagged_literal_unchecked(text, language, direction)
        },
        None => Literal::new_language_tagged_literal_unchecked(text, language),
    }
}
