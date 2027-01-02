//! The parts in which a dataset is checked, and what rudof finds in them.

use std::sync::Arc;

use mere::dataset::TermId;
use mere::query::{Ended, Limit};
use mere_shapes::{IndexedGraph, Ticks, Watch, parts, sort};
use oxrdf::{Graph, Term};
use shacl::error::ValidationError as Failure;
use shacl::ir::{IRSchema, IRShape};
use shacl::validator::EditionRules;
use shacl::validator::engine::{Engine, NativeEngine, Retention, Validate};
use shacl::validator::nodes::FocusNodes;
use shacl::validator::report::ValidationResult;

use crate::quick::{Data, Quick, Targets, Worker};
use crate::{Finding, GraphSelector, ValidationError, validation_error};

/// The focus nodes of a part.
const PART: usize = 1 << 10;
/// Of a part of a shape that makes rudof look at all nodes.
const LARGE_PART: usize = 1 << 16;
/// The nodes that rudof gets at once.
const PIECE: usize = 1 << 8;

pub(crate) struct Run<'a> {
    pub(crate) schema: &'a Arc<IRSchema>,
    pub(crate) validation: crate::ValidationRun,
    pub(crate) data: Data,
    pub(crate) selector: GraphSelector,
    /// The shapes graph, if queries can read it.
    pub(crate) queried: Option<Arc<Graph>>,
    pub(crate) rules: EditionRules,
    pub(crate) watch: Arc<Watch>,
    /// The most findings.
    pub(crate) most: usize,
    /// Whether to keep rudof's results for a report as RDF.
    pub(crate) keep: bool,
    pub(crate) recursion: crate::Recursion,
    pub(crate) quick: bool,
}

#[derive(Default)]
pub(crate) struct Found {
    pub(crate) findings: Vec<Finding>,
    pub(crate) results: Vec<ValidationResult>,
    /// Whether one of the results keeps the data from conforming.
    pub(crate) disallowed: bool,
}

struct Part {
    shape: usize,
    nodes: Nodes,
}

enum Nodes {
    /// Those that rudof finds.
    All,
    Known(Vec<TermId>),
    Missing(Vec<Term>),
}

pub(crate) struct Runner<'a> {
    run: &'a Run<'a>,
    pub(crate) shapes: &'a [&'a IRShape],
    pub(crate) quick: &'a Quick<'a>,
}

impl Run<'_> {
    pub(crate) fn go(&self) -> Result<(Found, Ended), ValidationError> {
        self.validation
            .check()
            .map_err(ValidationError::Incomplete)?;
        let result = self.with(|runner| runner.all());
        self.validation
            .check()
            .map_err(ValidationError::Incomplete)?;
        let mut found = result?;
        let is_cut = self.is_enough(&found);
        found.findings.truncate(self.most);
        sort(&mut found.findings, Finding::order, &self.watch);
        let ended = match self.watch.ended() {
            _ if is_cut => Ended::Limited(Limit::Rows(self.most)),
            ended => ended.unwrap_or(Ended::Complete),
        };
        Ok((found, ended))
    }

    pub(crate) fn with<T>(&self, use_it: impl FnOnce(&Runner<'_>) -> T) -> T {
        let mut shapes: Vec<_> = self.schema.iter().map(|(_, shape)| shape).collect();
        shapes.sort_by_cached_key(|shape| shape.id().to_string());
        let disallows = &self.rules.disallows;
        let quick = Quick::new(
            &self.data,
            &shapes,
            self.schema,
            disallows,
            &self.watch,
            self.recursion,
        );
        use_it(&Runner {
            run: self,
            shapes: &shapes,
            quick: &quick,
        })
    }

    fn is_enough(&self, found: &Found) -> bool {
        found.findings.len() > self.most
    }
}

