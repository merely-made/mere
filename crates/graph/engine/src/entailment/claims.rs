use std::borrow::Borrow;
use std::collections::{BTreeMap, HashMap};

use oxrdf::vocab::{rdf, rdfs};
use oxrdf::{BlankNode, NamedNode, Term, Triple, Variable};
use quadstore::{Quad, TermId};
use spareval::{QueryEvaluator, QueryResults};
use spargebra::Query;
use spargebra::algebra::QueryExpression;
use spargebra::term::{TermPattern, TriplePattern};

use super::names::{Names, PARTS};
use super::vocabulary::rules;
use super::{Regime, Run};
use crate::dataset::{IndexedDataset, ReadView, View};
use crate::query::QueryError;
use crate::values::Reading;

/// Whether the statements of a claim follow from a graph that does not contradict itself.
pub(super) fn follows<T: Borrow<Triple>>(
    claim: impl IntoIterator<Item = T>,
    run: &Run<'_>,
) -> Result<bool, QueryError> {
    let mut names = Names::new(run);
    for row in run.rows(None, None, None) {
        run.check()?;
        run.room(names.statements.len(), 200)?;
        names.state_row(run, row);
    }
    let mut claimed = Claim::default();
    for triple in claim {
        run.check()?;
        if claimed.add(triple.borrow(), &mut names, run).is_none() {
            return Ok(false);
        }
    }
    let mut graph = names.dataset();
    if let Some(rules) = rules(run.regime) {
        let closure = run.close(&graph, rules)?;
        let concluded = closure.quads().map(|quad| (quad, true));
        graph = IndexedDataset::from_quads(names.quads().chain(concluded));
    }
    if !claimed.names.iter().all(|statement| has(&graph, statement)) {
        return Ok(false);
    }
    for patterns in claimed.groups() {
        let ask = Query::Ask(spargebra::query::AskQuery {
            dataset: None,
            expression: QueryExpression::Bgp { patterns },
            base_iri: None,
        });
        let mut evaluator = QueryEvaluator::new().with_cancellation_token(run.token.clone());
        if let Some(bytes) = run.bounds.limits.memory {
            evaluator = evaluator.with_memory_limit(bytes);
        }
        let answer = evaluator.prepare(&ask).execute(graph.read(View::Live));
        let answer = answer.map_err(|error| run.bounds.error(error))?;
        if !matches!(answer, QueryResults::Boolean(true)) {
            return Ok(false);
        }
    }
    Ok(true)
}

fn has(graph: &IndexedDataset, statement: &[NamedNode; 3]) -> bool {
    let [subject, predicate, object] = statement
        .each_ref()
        .map(|name| graph.terms.lookup(name.clone()));
    let row = subject.zip(predicate).zip(object);
    row.is_some_and(|((subject, predicate), object)| {
        let row = Quad {
            subject,
            predicate,
            object,
            graph: TermId::DEFAULT_GRAPH,
        };
        graph.contains_row(&row, ReadView::Asserted(View::Live))
    })
}

/// The statements of a claim, over names. A blank node is open: it can be anything that fits.
#[derive(Default)]
struct Claim {
    names: Vec<[NamedNode; 3]>,
    open: Vec<[Part; 3]>,
    blanks: HashMap<BlankNode, usize>,
    /// For each open part another one that a statement has together with it, or itself.
    beside: Vec<usize>,
}

#[derive(Clone)]
enum Part {
    Name(NamedNode),
    Open(usize),
}

impl Claim {
    /// Nothing if no graph can have this statement without contradicting itself.
    fn add(&mut self, triple: &Triple, names: &mut Names, run: &Run<'_>) -> Option<()> {
        let parts = self.parts(triple, names, run)?;
        self.push(parts);
        Some(())
    }

    fn parts(&mut self, triple: &Triple, names: &mut Names, run: &Run<'_>) -> Option<[Part; 3]> {
        Some([
            self.part(triple.subject.clone().into(), names, run)?,
            self.part(triple.predicate.clone().into(), names, run)?,
            self.part(triple.object.clone(), names, run)?,
        ])
    }

    fn part(&mut self, term: Term, names: &mut Names, run: &Run<'_>) -> Option<Part> {
        match term {
            Term::BlankNode(node) => {
                if let Some(&known) = self.blanks.get(&node.clone()) {
                    return Some(Part::Open(known));
                }
                let new = self.open();
                self.blanks.insert(node.clone(), new);
                return Some(Part::Open(new));
            },
            Term::Triple(triple) => {
                let parts = self.parts(&triple, names, run)?;
                if let [
                    Part::Name(subject),
                    Part::Name(predicate),
                    Part::Name(object),
                ] = &parts
                {
                    let parts = [subject, predicate, object].map(NamedNode::clone);
                    return names.known(parts).map(Part::Name);
                }
                let whole = self.open();
                for (place, part) in PARTS.into_iter().zip(parts) {
                    self.push([Part::Open(whole), Part::Name(place), part]);
                }
                return Some(Part::Open(whole));
            },
            Term::Literal(literal) if run.datatypes.read(&literal) == Reading::IllTyped => {
                return None;
            },
            Term::NamedNode(_) | Term::Literal(_) => {},
        }
        let name = names.name(term);
        if run.regime == Regime::Rdfs {
            names.state([name.clone(), rdf::TYPE, rdfs::RESOURCE]);
        }
        Some(Part::Name(name))
    }

    fn open(&mut self) -> usize {
        self.beside.push(self.beside.len());
        self.beside.len() - 1
    }

    fn push(&mut self, parts: [Part; 3]) {
        if let [
            Part::Name(subject),
            Part::Name(predicate),
            Part::Name(object),
        ] = &parts
        {
            let parts = [subject, predicate, object].map(NamedNode::clone);
            self.names.push(parts);
            return;
        }
        let mut open = parts.iter().filter_map(|part| match part {
            Part::Open(open) => Some(*open),
            Part::Name(_) => None,
        });
        if let (Some(one), Some(other)) = (open.next(), open.next()) {
            let (one, other) = (self.group(one), self.group(other));
            self.beside[one] = other;
        }
        self.open.push(parts);
    }

    /// One open part for all that hang together with this one.
    fn group(&mut self, mut open: usize) -> usize {
        while self.beside[open] != open {
            self.beside[open] = self.beside[self.beside[open]];
            open = self.beside[open];
        }
        open
    }

    /// The statements with open parts, those together that share some.
    fn groups(mut self) -> impl Iterator<Item = Vec<TriplePattern>> {
        let mut groups = BTreeMap::<usize, Vec<TriplePattern>>::new();
        for parts in std::mem::take(&mut self.open) {
            let open = parts.iter().find_map(|part| match part {
                Part::Open(open) => Some(*open),
                Part::Name(_) => None,
            });
            let group = self.group(open.expect("it has an open part"));
            let [subject, predicate, object] = parts;
            let Part::Name(predicate) = predicate else {
                unreachable!("a predicate is an IRI");
            };
            let pattern = TriplePattern {
                subject: subject.into(),
                predicate: predicate.into(),
                object: object.into(),
            };
            groups.entry(group).or_default().push(pattern);
        }
        groups.into_values()
    }
}

impl From<Part> for TermPattern {
    fn from(part: Part) -> Self {
        match part {
            Part::Name(name) => name.into(),
            Part::Open(open) => Variable::new_unchecked(format!("open{open}")).into(),
        }
    }
}
