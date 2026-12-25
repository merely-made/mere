//! Checks a dataset part by part, on all cores. The parts come in a fixed order, so a report that ends early has the
//! same findings each time.

use std::sync::Arc;

use mere::dataset::TermId;
use mere::query::{Ended, Limit};
use oxrdf::{Graph, Term};
use rayon::prelude::*;
use shacl::error::ValidationError as Failure;
use shacl::ir::{IRSchema, IRShape};
use shacl::validator::EditionRules;
use shacl::validator::engine::{Engine, NativeEngine, Retention, Validate};
use shacl::validator::nodes::FocusNodes;
use shacl::validator::report::ValidationResult;

use crate::quick::{Data, Quick, Targets, Worker};
use crate::read::IndexedGraph;
use crate::watch::Watch;
use crate::{Finding, GraphSelector, ValidationError, validation_error};

/// The focus nodes of a part.
const PART: usize = 1 << 10;
/// Of a part of a shape that makes rudof look at all nodes.
const LARGE_PART: usize = 1 << 16;
/// The nodes that rudof gets at once.
const PIECE: usize = 1 << 8;
/// The most parts between two looks at how many findings there are. Putting together what more of them find would keep
/// a caller who stops the check waiting.
const PARTS_AT_ONCE: usize = 1 << 6;

pub(crate) struct Run<'a> {
    pub(crate) schema: &'a IRSchema,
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
        let mut found = self.with(|runner| runner.all())?;
        let mut ended = Ended::Complete;
        if self.is_enough(&found) {
            found.findings.truncate(self.most);
            ended = Ended::Limited(Limit::Rows(self.most));
        } else if let Some(ended) = self.watch.ended() {
            // The caller does not want to wait until they are sorted.
            return Ok((found, ended));
        }
        found.findings.par_sort_by(Finding::order);
        Ok((found, ended))
    }

    pub(crate) fn with<T>(&self, use_it: impl FnOnce(&Runner<'_>) -> T) -> T {
        let mut shapes: Vec<_> = self.schema.iter().map(|(_, shape)| shape).collect();
        shapes.sort_by_cached_key(|shape| shape.id().to_string());
        let disallows = &self.rules.disallows;
        let quick = Quick::new(&self.data, &shapes, self.schema, disallows, &self.watch);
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
        let mut waiting = Vec::new();
        // The first ones show soon whether there are very many findings.
        let mut at_once = 1;
        for part in (0..self.shapes.len()).flat_map(|shape| self.parts(shape)) {
            waiting.push(part);
            if waiting.len() >= at_once {
                self.check(&waiting, &mut found)?;
                waiting.clear();
                at_once = (at_once * 2).min(PARTS_AT_ONCE);
            }
            if self.run.is_enough(&found) || self.run.watch.look() {
                return Ok(found);
            }
        }
        self.check(&waiting, &mut found)?;
        Ok(found)
    }

    fn parts(&self, at: usize) -> impl Iterator<Item = Part> + use<> {
        let shape = self.shapes[at];
        let part = move |nodes| Part { shape: at, nodes };
        let quick = self.run.quick;
        let targets = quick.then(|| self.quick.targets(shape)).flatten();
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
        if self.quick.at_once(shape, self.run.keep) {
            usize::MAX
        } else if self.quick.gathers(shape) {
            LARGE_PART
        } else {
            usual
        }
    }

    fn check(&self, parts: &[Part], found: &mut Found) -> Result<(), ValidationError> {
        let parts = parts.par_iter();
        let checked: Vec<_> = parts
            .map_init(
                || Worker::new(self.quick),
                |worker, part| self.part(worker, part),
            )
            .collect();
        for part in checked {
            if self.run.is_enough(found) {
                break;
            }
            let part = part?;
            found.findings.extend(part.findings);
            found.results.extend(part.results);
            found.disallowed |= part.disallowed;
        }
        Ok(())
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
                for (checked, nodes) in worker.left(part.shape, nodes) {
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
            },
        }
        found.findings.sort_by(Finding::order);
        Ok(found)
    }

    /// The quick check answers when rudof only asks whether a node conforms.
    pub(crate) fn rudof<'w>(&'w self, worker: &'w mut Worker<'_>) -> Rudof<'w> {
        let run = self.run;
        let data = run.data.read.clone();
        let mut engine = NativeEngine::default().with_verdicts(move |node, shape| {
            let answer = run.quick.then(|| worker.answer(node, shape, run.keep));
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
            graph: IndexedGraph::new(data, &run.selector, run.queried.clone(), run.watch.clone()),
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
        found.findings.extend(results.iter().map(Finding::from));
        if run.keep {
            found.results.extend(results);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
