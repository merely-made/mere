//! What the quick check reads: numbers, and the texts of literals where a rule asks for them.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use mere::dataset::{Graphs, IndexedRead, Quad, TermId, TermParts};
use oxrdf::vocab::{rdf, rdfs, xsd};
use oxrdf::{GraphName, LiteralRef, NamedNode, NamedNodeRef, Term};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::Object;
use rudof_rdf::rdf_core::term::literal::{ConcreteLiteral, Lang};

use crate::GraphSelector;
use crate::watch::Ticks;

/// One graph of a dataset, or all of its graphs as one.
#[derive(Debug)]
pub(crate) struct Data {
    pub(crate) read: IndexedRead,
    /// `None` if the dataset does not have the graph.
    graphs: Option<Graphs>,
    pub(super) names: Names,
}

/// The numbers of the terms that a check asks for itself.
#[derive(Debug)]
pub(super) struct Names {
    pub(super) a: Option<TermId>,
    pub(super) subclass_of: Option<TermId>,
    pub(super) first: Option<TermId>,
    pub(super) rest: Option<TermId>,
    pub(super) nil: Option<TermId>,
    pub(super) reifies: Option<TermId>,
    pub(super) shape: Option<TermId>,
}

impl Data {
    pub(crate) fn new(read: IndexedRead, selector: &GraphSelector) -> Self {
        let one = |name: GraphName| read.graph_number(&name).map(Graphs::One);
        let graphs = match selector {
            GraphSelector::Default => one(GraphName::DefaultGraph),
            GraphSelector::Named(name) => one(name.clone().into()),
            GraphSelector::Union => Some(Graphs::All),
        };
        let shape = NamedNodeRef::new_unchecked("http://www.w3.org/ns/shacl#shape");
        let names = Names {
            a: read.number(rdf::TYPE),
            subclass_of: read.number(rdfs::SUB_CLASS_OF),
            first: read.number(rdf::FIRST),
            rest: read.number(rdf::REST),
            nil: read.number(rdf::NIL),
            reifies: read.number(rdf::REIFIES),
            shape: read.number(shape),
        };
        Self {
            read,
            graphs,
            names,
        }
    }

    /// rudof fails when it looks at a literal with such a language, even if no rule is about languages.
    pub(super) fn has_malformed_language(&self) -> bool {
        self.read.languages().any(|name| Lang::new(name).is_err())
    }

    /// With several graphs, a statement can come more than once.
    pub(super) fn rows(
        &self,
        subject: Option<TermId>,
        predicate: Option<TermId>,
        object: Option<TermId>,
    ) -> impl Iterator<Item = Quad> {
        let rows = |graphs| self.read.rows(subject, predicate, object, graphs);
        self.graphs.map(rows).into_iter().flatten()
    }

    pub(super) fn rows_at_most(&self, predicate: Option<TermId>, object: Option<TermId>) -> usize {
        let rows = |graphs| self.read.rows_at_most(None, predicate, object, graphs);
        self.graphs.map_or(0, rows)
    }

    pub(super) fn iri(&self, iri: &IriS) -> Option<TermId> {
        self.read.number(NamedNodeRef::new_unchecked(iri.as_str()))
    }

    pub(super) fn object(&self, object: &Object) -> Option<TermId> {
        self.read.number(&Term::from(object.clone()))
    }

    pub(super) fn parts(&self, node: TermId) -> TermParts<'_> {
        let parts = self.read.term_parts(node);
        parts.expect("a row has the numbers of terms")
    }

    pub(super) fn literal(&self, node: TermId) -> Option<LiteralRef<'_>> {
        match self.parts(node) {
            TermParts::Literal(literal) => Some(literal),
            _ => None,
        }
    }

    /// These classes and all below them, in order.
    pub(super) fn with_subclasses(&self, classes: &[TermId], ticks: &mut Ticks<'_>) -> Vec<TermId> {
        let mut found = BTreeSet::from_iter(classes.iter().copied());
        let mut next = classes.to_vec();
        while let (Some(class), Some(subclass_of)) = (next.pop(), self.names.subclass_of) {
            for row in self.rows(None, Some(subclass_of), Some(class)) {
                if !ticks.tick() {
                    break;
                }
                if found.insert(row.subject) {
                    next.push(row.subject);
                }
            }
        }
        found.into_iter().collect()
    }

    /// The nodes that have one of these types.
    pub(super) fn instances(
        &self,
        classes: &[TermId],
        ticks: &mut Ticks<'_>,
        mut give: impl FnMut(TermId),
    ) {
        let Some(a) = self.names.a else {
            return;
        };
        for &class in classes {
            for row in self.rows(None, Some(a), Some(class)) {
                if !ticks.tick() {
                    return;
                }
                give(row.subject);
            }
        }
    }
}

/// A literal to compare others with.
#[derive(Debug)]
pub(super) struct Value {
    whole: Option<i64>,
    other: Option<ConcreteLiteral>,
}

impl Value {
    pub(super) fn new(literal: LiteralRef<'_>) -> Self {
        let whole = whole(literal);
        let other = whole.is_none().then(|| concrete(literal)).flatten();
        Self { whole, other }
    }

    /// `None` if they are not comparable.
    pub(super) fn compare(&self, other: &Self) -> Option<Ordering> {
        if let (Some(a), Some(b)) = (self.whole, other.whole) {
            return Some(a.cmp(&b));
        }
        self.concrete()?.compare_values(&other.concrete()?)
    }

    fn concrete(&self) -> Option<ConcreteLiteral> {
        match self.whole {
            Some(whole) => Some(ConcreteLiteral::integer(whole.into())),
            None => self.other.clone(),
        }
    }
}

/// The value of a short `xsd:integer` in its usual form, which most numbers are.
fn whole(literal: LiteralRef<'_>) -> Option<i64> {
    let text = literal.value();
    let digits = text.strip_prefix('-').unwrap_or(text);
    let usual = (1..=18).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit());
    let whole = usual && literal.datatype() == xsd::INTEGER;
    whole.then(|| text.parse().ok()).flatten()
}

fn concrete(literal: LiteralRef<'_>) -> Option<ConcreteLiteral> {
    ConcreteLiteral::try_from(literal.into_owned()).ok()
}

/// A datatype that a rule asks for.
#[derive(Debug)]
pub(super) struct Datatype {
    iri: NamedNode,
    /// Whether some texts are wrong for it, as far as rudof knows.
    checked: bool,
}

impl Datatype {
    pub(super) fn new(iri: &IriS) -> Self {
        let iri = NamedNode::new_unchecked(iri.as_str());
        let checked = !is_right(LiteralRef::new_typed_literal("\0", &iri));
        Self { iri, checked }
    }

    pub(super) fn has(&self, literal: LiteralRef<'_>) -> bool {
        literal.datatype() == self.iri
            && (!self.checked || whole(literal).is_some() || is_right(literal))
    }
}

fn is_right(literal: LiteralRef<'_>) -> bool {
    let concrete = concrete(literal);
    concrete.is_some_and(|it| !matches!(it, ConcreteLiteral::WrongDatatypeLiteral { .. }))
}
