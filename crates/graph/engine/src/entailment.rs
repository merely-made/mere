//! What follows from a graph, and what in it contradicts itself, by RDF 1.2 Semantics.
//!
//! Nothing is added to the graph. RDF gives a dataset no meaning as a whole, so the caller names the graphs that are read
//! as one.
//!
//! What is found here is certain, but two kinds of conclusions are missed. One takes a look at the values of a datatype
//! one by one: an `xsd:boolean` is one of two values, but what holds for both of them is not concluded for it. The other
//! is about a triple term that the graph does not have, where all of them are said to be classes or properties.

mod claims;
mod contradictions;
mod names;
#[cfg(test)]
mod tests;
mod vocabulary;

use std::borrow::Borrow;
use std::collections::HashSet;

use oxrdf::{GraphName, Literal, LiteralRef, NamedNodeRef, Quad, Term, Triple};
use quadstore::{Graphs, Place, TermId};
use spareval::QueryEvaluationError;

use crate::dataset::{IndexedDataset, Kept, Kind, ReadView, graph_id};
use crate::query::{Bounds, CancellationToken, Ended, IndexedRead, QueryError, QueryLimits};
use crate::rules::{Closure, EvalOptions, RuleEvalError, RuleGraphScope, ValidatedRuleSet};
use crate::values::{Datatype, Datatypes, Reading};

/// Which words have a meaning.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Regime {
    /// None of them, only the literals.
    Simple,
    /// `rdf:type`, `rdf:Property` and the names of the datatypes too.
    Rdf,
    /// Classes, domains and ranges and the other words of RDF Schema too.
    #[default]
    Rdfs,
}

#[derive(Clone)]
pub struct EntailmentOptions {
    pub regime: Regime,
    /// RDF and RDF Schema recognize [`Datatypes::RDF`] in any case.
    pub datatypes: Datatypes,
    /// They are read as one graph.
    pub graphs: Vec<GraphName>,
    /// `rows` is how many contradictions are given, and `memory` is for what the rules derive.
    pub limits: QueryLimits,
    pub cancellation: Option<CancellationToken>,
}

impl Default for EntailmentOptions {
    fn default() -> Self {
        Self {
            regime: Regime::default(),
            datatypes: Datatypes::ALL,
            graphs: vec![GraphName::DefaultGraph],
            limits: QueryLimits::default(),
            cancellation: None,
        }
    }
}

/// Statements that cannot all be true.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contradiction {
    pub cause: Cause,
    pub statements: Vec<Quad>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cause {
    /// Its datatype does not have this text.
    IllTyped(Literal),
    /// The literal would have to be a value of the datatype. If no statement has the literal, it is an example of the
    /// values that the statements are wrong about.
    NotOfDatatype {
        literal: Literal,
        datatype: Datatype,
    },
    /// The thing would have to be a value of all these datatypes, and no value is.
    NothingInCommon { thing: Term, datatypes: Datatypes },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contradictions {
    /// One in what is said of classes and properties is not repeated for each thing that it is about.
    pub found: Vec<Contradiction>,
    pub ended: Ended,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entailment {
    Follows,
    NotDerived,
    /// Everything follows from such a graph, so it says nothing about the claim.
    Contradiction(Box<Contradiction>),
}

impl IndexedRead<'_> {
    pub fn contradictions(
        &self,
        options: &EntailmentOptions,
    ) -> Result<Contradictions, QueryError> {
        let (found, end) = contradictions::find(&Run::new(self, options));
        let ended = match end {
            Ok(()) => Ended::Complete,
            Err(QueryError::Limited(limit)) => Ended::Limited(limit),
            Err(QueryError::Cancelled) => Ended::Cancelled,
            Err(error) => return Err(error),
        };
        Ok(Contradictions { found, ended })
    }

    /// Whether the claim is true wherever the graph is.
    ///
    /// This runs the rules over the whole graph, and [`Self::contradictions`] does not.
    pub fn entails<T: Borrow<Triple>>(
        &self,
        claim: impl IntoIterator<Item = T>,
        options: &EntailmentOptions,
    ) -> Result<Entailment, QueryError> {
        let mut run = Run::new(self, options);
        run.bounds.limits.rows = Some(1);
        let (mut found, end) = contradictions::find(&run);
        if let Some(found) = found.pop() {
            return Ok(Entailment::Contradiction(Box::new(found)));
        }
        end?;
        Ok(if claims::follows(claim, &run)? {
            Entailment::Follows
        } else {
            Entailment::NotDerived
        })
    }
}

/// One question about some graphs, with one end for all its parts.
struct Run<'a> {
    dataset: &'a IndexedDataset,
    view: ReadView,
    graphs: Vec<TermId>,
    regime: Regime,
    datatypes: Datatypes,
    bounds: Bounds,
    token: CancellationToken,
}

