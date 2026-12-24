use std::collections::HashMap;
use std::collections::hash_map::Entry;

use oxrdf::vocab::{rdf, rdfs};
use oxrdf::{BlankNode, GraphName, Literal, NamedNode, NamedNodeRef, Quad, Term, TermRef, Triple};

use super::{Regime, Run};
use crate::dataset::IndexedDataset;
use crate::values::{Datatypes, Reading, Value, samples};

const OURS: &str = "urn:mere:";

/// The parts of a triple term. The rules do not see statements with these.
pub(super) const PARTS: [NamedNodeRef<'_>; 3] = [
    NamedNodeRef::new_unchecked("urn:mere:sparql-rl:working:subject"),
    NamedNodeRef::new_unchecked("urn:mere:sparql-rl:working:predicate"),
    NamedNodeRef::new_unchecked("urn:mere:sparql-rl:working:object"),
];

/// Between two datatypes, if the second has all values of the first.
const PART_OF: NamedNodeRef<'_> = NamedNodeRef::new_unchecked("urn:mere:entailment:part-of");

const PROPOSITION: NamedNodeRef<'_> =
    NamedNodeRef::new_unchecked("http://www.w3.org/2000/01/rdf-schema#Proposition");
const REIFIES: NamedNodeRef<'_> =
    NamedNodeRef::new_unchecked("http://www.w3.org/1999/02/22-rdf-syntax-ns#reifies");
const MEMBERSHIP: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#_";

pub(super) type Statement = [NamedNode; 3];

/// A graph for the rules to read. No rule can state something about a literal or a triple term, or use a blank node
/// as a predicate, so each of these has a name here. Literals for the same value have the same one.
pub(super) struct Names {
    regime: Regime,
    datatypes: Datatypes,
    given: HashMap<Thing, NamedNode>,
    count: usize,
    /// What was stated, and what RDF says about the named things, each with the row that it comes from.
    pub(super) statements: Vec<(Statement, Option<quadstore::Quad>)>,
    row: Option<quadstore::Quad>,
    /// Values that are there without being mentioned, each with a literal for it.
    pub(super) samples: Vec<(NamedNode, Literal, Value)>,
    /// Things that are there without being mentioned. All that is known of each is true of the term beside it too.
    pub(super) general: Vec<(NamedNode, Term)>,
}

#[derive(PartialEq, Eq, Hash)]
enum Thing {
    Iri(NamedNode),
    Blank(BlankNode),
    Value(Value),
    /// Its value is not known.
    Literal(Literal),
    Triple(Statement),
}

impl Names {
    pub(super) fn new(run: &Run<'_>) -> Self {
        let mut names = Self {
            regime: run.regime,
            datatypes: run.datatypes,
            given: HashMap::new(),
            count: 0,
            statements: Vec::new(),
            row: None,
            samples: Vec::new(),
            general: Vec::new(),
        };
        if run.regime == Regime::Simple {
            return names;
        }
        for sample in samples() {
            let Reading::Value(value) = Datatypes::ALL.read(&sample) else {
                unreachable!("each sample has a value");
            };
            if let Some(literal) = names.written(&value, sample) {
                let name = names.thing(Thing::Value(value.clone()));
                names.samples.push((name, literal, value));
            }
        }
        for part in run.datatypes.iter() {
            let others = run.datatypes.without(part);
            for whole in others.iter().filter(|whole| part.is_part_of(*whole)) {
                names.state([part.iri(), PART_OF, whole.iri()]);
            }
        }
        if run.regime == Regime::Rdfs {
            names.describe_schema();
        }
        names
    }

    /// What RDF Schema 1.2 has beside the rules of 1.1, and one thing of each kind that is always there.
    fn describe_schema(&mut self) {
        for datatype in self.datatypes.iter() {
            self.state([datatype.iri(), rdf::TYPE, rdfs::DATATYPE]);
        }
        self.state([REIFIES, rdfs::DOMAIN, rdfs::RESOURCE]);
        self.state([REIFIES, rdfs::RANGE, PROPOSITION]);
        // Some number that nobody uses.
        let member = NamedNode::new_unchecked(format!("{MEMBERSHIP}{}", u128::MAX));
        let proposition = Triple::new(rdf::TYPE, rdf::TYPE, rdf::PROPERTY);
        for (name, class, example) in [
            (None, rdfs::RESOURCE, rdfs::RESOURCE.into()),
            (
                Some(member),
                rdfs::CONTAINER_MEMBERSHIP_PROPERTY,
                NamedNode::new_unchecked(format!("{MEMBERSHIP}1")).into(),
            ),
            (None, PROPOSITION, Term::from(proposition)),
        ] {
            let name = name.unwrap_or_else(|| self.made_up());
            self.state([name.as_ref(), rdf::TYPE, class]);
            self.general.push((name, example));
        }
    }

    /// A literal of a recognized datatype for the value of a sample.
    fn written(&self, value: &Value, sample: Literal) -> Option<Literal> {
        let same =
            |literal: &Literal| self.datatypes.read(literal) == Reading::Value(value.clone());
        let text = sample.value().to_owned();
        let others = self.datatypes.iter();
        let others = others.map(|other| Literal::new_typed_literal(text.as_str(), other.iri()));
        std::iter::once(sample).chain(others).find(same)
    }

    fn made_up(&mut self) -> NamedNode {
        self.count += 1;
        NamedNode::new_unchecked(format!("{OURS}entailment:{}", self.count))
    }

