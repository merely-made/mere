//! The nodes of a shape map, and what is found about them.

use std::collections::BTreeMap;
use std::sync::Arc;

use mere::dataset::{IndexedDataset, IndexedRead, TermId, View};
use mere::query::{Bounds, Ended, Limit};
use mere_shapes::circles::Check as _;
use mere_shapes::{Data, GraphSelector, Ticks, Watch, once, parts, sort};
use oxrdf::{BlankNode, NamedNode, NamedOrBlankNode, Quad, Term};
use shex_ast::ir::semantic_action_context::SemanticActionContext;
use shex_ast::ir::shape_label;

use crate::check::{Check, Worker};
use crate::{
    CompiledSchema, Finding, Nodes, Reason, ShapeLabel, ShapeMap, ValidationError,
    ValidationOptions, ValidationReport,
};

/// The nodes of a part.
const PART: usize = 1 << 10;

pub(crate) struct Run<'a> {
    schema: &'a CompiledSchema,
    data: Data,
    selector: GraphSelector,
    watch: Arc<Watch>,
    /// The most findings, and the most reasons of each.
    most: usize,
    reasons: usize,
}

/// The nodes that are to conform to a shape.
struct Wanted {
    label: ShapeLabel,
    shape: usize,
    known: Vec<TermId>,
    /// Those that the dataset does not have.
    missing: Vec<Term>,
}

#[derive(Default)]
struct Found {
    checked: usize,
    findings: Vec<Finding>,
}

impl<'a> Run<'a> {
    pub(crate) fn new(
        schema: &'a CompiledSchema,
        read: IndexedRead,
        selector: GraphSelector,
        options: &ValidationOptions,
    ) -> Self {
        let bounds = Bounds {
            limits: options.limits,
            cancellation: options.cancellation.clone(),
        };
        Self {
            schema,
            data: Data::new(read, &selector),
            selector,
            watch: Arc::new(Watch::new(bounds)),
            most: options.limits.rows.unwrap_or(usize::MAX),
            reasons: options.reasons,
        }
    }

    pub(crate) fn go(&self, map: &ShapeMap) -> Result<ValidationReport, ValidationError> {
        let mut wanted = self.wanted(map)?;
        let failed = self.failed_start_action();
        let mut found = Found::default();
        self.check(&wanted, failed.as_ref(), &mut found)?;
        let missing = wanted.iter_mut();
        let missing: Vec<_> = missing.map(|it| std::mem::take(&mut it.missing)).collect();
        if missing.iter().any(|nodes| !nodes.is_empty()) && !self.is_enough(&found) {
            let alone = self.alone(missing.iter().flatten());
            for (wanted, nodes) in wanted.iter_mut().zip(&missing) {
                let numbers = nodes
                    .iter()
                    .filter_map(|node| alone.data.read.number(node.clone()));
                wanted.known = numbers.collect();
            }
            alone.check(&wanted, failed.as_ref(), &mut found)?;
        }

        let Found {
            checked,
            mut findings,
        } = found;
        let is_cut = findings.len() > self.most;
        findings.truncate(self.most);
        sort(&mut findings, Finding::order, &self.watch);
        let ended = match self.watch.ended() {
            _ if is_cut => Ended::Limited(Limit::Rows(self.most)),
            ended => ended.unwrap_or(Ended::Complete),
        };
        Ok(ValidationReport {
            conforms: findings.is_empty() && ended == Ended::Complete,
            checked,
            findings,
            ended,
        })
    }

    fn is_enough(&self, found: &Found) -> bool {
        found.findings.len() > self.most
    }

    /// The nodes for each shape, each node once.
    fn wanted(&self, map: &ShapeMap) -> Result<Vec<Wanted>, ValidationError> {
        let mut wanted: BTreeMap<&ShapeLabel, Wanted> = BTreeMap::new();
        let mut ticks = Ticks::new(&self.watch);
        for (nodes, label) in &map.0 {
            let index = shape_label::ShapeLabel::from(label);
            let index = self.schema.ir.find_shape_label_idx(&index).ok_or_else(|| {
                ValidationError(format!("the schema does not have the shape {label}"))
            })?;
            let of_shape = wanted.entry(label).or_insert_with(|| Wanted {
                label: label.clone(),
                shape: usize::from(*index),
                known: Vec::new(),
                missing: Vec::new(),
            });
            self.add(nodes, of_shape, &mut ticks);
        }
        let mut wanted: Vec<_> = wanted.into_values().collect();
        for of_shape in &mut wanted {
            once(
                &mut of_shape.known,
                self.data.read.term_count(),
                &self.watch,
            );
            let missing = std::mem::take(&mut of_shape.missing);
            let mut seen = std::collections::HashSet::new();
            let missing = missing.into_iter().filter(|node| seen.insert(node.clone()));
            of_shape.missing = missing.collect();
            self.watch.hold(size_of_val(of_shape.known.as_slice()));
        }
        Ok(wanted)
    }

