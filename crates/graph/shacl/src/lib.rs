use std::sync::Arc;

use mere::dataset::{IndexedDataset, IndexedRead, View};
use mere::query::{Bounds, CancellationToken, Ended, QueryLimits};
pub use mere_shapes::GraphSelector;
use mere_shapes::{Ticks, Watch};
use oxrdf::{Dataset, Graph, NamedNode};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::BuildRDF;
use rudof_rdf::rdf_core::vocabs::ShaclVocab;
use rudof_rdf::rdf_impl::OxigraphInMemory;
use shacl::ir::IRSchema;
use shacl::rdf::ShaclParser;
use shacl::types::Severity;
use shacl::validator::ConformanceDisallows;
use shacl::validator::EditionRules;
pub use shacl::validator::ShaclEdition as Edition;
use shacl::validator::report::{ValidationReport as FullReport, ValidationResult};

mod finding;
pub use finding::{Finding, PropertyPath};
mod quick;
mod run;
mod shape_pack;
pub use shape_pack::{
    PackedShape, RuleShapeProfile, ShapeLoadError, ShapeProfile, ShapeSetError,
    canonical_shape_nquads, load_local_shape_pack, load_shape_profile,
};

/// Positive recursive references. Cycles through negation are rejected at compilation.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Recursion {
    /// Require independent support before a circular claim can hold.
    #[default]
    Least,
    /// Accept a self-consistent circle unless some constraint disproves it.
    Greatest,
}

#[derive(Clone, Default)]
pub struct ValidationOptions {
    pub recursion: Recursion,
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
    pub recursion: Recursion,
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

/// `report` with these results as RDF, unless it is over before all of them are written.
fn as_rdf(
    report: &FullReport,
    results: &[ValidationResult],
    watch: &Watch,
) -> Result<Option<Dataset>, ValidationError> {
    let mut rdf = OxigraphInMemory::empty();
    report.to_rdf(&mut rdf).map_err(validation_error)?;
    let mut dataset: Dataset = rdf.quads().collect();
    let Some(node) = rdf.quads().next().map(|quad| quad.subject) else {
        return Ok(None);
    };
    let mut ticks = Ticks::new(watch);
    for result in results {
        if !ticks.tick() {
            return Ok(None);
        }
        // Nobody waits for the end of a small graph after a stop.
        let mut rdf = OxigraphInMemory::empty();
        let of_result = rdf.add_bnode().map_err(validation_error)?;
        rdf.add_triple(node.clone(), ShaclVocab::sh_result(), of_result.clone())
            .map_err(validation_error)?;
        result
            .to_rdf(&mut rdf, of_result.into())
            .map_err(validation_error)?;
        dataset.extend(rdf.quads());
    }
    Ok(Some(dataset))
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
        let (found, mut ended) = run.go()?;
        let mut dataset = None;
        if ended == Ended::Complete && options.as_rdf {
            let report = FullReport::new()
                .with_conforms(!found.disallowed)
                .with_conformance_disallows(run.rules.disallows.reported());
            dataset = as_rdf(&report, &found.results, &run.watch)?;
            if dataset.is_none() {
                ended = run.watch.ended().unwrap_or(ended);
            }
        }
        Ok(ValidationReport {
            recursion: options.recursion,
            dataset,
            conforms: ended == Ended::Complete && !found.disallowed,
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
            recursion: options.recursion,
            schema: &self.schema,
            data: quick::Data::new(data, &selector),
            selector,
            queried: (options.edition == Edition::V1_0).then(|| self.graph.clone()),
            rules: EditionRules {
                edition: options.edition,
                disallows,
            },
            watch: Arc::new(Watch::new(bounds)),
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