impl<'a> Run<'a> {
    fn new(read: &IndexedRead<'a>, options: &EntailmentOptions) -> Self {
        let known = |name| graph_id(name, |term| read.dataset.terms.lookup(term));
        let mut graphs: Vec<_> = options.graphs.iter().filter_map(known).collect();
        graphs.sort_unstable();
        graphs.dedup();
        let always = match options.regime {
            Regime::Simple => Datatypes::NONE,
            Regime::Rdf | Regime::Rdfs => Datatypes::RDF,
        };
        let bounds = Bounds {
            limits: options.limits,
            cancellation: options.cancellation.clone(),
        };
        Self {
            dataset: read.dataset,
            view: read.view,
            graphs,
            regime: options.regime,
            datatypes: options.datatypes.and(always),
            token: bounds.token(),
            bounds,
        }
    }

    fn rows(
        &self,
        subject: Option<TermId>,
        predicate: Option<TermId>,
        object: Option<TermId>,
    ) -> impl Iterator<Item = quadstore::Quad> + '_ {
        self.graphs.iter().flat_map(move |&graph| {
            let graph = Graphs::One(graph);
            self.dataset
                .pattern(subject, predicate, object, graph, self.view)
        })
    }

    /// The different predicates, or the different objects of one predicate.
    fn different(&self, objects_of: Option<TermId>) -> Result<Vec<TermId>, QueryError> {
        let place = objects_of.map_or(Place::Predicate, |_| Place::Object);
        let mut found = HashSet::new();
        for &graph in &self.graphs {
            let graph = Graphs::One(graph);
            let counts = self
                .dataset
                .counts(None, objects_of, None, graph, place, self.view);
            if let Some(counts) = counts {
                found.extend(counts.map(|(id, _)| id));
                continue;
            }
            for row in self
                .dataset
                .pattern(None, objects_of, None, graph, self.view)
            {
                self.check()?;
                found.insert(objects_of.map_or(row.predicate, |_| row.object));
            }
        }
        let mut found: Vec<_> = found.into_iter().collect();
        found.sort_unstable();
        Ok(found)
    }

    fn term(&self, id: TermId) -> Term {
        let term = self.dataset.terms.term(id);
        term.expect("a row has the numbers of terms")
    }

    fn kept(&self, id: TermId) -> Kept<'_> {
        let kept = self.dataset.terms.kept(id);
        kept.expect("a row has the numbers of terms")
    }

    fn literal(&self, id: TermId) -> Literal {
        Literal::try_from(self.term(id)).expect("it was one")
    }

    /// What a term stands for. Only that of a literal can be known.
    fn reading(&self, id: TermId) -> Reading {
        let kept = self.kept(id);
        match kept.kind {
            Kind::Iri | Kind::Blank | Kind::Numbered | Kind::Triple => Reading::Unknown,
            _ => match without_language(&kept) {
                Some(literal) => self.datatypes.read(literal),
                None => self.datatypes.read(&self.literal(id)),
            },
        }
    }

    /// The datatype of a literal with a value that is too large to be held.
    fn own_datatypes(&self, id: TermId) -> Datatypes {
        let kept = self.kept(id);
        let own = without_language(&kept).and_then(|literal| self.datatypes.of_unknown(literal));
        own.into_iter().collect()
    }

    fn check(&self) -> Result<(), QueryError> {
        if self.token.is_cancelled() {
            return Err(self.bounds.error(QueryEvaluationError::Cancelled));
        }
        Ok(())
    }

    /// Fails if this much is more than there is room for.
    fn room(&self, count: usize, bytes_for_each: usize) -> Result<(), QueryError> {
        match self.bounds.limits.memory {
            Some(memory) if count > memory / bytes_for_each => {
                Err(self.bounds.error(QueryEvaluationError::MemoryLimit))
            },
            _ => Ok(()),
        }
    }

    fn close(
        &self,
        statements: &IndexedDataset,
        rules: &ValidatedRuleSet,
    ) -> Result<Closure, QueryError> {
        let options = EvalOptions {
            max_statements: self.bounds.limits.memory.map(|bytes| bytes / 150),
            cancellation: Some(self.token.clone()),
            ..EvalOptions::default()
        };
        let scope = RuleGraphScope::default();
        let closure = Closure::run(statements, rules, &scope, &options, None);
        closure.map_err(|error| match error {
            RuleEvalError::Cancelled => self.bounds.error(QueryEvaluationError::Cancelled),
            RuleEvalError::StatementLimit { .. } => {
                self.bounds.error(QueryEvaluationError::MemoryLimit)
            },
            error => QueryError::Evaluation(error.to_string()),
        })
    }
}

/// Any literal but one with a language, which always has a value.
fn without_language<'a>(kept: &Kept<'a>) -> Option<LiteralRef<'a>> {
    match kept.kind {
        Kind::Simple => Some(LiteralRef::new_simple_literal(kept.text)),
        Kind::Typed => {
            let datatype = NamedNodeRef::new_unchecked(kept.name);
            Some(LiteralRef::new_typed_literal(kept.text, datatype))
        },
        _ => None,
    }
}
