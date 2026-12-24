use std::cell::RefCell;
use std::convert::Infallible;

use crate::dataset::{DerivedView, IndexedDataset, Kept, Kind, ReadView, Terms};
use oxrdf::{NamedNodeRef, Term, TermRef};
use quadstore::{Estimate, Graphs, Quad, TermId, Terms as InPlace, View};
use spareval::{ExpressionTerm, InternalQuad, QuadsEstimate, QueryableDataset, TermsEstimate};

impl IndexedDataset {
    pub fn read(&self, view: View) -> IndexedRead<'_> {
        IndexedRead {
            dataset: self,
            view: ReadView::Asserted(view),
            transient: ExtraTerms::default(),
        }
    }
}

impl<'a> DerivedView<'a> {
    pub fn read(self) -> IndexedRead<'a> {
        IndexedRead {
            dataset: self.dataset,
            view: ReadView::Combined,
            transient: ExtraTerms::default(),
        }
    }
}

#[derive(Debug)]
pub struct IndexedRead<'a> {
    dataset: &'a IndexedDataset,
    view: ReadView,
    transient: ExtraTerms,
}

#[derive(Clone, Debug, Default)]
pub(super) struct ExtraTerms(RefCell<Terms>);

impl ExtraTerms {
    fn base(dataset: &IndexedDataset) -> u32 {
        u32::try_from(dataset.terms.len()).expect("dictionary ids are u32")
    }

    pub(super) fn id<'a>(&self, dataset: &IndexedDataset, term: impl Into<TermRef<'a>>) -> TermId {
        let term = term.into();
        if let Some(id) = dataset.terms.lookup(term) {
            return id;
        }
        let local = self.0.borrow_mut().intern(term);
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
        read(&self.0.borrow(), local).expect("the evaluator only has numbers from here")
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
    type InternalTerm = TermId;
    type Error = Infallible;

    fn internal_quads_for_pattern(
        &self,
        subject: Option<&TermId>,
        predicate: Option<&TermId>,
        object: Option<&TermId>,
        graph_name: Option<Option<&TermId>>,
    ) -> impl Iterator<Item = Result<InternalQuad<TermId>, Infallible>> + use<'a> {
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

    fn internal_named_graphs(&self) -> impl Iterator<Item = Result<TermId, Infallible>> + use<'a> {
        let dataset: &'a IndexedDataset = self.dataset;
        dataset.graph_names(self.view).map(Ok)
    }

    fn contains_internal_graph_name(&self, graph_name: &TermId) -> Result<bool, Infallible> {
        Ok(self.dataset.contains_graph(*graph_name, self.view))
    }

    fn internalize_term(&self, term: Term) -> Result<TermId, Infallible> {
        Ok(self.transient.id(self.dataset, &term))
    }

    fn externalize_term(&self, term: TermId) -> Result<Term, Infallible> {
        Ok(self.transient.term(self.dataset, term))
    }

    fn externalize_expression_term(&self, term: TermId) -> Result<ExpressionTerm, Infallible> {
        Ok(self.transient.value(self.dataset, term))
    }
}