    fn add(&self, nodes: &Nodes, to: &mut Wanted, ticks: &mut Ticks<'_>) {
        let read = &self.data.read;
        // `None` if the dataset does not have a term, and `Some(None)` if any will do.
        let number = |term: Option<Term>| match term {
            Some(term) => read.number(term).map(Some),
            None => Some(None),
        };
        let (subject, predicate, object) = match nodes {
            Nodes::Node(node) => {
                match read.number(node.clone()) {
                    Some(node) => to.known.push(node),
                    None => to.missing.push(node.clone()),
                }
                return;
            },
            Nodes::SubjectsOf { predicate, object } => {
                (Some(None), predicate, number(object.clone()))
            },
            Nodes::ObjectsOf { subject, predicate } => (
                number(subject.clone().map(Term::from)),
                predicate,
                Some(None),
            ),
        };
        let (Some(subject), Some(predicate), Some(object)) =
            (subject, read.number(predicate.clone()), object)
        else {
            return;
        };
        let rows = self.data.rows(subject, Some(predicate), object);
        let subjects = matches!(nodes, Nodes::SubjectsOf { .. });
        let nodes = rows.take_while(|_| ticks.tick());
        to.known
            .extend(nodes.map(|row| if subjects { row.subject } else { row.object }));
    }

    /// The first start action that fails. They run once for all nodes.
    fn failed_start_action(&self) -> Option<Reason> {
        let registry = &self.schema.registry;
        let context =
            SemanticActionContext::new_start_act_context().with_registry(registry.clone());
        let mut actions = self.schema.start_actions.iter();
        let failed = actions.find(|action| {
            let code = action.code().map(String::as_str);
            registry.run_action(action.name(), code, &context).is_err()
        });
        failed.map(|action| {
            Reason::StartAction(NamedNode::new_unchecked(action.name().as_str().to_owned()))
        })
    }

    fn check(
        &self,
        wanted: &[Wanted],
        failed: Option<&Reason>,
        found: &mut Found,
    ) -> Result<(), ValidationError> {
        let check = Check::new(self.schema, &self.data, &self.selector, &self.watch);
        let parts = wanted.iter().flat_map(|of_shape| {
            let nodes = of_shape.known.chunks(PART);
            nodes.map(move |nodes| (of_shape, nodes))
        });
        parts::in_order(
            parts,
            &self.watch,
            || Worker::new(&check),
            |worker, (of_shape, nodes)| self.part(worker, of_shape, nodes, failed),
            |part| {
                found.checked += part.checked;
                found.findings.extend(part.findings);
                !self.is_enough(found)
            },
        )
    }

    fn part(
        &self,
        worker: &mut Worker<'_>,
        of_shape: &Wanted,
        nodes: &[TermId],
        failed: Option<&Reason>,
    ) -> Result<Found, ValidationError> {
        let mut found = Found::default();
        let shape = of_shape.shape;
        let mut ticks = Ticks::new(&self.watch);
        for &node in nodes {
            if !ticks.tick() {
                break;
            }
            let conforms = match failed {
                Some(_) => Some(false),
                None => worker.settled(|it| it.conforms(shape, node)),
            };
            if let Some(error) = worker.error.take() {
                return Err(error);
            }
            let mut finding = None;
            if conforms == Some(false) {
                let (reasons, more) = match failed {
                    Some(reason) if self.reasons > 0 => (vec![reason.clone()], false),
                    None if self.reasons > 0 => worker.why(shape, node, self.reasons),
                    _ => (Vec::new(), true),
                };
                finding = self.data.read.term(node).map(|node| Finding {
                    node,
                    shape: of_shape.label.clone(),
                    reasons,
                    more,
                });
            }
            // Then the answer can be that of a check that was cut short.
            if self.watch.over() {
                break;
            }
            found.checked += 1;
            found.findings.extend(finding);
            if self.is_enough(&found) {
                break;
            }
        }
        Ok(found)
    }

    /// A run over a dataset that has these nodes, and says nothing about them.
    fn alone<'n>(&self, nodes: impl IntoIterator<Item = &'n Term>) -> Self {
        let subject = NamedOrBlankNode::from(BlankNode::default());
        let predicate = NamedNode::new_unchecked("urn:mere:node");
        let quad = |node: &Term| {
            let graph = subject.clone();
            let quad = Quad::new(subject.clone(), predicate.clone(), node.clone(), graph);
            (quad, true)
        };
        let dataset = IndexedDataset::from_quads(nodes.into_iter().map(quad));
        let read = IndexedRead::asserted(Arc::new(dataset), View::Live);
        // Not the graph of these statements.
        let selector = GraphSelector::Default;
        Self {
            schema: self.schema,
            data: Data::new(read, &selector),
            selector,
            watch: self.watch.clone(),
            most: self.most,
            reasons: self.reasons,
        }
    }
}
