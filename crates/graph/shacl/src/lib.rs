use std::sync::Arc;

use mere::dataset::{IndexedDataset, IndexedRead, View};
use mere::query::{Bounds, CancellationToken, Ended, QueryLimits};
use oxrdf::{Dataset, Graph, NamedNode, NamedOrBlankNode};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::BuildRDF;
use rudof_rdf::rdf_impl::OxigraphInMemory;
use shacl::ir::IRSchema;
use shacl::rdf::ShaclParser;
use shacl::types::Severity;
use shacl::validator::ConformanceDisallows;
use shacl::validator::EditionRules;
pub use shacl::validator::ShaclEdition as Edition;
use shacl::validator::report::ValidationReport as FullReport;

mod finding;
pub use finding::{Finding, PropertyPath};
mod quick;
mod read;
mod run;
mod shape_pack;
pub use shape_pack::{
    PackedShape, RuleShapeProfile, ShapeLoadError, ShapeProfile, ShapeSetError,
    canonical_shape_nquads, load_local_shape_pack, load_shape_profile,
};
mod watch;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GraphSelector {
    Default,
    Named(NamedOrBlankNode),
    Union,
}

#[derive(Clone, Default)]
pub struct ValidationOptions {
    /// The edition to follow where SHACL 1.0 and 1.2 disagree. The default is 1.2.
    pub edition: Edition,
    /// The severities that keep data from conforming, if not those of the edition.
    pub conformance_disallows: Option<Vec<NamedNode>>,
    /// The rows are findings. The report itself is not counted as memory.
    pub limits: QueryLimits,
    pub cancellation: Option<CancellationToken>,
    /// Whether to give the report as RDF too. That takes several times as much memory as the findings.
    pub as_rdf: bool,
}

#[derive(Debug, Clone)]
pub struct ValidationReport {
    /// The report as RDF, if the options ask for it and if it is complete.
    pub dataset: Option<Dataset>,
    /// Never for a report that is not complete.
    pub conforms: bool,
    /// Sorted, unless the time, the memory or a cancellation ended the validation. Where `sh:property` alone leads a
    /// shape back to itself, how often a finding is repeated can differ from run to run.
    pub findings: Vec<Finding>,
    pub ended: Ended,
}

#[derive(Debug)]
pub struct ValidationError(String);

impl std::fmt::Display for ValidationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for ValidationError {}

fn validation_error(error: impl std::fmt::Display) -> ValidationError {
    ValidationError(error.to_string())
}

/// Shapes that are ready to check data with, as often as needed.
#[derive(Debug)]
pub struct CompiledShapes {
    schema: IRSchema,
    graph: Arc<Graph>,
}

impl CompiledShapes {
    pub fn new(shapes: &Graph) -> Result<Self, ValidationError> {
        let mut store = OxigraphInMemory::empty();
        for triple in shapes {
            store
                .add_triple(
                    triple.subject.into_owned(),
                    triple.predicate.into_owned(),
                    triple.object.into_owned(),
                )
                .map_err(validation_error)?;
        }
        let shapes_graph = ShaclParser::new(store).parse().map_err(validation_error)?;
        Ok(Self {
            schema: shapes_graph.try_into().map_err(validation_error)?,
            graph: Arc::new(shapes.clone()),
        })
    }

    pub fn validate(
        &self,
        data: IndexedRead,
        selector: GraphSelector,
        options: &ValidationOptions,
    ) -> Result<ValidationReport, ValidationError> {
        self.validate_by(data, selector, options, true)
    }

    /// Without the quick check, rudof looks at every node. The report is the same.
    fn validate_by(
        &self,
        data: IndexedRead,
        selector: GraphSelector,
        options: &ValidationOptions,
        quick: bool,
    ) -> Result<ValidationReport, ValidationError> {
        let run = self.run(data, selector, options, quick);
        let (found, ended) = run.go()?;
        let complete = ended == Ended::Complete;
        let conforms = complete && !found.disallowed;
        let mut dataset = None;
        if complete && options.as_rdf {
            let report = FullReport::new()
                .with_conforms(conforms)
                .with_conformance_disallows(run.rules.disallows.reported())
                .with_prefixmap(self.schema.prefix_map().clone())
                .with_results(found.results);
            let mut rdf = OxigraphInMemory::empty();
            report.to_rdf(&mut rdf).map_err(validation_error)?;
            dataset = Some(rdf.quads().collect());
        }
        Ok(ValidationReport {
            dataset,
            conforms,
            findings: found.findings,
            ended,
        })
    }

    fn run(
        &self,
        data: IndexedRead,
        selector: GraphSelector,
        options: &ValidationOptions,
        quick: bool,
    ) -> run::Run<'_> {
        let severity = |iri: &NamedNode| Severity::from(&IriS::from(iri.clone()));
        let disallows = match &options.conformance_disallows {
            Some(severities) => {
                let severities: Vec<_> = severities.iter().map(severity).collect();
                severities.into()
            },
            None => ConformanceDisallows::of_edition(options.edition),
        };
        let bounds = Bounds {
            limits: options.limits,
            cancellation: options.cancellation.clone(),
        };
        run::Run {
            schema: &self.schema,
            data: quick::Data::new(data, &selector),
            selector,
            queried: (options.edition == Edition::V1_0).then(|| self.graph.clone()),
            rules: EditionRules {
                edition: options.edition,
                disallows,
            },
            watch: Arc::new(watch::Watch::new(bounds)),
            most: options.limits.rows.unwrap_or(usize::MAX),
            keep: options.as_rdf,
            quick,
        }
    }
}

pub fn validate(
    dataset: impl Into<Arc<IndexedDataset>>,
    view: View,
    selector: GraphSelector,
    shapes: &Graph,
) -> Result<ValidationReport, ValidationError> {
    validate_read(IndexedRead::asserted(dataset, view), selector, shapes)
}

pub fn validate_read(
    data: IndexedRead,
    selector: GraphSelector,
    shapes: &Graph,
) -> Result<ValidationReport, ValidationError> {
    validate_with(data, selector, shapes, &ValidationOptions::default())
}

pub fn validate_with(
    data: IndexedRead,
    selector: GraphSelector,
    shapes: &Graph,
    options: &ValidationOptions,
) -> Result<ValidationReport, ValidationError> {
    CompiledShapes::new(shapes)?.validate(data, selector, options)
}

#[cfg(test)]
mod tests;
