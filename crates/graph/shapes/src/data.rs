//! What a check reads: numbers, and the texts of literals where a rule asks for them.

use std::cmp::Ordering;

use mere::dataset::{Graphs, IndexedRead, LiteralParts, Quad, TermId, TermParts};
use oxrdf::vocab::xsd;
use oxrdf::{GraphName, Literal, NamedNode, Term};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::Object;
use rudof_rdf::rdf_core::term::literal::{ConcreteLiteral, Lang};

use crate::GraphSelector;

/// One graph of a dataset, or all of its graphs as one.
#[derive(Debug, Clone)]
pub struct Data {
    pub read: IndexedRead,
    /// `None` if the dataset does not have the graph.
    graphs: Option<Graphs>,
}

impl Data {
    pub fn new(read: IndexedRead, selector: &GraphSelector) -> Self {
        let one = |name: GraphName| read.graph_number(&name).map(Graphs::One);
        let graphs = match selector {
            GraphSelector::Default => one(GraphName::DefaultGraph),
            GraphSelector::Named(name) => one(name.clone().into()),
            GraphSelector::Union => Some(Graphs::All),
        };
        Self { read, graphs }
    }

    /// Whether a statement can come more than once in [`Self::rows`].
    pub fn repeats(&self) -> bool {
        self.graphs == Some(Graphs::All)
    }

    /// rudof fails when it looks at a literal with such a language, even if no rule is about languages.
    pub fn has_malformed_language(&self) -> bool {
        self.read.languages().any(|name| Lang::new(name).is_err())
    }

    /// With several graphs, a statement can come more than once.
    pub fn rows(
        &self,
        subject: Option<TermId>,
        predicate: Option<TermId>,
        object: Option<TermId>,
    ) -> impl Iterator<Item = Quad> {
        let rows = |graphs| self.read.rows(subject, predicate, object, graphs);
        self.graphs.map(rows).into_iter().flatten()
    }

    pub fn rows_at_most(
        &self,
        subject: Option<TermId>,
        predicate: Option<TermId>,
        object: Option<TermId>,
    ) -> usize {
        let rows = |graphs| self.read.rows_at_most(subject, predicate, object, graphs);
        self.graphs.map_or(0, rows)
    }

    pub fn iri(&self, iri: &IriS) -> Option<TermId> {
        self.read
            .number(NamedNode::new_unchecked(iri.as_str().to_owned()))
    }

    pub fn object(&self, object: &Object) -> Option<TermId> {
        self.read.number(Term::from(object.clone()))
    }

    /// # Panics
    ///
    /// If the number is not one that the dataset gave out.
    pub fn parts(&self, node: TermId) -> TermParts<'_> {
        let parts = self.read.term_parts(node);
        parts.expect("a row has the numbers of terms")
    }

    pub fn literal(&self, node: TermId) -> Option<LiteralParts<'_>> {
        match self.parts(node) {
            TermParts::Literal(literal) => Some(literal),
            _ => None,
        }
    }
}

/// A literal to compare others with.
#[derive(Debug)]
pub struct Value {
    whole: Option<i64>,
    other: Option<ConcreteLiteral>,
}

impl From<ConcreteLiteral> for Value {
    fn from(literal: ConcreteLiteral) -> Self {
        Self::new((&Literal::from(literal)).into())
    }
}

impl Value {
    pub fn new(literal: LiteralParts<'_>) -> Self {
        let whole = whole(literal);
        let other = whole.is_none().then(|| concrete(literal)).flatten();
        Self { whole, other }
    }

    /// `None` if they are not comparable.
    pub fn compare(&self, other: &Self) -> Option<Ordering> {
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
fn whole(literal: LiteralParts<'_>) -> Option<i64> {
    let text = literal.value();
    let digits = text.strip_prefix('-').unwrap_or(text);
    let usual = (1..=18).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit());
    let whole = usual && literal.datatype() == xsd::INTEGER.as_str();
    whole.then(|| text.parse().ok()).flatten()
}

/// What rudof takes a literal for. `None` if it cannot read the language.
pub fn concrete(literal: LiteralParts<'_>) -> Option<ConcreteLiteral> {
    ConcreteLiteral::try_from(literal.into_owned()).ok()
}

/// The datatypes for which it matters what the text of a literal is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Checked {
    /// Those that SPARQL calculates with.
    Operands,
    /// Also dates, times and durations.
    Times,
}

/// A datatype that a rule asks for.
#[derive(Debug)]
pub struct Datatype {
    iri: NamedNode,
    /// If some texts are wrong for it, as far as rudof knows.
    checked: Option<Checked>,
}

impl Datatype {
    pub fn new(iri: &IriS, checked: Checked) -> Self {
        let iri = NamedNode::new_unchecked(iri.as_str().to_owned());
        let wrong = !is_right(
            (&Literal::new_typed_unchecked("\0", iri.clone())).into(),
            checked,
        );
        Self {
            iri,
            checked: wrong.then_some(checked),
        }
    }

    pub fn has(&self, literal: LiteralParts<'_>) -> bool {
        let is_right = |checked| whole(literal).is_some() || is_right(literal, checked);
        literal.datatype() == self.iri.as_str() && self.checked.is_none_or(is_right)
    }
}

fn is_right(literal: LiteralParts<'_>, checked: Checked) -> bool {
    concrete(literal).is_some_and(|it| match it {
        ConcreteLiteral::WrongDatatypeLiteral { .. } => false,
        _ => checked == Checked::Operands || !it.is_ill_formed_time(),
    })
}
