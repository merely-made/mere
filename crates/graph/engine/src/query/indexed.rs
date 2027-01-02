use std::cell::{Cell, RefCell};
use std::fmt;

use crate::dataset::{self, DerivedView, IndexedDataset, Kept, Kind, ReadView, Terms, View};
use oxrdf::{GraphName, NamedNode, Term};
use oxstr::OxString;
use quadstore::{Estimate, Graphs, Place, Quad, TermId};
use spareval::{ExpressionTerm, InternalQuad, Precision, QuadPlace, QueryableDataset};

impl IndexedDataset {
    pub fn read(&self, view: View) -> IndexedRead<'_> {
        IndexedRead {
            dataset: self,
            view: ReadView::Asserted(view),
            transient: ExtraTerms::default(),
            memory: None,
            stop: Stop::default(),
            #[cfg(test)]
            reads: Default::default(),
        }
    }
}

impl<'a> DerivedView<'a> {
    pub fn read(self) -> IndexedRead<'a> {
        IndexedRead {
            dataset: self.dataset,
            view: ReadView::Combined,
            transient: ExtraTerms::default(),
            memory: None,
            stop: Stop::default(),
            #[cfg(test)]
            reads: Default::default(),
        }
    }
}

impl dataset::IndexedRead {
    /// To query what this holds.
    pub fn read(&self) -> IndexedRead<'_> {
        let (dataset, view) = self.parts();
        IndexedRead {
            dataset,
            view,
            transient: ExtraTerms::default(),
            memory: None,
            stop: Stop::default(),
            #[cfg(test)]
            reads: Default::default(),
        }
    }
}

#[derive(Debug)]
pub struct IndexedRead<'a> {
    pub(crate) dataset: &'a IndexedDataset,
    pub(crate) view: ReadView,
    transient: ExtraTerms,
    /// The most bytes for the transient terms.
    memory: Option<usize>,
    pub(super) stop: Stop,
    #[cfg(test)]
    pub(super) reads: std::rc::Rc<Cell<usize>>,
}

#[derive(Default)]
pub(super) struct Stop(pub spareval::CancellationToken);
impl fmt::Debug for Stop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Stop")
    }
}
impl IndexedRead<'_> {
    pub(super) fn limit_terms(&mut self, bytes: Option<usize>) {
        self.memory = bytes;
    }
}

/// The query stopped while recording a computed term.
#[derive(Debug)]
pub enum TooManyTerms {
    Memory,
    Interrupted,
}

impl fmt::Display for TooManyTerms {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Memory => f.write_str("the terms that the query computes take too much memory"),
            Self::Interrupted => f.write_str("the query was cancelled while recording a term"),
        }
    }
}

impl std::error::Error for TooManyTerms {}

#[derive(Clone, Debug, Default)]
pub(super) struct ExtraTerms {
    terms: RefCell<Terms>,
    /// About how many bytes they take.
    bytes: Cell<usize>,
}

impl ExtraTerms {
    fn base(dataset: &IndexedDataset) -> u32 {
        u32::try_from(dataset.terms.len()).expect("dictionary ids are u32")
    }

    pub(super) fn id(&self, dataset: &IndexedDataset, term: impl Into<Term>) -> TermId {
        let term = term.into();
        if let Some(id) = dataset.terms.lookup(term.clone()) {
            return id;
        }
        let mut terms = self.terms.borrow_mut();
        let known = terms.len();
        let local = terms.intern(term.clone());
        if terms.len() > known {
            // Beside its text, each term has 8 bytes for where it is and as many for finding it.
            self.bytes.set(self.bytes.get() + text_length(term) + 16);
        }
        let raw = Self::base(dataset)
            .checked_add(local.as_u32())
            .filter(|&raw| raw < u32::MAX)
            .expect("transient term ids stay below the default graph");
        TermId::from_u32(raw).expect("raw id is at least 1")
    }

    pub(super) fn term(&self, dataset: &IndexedDataset, id: TermId) -> Term {
        self.read(dataset, id, Terms::term)
    }

