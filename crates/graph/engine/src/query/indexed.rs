use std::cell::{Cell, RefCell};
use std::fmt;

use crate::dataset::{self, DerivedView, IndexedDataset, Kept, Kind, ReadView, Terms, View};
use oxrdf::{NamedNodeRef, Term, TermRef};
use quadstore::{Estimate, Graphs, Place, Quad, TermId, Terms as InPlace};
use spareval::{
    ExpressionTerm, InternalQuad, QuadPlace, QuadsEstimate, QueryableDataset, TermsEstimate,
};

impl IndexedDataset {
    pub fn read(&self, view: View) -> IndexedRead<'_> {
        IndexedRead {
            dataset: self,
            view: ReadView::Asserted(view),
            transient: ExtraTerms::default(),
            memory: None,
            stop: Stop::default(),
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

/// A query computes more terms than it has memory for.
#[derive(Debug)]
pub enum TooManyTerms {
    Memory,
    Interrupted,
}

impl fmt::Display for TooManyTerms {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the terms that the query computes take too much memory")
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

    pub(super) fn id<'a>(&self, dataset: &IndexedDataset, term: impl Into<TermRef<'a>>) -> TermId {
        let term = term.into();
        if let Some(id) = dataset.terms.lookup(term) {
            return id;
        }
        let mut terms = self.terms.borrow_mut();
        let known = terms.len();
        let local = terms.intern(term);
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

fn text_length(term: TermRef<'_>) -> usize {
    match term {
        TermRef::NamedNode(node) => node.as_str().len(),
        TermRef::BlankNode(node) => node.as_str().len(),
        TermRef::Literal(literal) => literal.value().len(),
        TermRef::Triple(_) => 15,
    }
}

/// What a query computes with. It takes no copy of the text of a number.
fn value(terms: &Terms, id: TermId) -> Option<ExpressionTerm> {
    let Kept { kind, name, text } = terms.kept(id)?;
    Some(match kind {
        Kind::Simple => ExpressionTerm::StringLiteral(text.to_owned()),
        Kind::Typed => ExpressionTerm::from_typed_literal(text, NamedNodeRef::new_unchecked(name)),
        Kind::Language => ExpressionTerm::LangStringLiteral {
            value: text.to_owned(),
            language: name.to_owned(),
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

pub(super) fn estimated(found: Estimate) -> QuadsEstimate {
    let terms = |InPlace { different, alike }| TermsEstimate { different, alike };
    QuadsEstimate {
        quads: found.rows,
        subjects: terms(found.subjects),
        predicates: terms(found.predicates),
        objects: terms(found.objects),
        graph_names: terms(found.graphs),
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
        dataset
            .pattern(
                subject.copied(),
                predicate.copied(),
                object.copied(),
                graphs(graph_name),
                self.view,
            )
            .map(|quad| Ok(internal(&quad)))
    }

    fn estimate_internal_quads(
        &self,
        subject: Option<&TermId>,
        predicate: Option<&TermId>,
        object: Option<&TermId>,
        graph_name: Option<Option<&TermId>>,
    ) -> Option<QuadsEstimate> {
        Some(estimated(self.dataset.estimate(
            subject.copied(),
            predicate.copied(),
            object.copied(),
            graphs(graph_name),
        )))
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
            && literal.datatype() == oxrdf::vocab::xsd::STRING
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
                self.transient.bytes.set(used);
                let Term::Literal(lit) = term else {
                    unreachable!()
                };
                terms.add_large(hash, lit.destruct().0)
            };
            return ExtraTerms::base(self.dataset)
                .checked_add(local.as_u32())
                .filter(|n| *n < u32::MAX)
                .and_then(TermId::from_u32)
                .ok_or(TooManyTerms::Memory);
        }
        let id = self.transient.id(self.dataset, &term);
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