    pub(super) fn state(&mut self, statement: [NamedNodeRef<'_>; 3]) {
        let statement = statement.map(NamedNodeRef::into_owned);
        self.statements.push((statement, self.row));
    }

    /// States one that stands for all rows with the same predicate, or with the same object too.
    pub(super) fn state_like(
        &mut self,
        run: &Run<'_>,
        row: quadstore::Quad,
        same_object: bool,
    ) -> Statement {
        self.row = Some(row);
        let subject = self.made_up();
        let predicate = self.name(run.term(row.predicate).as_ref());
        let object = if same_object {
            self.name(run.term(row.object).as_ref())
        } else {
            self.made_up()
        };
        self.state([subject.as_ref(), predicate.as_ref(), object.as_ref()]);
        self.row = None;
        [subject, predicate, object]
    }

    pub(super) fn state_row(&mut self, run: &Run<'_>, row: quadstore::Quad) -> Statement {
        self.row = Some(row);
        let terms = [row.subject, row.predicate, row.object].map(|id| run.term(id));
        let statement = terms.map(|term| self.name(term.as_ref()));
        self.state(statement.each_ref().map(NamedNode::as_ref));
        self.row = None;
        statement
    }

    pub(super) fn name(&mut self, term: TermRef<'_>) -> NamedNode {
        let thing = match term {
            TermRef::NamedNode(iri) if is_ours(iri) => Thing::Iri(iri.into_owned()),
            TermRef::NamedNode(iri) => {
                if self.regime == Regime::Rdf && is_membership(iri) {
                    self.state([iri, rdf::TYPE, rdf::PROPERTY]);
                }
                return iri.into_owned();
            },
            TermRef::BlankNode(node) => Thing::Blank(node.into_owned()),
            TermRef::Literal(literal) => match self.datatypes.read(literal) {
                Reading::Value(value) => Thing::Value(value),
                Reading::IllTyped | Reading::Unknown => Thing::Literal(literal.into_owned()),
            },
            TermRef::Triple(triple) => {
                let triple = triple.as_ref();
                let parts = [
                    triple.subject.into(),
                    triple.predicate.into(),
                    triple.object,
                ];
                Thing::Triple(parts.map(|part| self.name(part)))
            },
        };
        self.thing(thing)
    }

    /// The name of a triple term, if the graph has it.
    pub(super) fn known(&self, parts: Statement) -> Option<NamedNode> {
        self.given.get(&Thing::Triple(parts)).cloned()
    }

    fn thing(&mut self, thing: Thing) -> NamedNode {
        let slot = match self.given.entry(thing) {
            Entry::Occupied(known) => return known.get().clone(),
            Entry::Vacant(slot) => slot,
        };
        self.count += 1;
        let name = NamedNode::new_unchecked(format!("{OURS}entailment:{}", self.count));
        let mut facts: Vec<[NamedNodeRef<'_>; 3]> = Vec::new();
        let is = name.as_ref();
        if let Thing::Triple(parts) = slot.key() {
            let parts = PARTS.into_iter().zip(parts);
            facts.extend(parts.map(|(place, part)| [is, place, part.as_ref()]));
        }
        match slot.key() {
            _ if self.regime == Regime::Simple => {},
            Thing::Value(value) => {
                let its = self.datatypes.iter().filter(|datatype| datatype.has(value));
                facts.extend(its.map(|datatype| [is, rdf::TYPE, datatype.iri()]));
            },
            Thing::Literal(literal) => {
                let own = self.datatypes.of_unknown(literal);
                facts.extend(own.map(|datatype| [is, rdf::TYPE, datatype.iri()]));
            },
            Thing::Triple([subject, predicate, object]) => {
                facts.push([predicate.as_ref(), rdf::TYPE, rdf::PROPERTY]);
                if self.regime == Regime::Rdfs {
                    facts.push([is, rdf::TYPE, PROPOSITION]);
                    facts.push([subject.as_ref(), rdf::TYPE, rdfs::RESOURCE]);
                    facts.push([object.as_ref(), rdf::TYPE, rdfs::RESOURCE]);
                }
            },
            Thing::Iri(_) | Thing::Blank(_) => {},
        }
        let facts = facts
            .into_iter()
            .map(|fact| fact.map(NamedNodeRef::into_owned));
        let row = self.row;
        self.statements.extend(facts.map(|fact| (fact, row)));
        slot.insert(name).clone()
    }

    pub(super) fn quads(&self) -> impl Iterator<Item = (Quad, bool)> + '_ {
        self.statements.iter().map(|(statement, _)| {
            let [subject, predicate, object] = statement.clone();
            (
                Quad::new(subject, predicate, object, GraphName::DefaultGraph),
                true,
            )
        })
    }

    pub(super) fn dataset(&self) -> IndexedDataset {
        IndexedDataset::from_quads(self.quads())
    }
}

/// Whether it can be a name from here.
pub(super) fn is_ours(iri: NamedNodeRef<'_>) -> bool {
    iri.as_str().starts_with(OURS)
}

/// Whether it is `rdf:_1`, `rdf:_2` or another of these.
pub(super) fn is_membership(iri: NamedNodeRef<'_>) -> bool {
    let number = iri.as_str().strip_prefix(MEMBERSHIP);
    number.is_some_and(|number| {
        let digits = number.bytes().all(|byte| byte.is_ascii_digit());
        digits && !number.is_empty() && !number.starts_with('0')
    })
}