    pub(super) fn value(&self, dataset: &IndexedDataset, id: TermId) -> ExpressionTerm {
        self.read(dataset, id, value)
    }

    fn read<T>(
        &self,
        dataset: &IndexedDataset,
        id: TermId,
        read: fn(&Terms, TermId) -> Option<T>,
    ) -> T {
        if let Some(found) = read(&dataset.terms, id) {
            return found;
        }
        let local = TermId::from_u32(id.as_u32() - Self::base(dataset))
            .expect("an id above the dictionary is a transient one");
        read(&self.terms.borrow(), local).expect("the evaluator only has numbers from here")
    }
}

fn text_length(term: Term) -> usize {
    match term {
        Term::NamedNode(node) => node.as_str().len(),
        Term::BlankNode(node) => node.as_str().len(),
        Term::Literal(literal) => literal.value().len(),
        Term::Triple(_) => 15,
    }
}

/// What a query computes with. It takes no copy of the text of a number.
fn value(terms: &Terms, id: TermId) -> Option<ExpressionTerm> {
    let Kept { kind, name, text } = terms.kept(id)?;
    Some(match kind {
        Kind::Simple => ExpressionTerm::StringLiteral(OxString::new_owned(text)),
        Kind::Language => ExpressionTerm::LangStringLiteral {
            value: OxString::new_owned(text),
            language: OxString::new_owned(name),
        },
        _ => terms.term(id)?.into(),
    })
}

pub(super) fn internal(quad: &Quad) -> InternalQuad<TermId> {
    InternalQuad {
        subject: quad.subject,
        predicate: quad.predicate,
        object: quad.object,
        graph_name: (!quad.graph.is_default_graph()).then_some(quad.graph),
    }
}

/// The graphs that the evaluator asks for. It means only the named ones when it says none.
pub(super) fn graphs(name: Option<Option<&TermId>>) -> Graphs {
    match name {
        None => Graphs::Named,
        Some(name) => Graphs::One(name.copied().unwrap_or(TermId::DEFAULT_GRAPH)),
    }
}

// Index spans include withdrawn rows. The sampled distinct counts and the sums across
// a working copy are planning hints only. Never answer COUNT from these estimates.
pub(super) struct Statistics<'a> {
    pub base: &'a IndexedDataset,
    pub overlay: Option<(&'a ExtraTerms, &'a quadstore::QuadIndex)>,
}

impl Statistics<'_> {
    fn lookup(&self, term: Term) -> Option<TermId> {
        self.base.terms.lookup(term.clone()).or_else(|| {
            let local = self.overlay?.0.terms.borrow().lookup(term)?;
            TermId::from_u32(ExtraTerms::base(self.base).checked_add(local.as_u32())?)
        })
    }
    pub(super) fn named_graph_count(&self) -> Precision<u64> {
        // The quad index sees occupied graphs, not empty declared graphs.
        // An empty span is not evidence that no named graph exists.
        match self.estimate(None, None, None, None, |e| e.graphs.different) {
            Precision::Inexact(n) => Precision::Inexact(n),
            _ => Precision::Absent,
        }
    }

    pub fn estimate(
        &self,
        subject: Option<&Term>,
        predicate: Option<&NamedNode>,
        object: Option<&Term>,
        graph: Option<&GraphName>,
        field: fn(Estimate) -> usize,
    ) -> Precision<u64> {
        // A large literal needs the interruptible lookup in internalize_term.
        if [subject, object]
            .into_iter()
            .flatten()
            .any(|t| matches!(t,Term::Literal(l) if l.value().len()>65536))
        {
            return Precision::Absent;
        }
        let find = |term: Option<Term>| match term {
            Some(t) => self.lookup(t).map(Some),
            None => Some(None),
        };
        let (Some(s), Some(p), Some(o)) = (
            find(subject.cloned()),
            find(predicate.cloned().map(Into::into)),
            find(object.cloned()),
        ) else {
            return Precision::Exact(0);
        };
        let graphs = match graph {
            None => Graphs::Named,
            Some(name) => match dataset::graph_id(name, |t| self.lookup(t)) {
                Some(id) => Graphs::One(id),
                None => return Precision::Exact(0),
            },
        };
        let mut n = field(self.base.estimate(s, p, o, graphs));
        if let Some((_, extra)) = self.overlay {
            n = n.saturating_add(field(extra.estimate(s, p, o, graphs)));
        }
        if n == 0 {
            Precision::Exact(0)
        } else {
            Precision::Inexact(n as u64)
        }
    }
}