impl Runner<'_> {
    fn all(&self) -> Result<Found, ValidationError> {
        let mut found = Found::default();
        parts::in_order(
            (0..self.shapes.len()).flat_map(|shape| self.parts(shape)),
            &self.run.watch,
            || Worker::new(self.quick),
            |worker, part| self.part(worker, part),
            |part| {
                append(&mut found.findings, part.findings);
                append(&mut found.results, part.results);
                found.disallowed |= part.disallowed;
                !self.run.is_enough(&found)
            },
        )?;
        Ok(found)
    }

    fn parts(&self, at: usize) -> impl Iterator<Item = Part> + use<> {
        let shape = self.shapes[at];
        let part = move |nodes| Part { shape: at, nodes };
        let quick = self.run.quick;
        let targets = quick
            .then(|| self.quick.targets(shape))
            .flatten()
            .filter(|t| t.missing.is_empty() || !self.quick.at_once(at));
        let all = targets.is_none().then_some(Nodes::All);
        let Targets { known, missing } = targets.unwrap_or_default();
        let missing = (!missing.is_empty()).then_some(Nodes::Missing(missing));
        let size = self.size(at, PART);
        let starts = (0..known.len()).step_by(size);
        let known = starts.map(move |start| {
            let end = known.len().min(start.saturating_add(size));
            Nodes::Known(known[start..end].to_vec())
        });
        all.into_iter().chain(missing).chain(known).map(part)
    }

    /// How many nodes of a shape to check at once, if `usual` is good for most shapes.
    fn size(&self, shape: usize, usual: usize) -> usize {
        if self.quick.at_once(shape) {
            usize::MAX
        } else if self.quick.gathers(shape) {
            LARGE_PART
        } else {
            usual
        }
    }

    fn part(&self, worker: &mut Worker<'_>, part: &Part) -> Result<Found, ValidationError> {
        let shape = self.shapes[part.shape];
        let mut found = Found::default();
        match &part.nodes {
            Nodes::All => {
                let mut rudof = self.rudof(worker);
                rudof.check(shape, shape, None, &mut found)?;
            },
            Nodes::Missing(nodes) => {
                let nodes = nodes.iter().cloned().collect();
                let mut rudof = self.rudof(worker);
                rudof.check(shape, shape, Some(nodes), &mut found)?;
            },
            Nodes::Known(nodes) => {
                let size = self.size(part.shape, PIECE);
                let left = worker.left(part.shape, nodes);
                // A whole target batch and a single nested node enter Rudof's
                // recursion stack differently. Preserve the batch and its root
                // when the quick check cannot clear every circular target.
                if self.quick.at_once(part.shape) && left.iter().any(|(_, nodes)| !nodes.is_empty())
                {
                    self.rudof(worker).check(shape, shape, None, &mut found)?;
                } else {
                    for (checked, nodes) in left {
                        for nodes in nodes.chunks(size) {
                            let term = |&node| self.run.data.read.term(node);
                            let nodes = nodes.iter().filter_map(term).collect();
                            // One that keeps what it found for many nodes gets slower.
                            let mut rudof = self.rudof(worker);
                            rudof.check(self.shapes[checked], shape, Some(nodes), &mut found)?;
                            if self.run.is_enough(&found) || self.run.watch.over() {
                                break;
                            }
                        }
                    }
                }
            },
        }
        if self.run.most != usize::MAX {
            // Those that a limit leaves are the same each time.
            found.findings.sort_by(Finding::order);
        }
        Ok(found)
    }

    /// The quick check answers when rudof only asks whether a node conforms.
    pub(crate) fn rudof<'w>(&'w self, worker: &'w mut Worker<'_>) -> Rudof<'w> {
        let run = self.run;
        let data = run.data.read.clone();
        let watch = run.watch.clone();
        let semantics = match run.recursion {
            crate::Recursion::Least => shacl::validator::RecursionSemantics::Lfp,
            crate::Recursion::Greatest => shacl::validator::RecursionSemantics::Gfp,
        };
        let validation = run.validation.clone();
        let engine = NativeEngine::new(semantics)
            .with_run(validation.clone())
            .with_stop(move || validation.check().is_err() || watch.look());
        let mut engine = engine.with_verdicts(move |node, shape| {
            let answer = run.quick.then(|| worker.answer(node, shape));
            answer.flatten()
        });
        let keeps: &mut dyn Engine<IndexedGraph> = &mut engine;
        // They can double with each level of property shapes.
        let max_results = run.watch.memory();
        let max_results = max_results.map(|bytes| bytes / size_of::<ValidationResult>());
        keeps.set_retention(Retention {
            max_results,
            store_evidences: false,
        });
        keeps.set_edition_rules(run.rules.clone());
        Rudof {
            run,
            graph: IndexedGraph::new(data, &run.selector, run.queried.clone(), run.watch.clone())
                .with_scope(Arc::new(crate::scope::Functions {
                    schema: run.schema.clone(),
                    run: run.validation.clone(),
                })),
            engine,
        }
    }
}

/// rudof with what it keeps from one call to the next.
pub(crate) struct Rudof<'a> {
    run: &'a Run<'a>,
    graph: IndexedGraph,
    engine: NativeEngine<'a>,
}

impl Rudof<'_> {
    /// Checks these nodes, or all that the shape is for.
    pub(crate) fn check(
        &mut self,
        shape: &IRShape,
        parent: &IRShape,
        nodes: Option<FocusNodes<IndexedGraph>>,
        found: &mut Found,
    ) -> Result<(), ValidationError> {
        let run = self.run;
        let nodes = nodes.as_ref();
        let outcome = shape.validate(
            &self.graph,
            &mut self.engine,
            nodes,
            Some(parent),
            run.schema,
        );
        if matches!(outcome, Err(Failure::TooManyResults(..))) {
            run.watch.out_of_memory();
        }
        if run.watch.look() {
            // It did not see all of the data.
            return Ok(());
        }
        let outcome = outcome.map_err(validation_error)?;
        found.disallowed |= !run.rules.disallows.conforms(&outcome);
        let (results, _) = outcome.into_parts();
        found.findings.reserve(results.len());
        let mut ticks = Ticks::new(&run.watch);
        for result in results {
            let Some(finding) = Finding::capture(&result, &mut || ticks.tick(), Some(&run.watch))
            else {
                break;
            };
            found.findings.push(finding);
            if run.keep {
                found.results.push(result);
            }
        }
        Ok(())
    }
}

/// Adds `more` to `all`, and moves none of them if there are no others.
fn append<T>(all: &mut Vec<T>, mut more: Vec<T>) {
    if all.is_empty() {
        *all = more;
    } else {
        all.append(&mut more);
    }
}

#[cfg(test)]
mod tests;