impl IndexedRead<'_> {
    fn statistics(&self) -> Statistics<'_> {
        Statistics {
            base: self.dataset,
            overlay: None,
        }
    }
}

impl<'a> QueryableDataset<'a> for IndexedRead<'a> {
    fn set_cancellation_token(&mut self, token: spareval::CancellationToken) {
        self.stop.0 = token;
    }
    type InternalTerm = TermId;
    type Error = TooManyTerms;

    fn internal_quads_for_pattern(
        &self,
        subject: Option<&TermId>,
        predicate: Option<&TermId>,
        object: Option<&TermId>,
        graph_name: Option<Option<&TermId>>,
    ) -> impl Iterator<Item = Result<InternalQuad<TermId>, TooManyTerms>> + use<'a> {
        let dataset: &'a IndexedDataset = self.dataset;
        let rows = dataset.pattern(
            subject.copied(),
            predicate.copied(),
            object.copied(),
            graphs(graph_name),
            self.view,
        );
        #[cfg(test)]
        let rows = {
            let reads = std::rc::Rc::clone(&self.reads);
            rows.inspect(move |_| reads.set(reads.get() + 1))
        };
        rows.map(|quad| Ok(internal(&quad)))
    }

    fn quad_count(
        &self,
        subject: Option<&Term>,
        predicate: Option<&NamedNode>,
        object: Option<&Term>,
        graph_name: Option<&GraphName>,
    ) -> Precision<u64> {
        self.statistics()
            .estimate(subject, predicate, object, graph_name, |e| e.rows)
    }
    fn distinct_subject_count(
        &self,
        predicate: Option<&NamedNode>,
        graph_name: Option<&GraphName>,
    ) -> Precision<u64> {
        self.statistics()
            .estimate(None, predicate, None, graph_name, |e| e.subjects.different)
    }
    fn distinct_object_count(
        &self,
        predicate: Option<&NamedNode>,
        graph_name: Option<&GraphName>,
    ) -> Precision<u64> {
        self.statistics()
            .estimate(None, predicate, None, graph_name, |e| e.objects.different)
    }
    fn named_graph_count(&self) -> Precision<u64> {
        self.statistics().named_graph_count()
    }

    fn distinct_predicate_count(&self, graph_name: Option<&GraphName>) -> Precision<u64> {
        self.statistics()
            .estimate(None, None, None, graph_name, |e| e.predicates.different)
    }

    fn count_internal_quads(
        &self,
        subject: Option<&TermId>,
        predicate: Option<&TermId>,
        object: Option<&TermId>,
        graph_name: Option<Option<&TermId>>,
    ) -> Option<Result<u64, TooManyTerms>> {
        let quads = self.dataset.count(
            subject.copied(),
            predicate.copied(),
            object.copied(),
            graphs(graph_name),
            self.view,
        );
        Some(Ok(quads as u64))
    }

    fn count_internal_quads_by(
        &self,
        subject: Option<&TermId>,
        predicate: Option<&TermId>,
        object: Option<&TermId>,
        graph_name: Option<Option<&TermId>>,
        place: QuadPlace,
    ) -> Option<impl Iterator<Item = Result<(TermId, u64), TooManyTerms>> + use<'a>> {
        let dataset: &'a IndexedDataset = self.dataset;
        let counts = dataset.counts(
            subject.copied(),
            predicate.copied(),
            object.copied(),
            graphs(graph_name),
            match place {
                QuadPlace::Subject => Place::Subject,
                QuadPlace::Predicate => Place::Predicate,
                QuadPlace::Object => Place::Object,
                QuadPlace::GraphName => Place::Graph,
            },
            self.view,
        )?;
        Some(counts.map(|(term, quads)| Ok((term, quads as u64))))
    }

    fn internal_named_graphs(
        &self,
    ) -> impl Iterator<Item = Result<TermId, TooManyTerms>> + use<'a> {
        let dataset: &'a IndexedDataset = self.dataset;
        dataset.graph_names(self.view).map(Ok)
    }

    fn contains_internal_graph_name(&self, graph_name: &TermId) -> Result<bool, TooManyTerms> {
        Ok(self.dataset.contains_graph(*graph_name, self.view))
    }

    fn internalize_term(&self, term: Term) -> Result<TermId, TooManyTerms> {
        if let Term::Literal(literal) = &term
            && literal.datatype() == &oxrdf::vocab::xsd::STRING
            && literal.value().len() > 65536
        {
            let stop = || self.stop.0.is_cancelled();
            let text = literal.value();
            if let (_, Some(id)) = self
                .dataset
                .terms
                .large(text, &stop)
                .ok_or(TooManyTerms::Interrupted)?
            {
                return Ok(id);
            }
            let mut terms = self.transient.terms.borrow_mut();
            let (hash, known) = terms.large(text, &stop).ok_or(TooManyTerms::Interrupted)?;
            let local = if let Some(id) = known {
                id
            } else {
                let used = self.transient.bytes.get().saturating_add(text.len() + 64);
                if self.memory.is_some_and(|max| used > max) {
                    return Err(TooManyTerms::Memory);
                }
                let Term::Literal(lit) = term else {
                    unreachable!()
                };
                // OxStr transfers a uniquely owned allocation into String.
                // With another owner (or static text), that conversion would
                // copy the entire cell without checking for cancellation.
                let mut value = lit.destruct().0;
                let owned = if value.get_mut().is_some() {
                    String::from(value)
                } else {
                    let mut copy = String::with_capacity(value.len());
                    let mut tail = value.as_str();
                    while !tail.is_empty() {
                        if stop() {
                            return Err(TooManyTerms::Interrupted);
                        }
                        let n = tail.floor_char_boundary(1 << 16);
                        copy.push_str(&tail[..n]);
                        tail = &tail[n..];
                    }
                    copy
                };
                if stop() {
                    return Err(TooManyTerms::Interrupted);
                }
                self.transient.bytes.set(used);
                terms.add_large(hash, owned)
            };
            return ExtraTerms::base(self.dataset)
                .checked_add(local.as_u32())
                .filter(|n| *n < u32::MAX)
                .and_then(TermId::from_u32)
                .ok_or(TooManyTerms::Memory);
        }
        let id = self.transient.id(self.dataset, term);
        let used = self.transient.bytes.get();
        if self.memory.is_some_and(|most| used > most) {
            return Err(TooManyTerms::Memory);
        }
        Ok(id)
    }

    fn externalize_solution_term(
        &self,
        term: TermId,
    ) -> Result<spareval::SolutionCell, TooManyTerms> {
        let base = ExtraTerms::base(self.dataset);
        let text = if term.as_u32() <= base {
            self.dataset.terms.large_string(term)
        } else {
            let id = TermId::from_u32(term.as_u32() - base).ok_or(TooManyTerms::Memory)?;
            self.transient.terms.borrow().large_string(id)
        };
        match text {
            Some(text) => Ok(spareval::SolutionCell::Text(text)),
            None => self
                .externalize_term(term)
                .map(spareval::SolutionCell::Term),
        }
    }

    fn externalize_term(&self, term: TermId) -> Result<Term, TooManyTerms> {
        Ok(self.transient.term(self.dataset, term))
    }

    fn externalize_expression_term(&self, term: TermId) -> Result<ExpressionTerm, TooManyTerms> {
        Ok(self.transient.value(self.dataset, term))
    }
}

#[cfg(test)]
#[path = "indexed_tests.rs"]
mod tests;
