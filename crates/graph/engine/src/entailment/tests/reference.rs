//! The entailment patterns of RDF 1.2 Semantics one by one, tried on all statements again and again. A statement can have
//! any term in any place, which is what makes them complete.

use std::collections::{BTreeSet, HashMap, HashSet};

use oxrdf::{BlankNode, Literal, Term, TermRef, Triple};
use oxttl::TurtleParser;

use super::super::Regime;
use crate::values::{Datatype, Datatypes, Reading, Value};

const PREFIXES: &str = "
PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>
";

const RDF_AXIOMS: &str = "
rdf:type rdf:type rdf:Property . rdf:subject rdf:type rdf:Property . rdf:predicate rdf:type rdf:Property .
rdf:object rdf:type rdf:Property . rdf:reifies rdf:type rdf:Property . rdf:first rdf:type rdf:Property .
rdf:rest rdf:type rdf:Property . rdf:value rdf:type rdf:Property . rdf:nil rdf:type rdf:List .
";

const RDFS_AXIOMS: &str = "
rdf:type rdfs:domain rdfs:Resource . rdf:reifies rdfs:domain rdfs:Resource .
rdfs:domain rdfs:domain rdf:Property . rdfs:range rdfs:domain rdf:Property .
rdfs:subPropertyOf rdfs:domain rdf:Property . rdfs:subClassOf rdfs:domain rdfs:Class .
rdf:subject rdfs:domain rdf:Statement . rdf:predicate rdfs:domain rdf:Statement .
rdf:object rdfs:domain rdf:Statement . rdfs:member rdfs:domain rdfs:Resource .
rdf:first rdfs:domain rdf:List . rdf:rest rdfs:domain rdf:List .
rdfs:seeAlso rdfs:domain rdfs:Resource . rdfs:isDefinedBy rdfs:domain rdfs:Resource .
rdfs:comment rdfs:domain rdfs:Resource . rdfs:label rdfs:domain rdfs:Resource .
rdf:value rdfs:domain rdfs:Resource .
rdf:type rdfs:range rdfs:Class . rdf:reifies rdfs:range rdfs:Proposition .
rdfs:domain rdfs:range rdfs:Class . rdfs:range rdfs:range rdfs:Class .
rdfs:subPropertyOf rdfs:range rdf:Property . rdfs:subClassOf rdfs:range rdfs:Class .
rdf:subject rdfs:range rdfs:Resource . rdf:predicate rdfs:range rdfs:Resource .
rdf:object rdfs:range rdfs:Resource . rdfs:member rdfs:range rdfs:Resource .
rdf:first rdfs:range rdfs:Resource . rdf:rest rdfs:range rdf:List .
rdfs:seeAlso rdfs:range rdfs:Resource . rdfs:isDefinedBy rdfs:range rdfs:Resource .
rdfs:comment rdfs:range rdfs:Literal . rdfs:label rdfs:range rdfs:Literal .
rdf:value rdfs:range rdfs:Resource .
rdf:Alt rdfs:subClassOf rdfs:Container . rdf:Bag rdfs:subClassOf rdfs:Container .
rdf:Seq rdfs:subClassOf rdfs:Container .
rdfs:ContainerMembershipProperty rdfs:subClassOf rdf:Property .
rdfs:Proposition rdfs:subClassOf rdfs:Resource . rdfs:isDefinedBy rdfs:subPropertyOf rdfs:seeAlso .
rdfs:Datatype rdfs:subClassOf rdfs:Class .
";

/// Between any of the datatypes that the random graphs have, they show all that these share and do not share.
const VALUES: &str = r#"
"a", "", "a b", "0"^^xsd:integer, "1"^^xsd:integer, "-1"^^xsd:integer, "200"^^xsd:integer, "300"^^xsd:integer,
"-300"^^xsd:integer, "0.5"^^xsd:decimal, "0"^^xsd:double, true, "a"@en, "a"@en--ltr, "2000"^^xsd:gYear
"#;

/// One for each of the other datatypes, since a datatype can end up as one of its own members.
const OTHER_VALUES: &str = r#"
"P1M"^^xsd:yearMonthDuration, "P1D"^^xsd:dayTimeDuration, "2000-01-01T00:00:00Z"^^xsd:dateTimeStamp,
"2000-01-01"^^xsd:date, "00:00:00"^^xsd:time, "2000-01"^^xsd:gYearMonth, "--01-01"^^xsd:gMonthDay, "--01"^^xsd:gMonth,
"---01"^^xsd:gDay, "0"^^xsd:float, ""^^xsd:anyURI, ""^^xsd:hexBinary, ""^^xsd:base64Binary, ""^^rdf:XMLLiteral
"#;

/// These have the first numbers.
const WORDS: &str = "
rdf:type rdf:Property rdfs:Resource rdfs:Class rdfs:Datatype rdfs:Literal rdfs:Proposition rdfs:member
rdfs:ContainerMembershipProperty rdfs:subClassOf rdfs:subPropertyOf rdfs:domain rdfs:range
";
const TYPE: usize = 0;
const PROPERTY: usize = 1;
const RESOURCE: usize = 2;
const CLASS: usize = 3;
const DATATYPE: usize = 4;
const LITERAL: usize = 5;
const PROPOSITION: usize = 6;
const MEMBER: usize = 7;
const MEMBERSHIP: usize = 8;
const SUB_CLASS: usize = 9;
const SUB_PROPERTY: usize = 10;
const DOMAIN: usize = 11;
const RANGE: usize = 12;

pub fn turtle(text: &str) -> Vec<Triple> {
    let text = format!("{PREFIXES} PREFIX : <http://example.org/> {text}");
    let parser = TurtleParser::new().for_slice(&text);
    parser.map(|triple| triple.expect("right Turtle")).collect()
}

/// Terms with commas between them.
pub fn terms(list: &str) -> Vec<Term> {
    let triples = turtle(&format!("[] :is {list} ."));
    triples.into_iter().map(|triple| triple.object).collect()
}

/// Terms with spaces between them.
pub fn words(list: &str) -> Vec<Term> {
    terms(&Vec::from_iter(list.split_whitespace()).join(", "))
}

fn parts(triple: &Triple) -> [TermRef<'_>; 3] {
    [
        triple.subject.as_ref().into(),
        triple.predicate.as_ref().into(),
        triple.object.as_ref(),
    ]
}

/// The numbers of a subject, a predicate and an object.
type Fact = [usize; 3];

pub struct Reference {
    regime: Regime,
    datatypes: Datatypes,
    terms: Vec<Term>,
    numbers: HashMap<Term, usize>,
    /// All literals for the same value have the same number.
    values: HashMap<Value, usize>,
    /// Those of the triple terms.
    parts: HashMap<usize, Fact>,
    facts: HashSet<Fact>,
    is_ill_typed: bool,
}

impl Reference {
    /// Everything that follows from a graph, with what is always true of the terms in a claim.
    pub fn new(regime: Regime, datatypes: Datatypes, graph: &[Triple], claim: &[Triple]) -> Self {
        let always = match regime {
            Regime::Simple => Datatypes::NONE,
            Regime::Rdf | Regime::Rdfs => Datatypes::RDF,
        };
        let mut all = Self {
            regime,
            datatypes: datatypes.and(always),
            terms: Vec::new(),
            numbers: HashMap::new(),
            values: HashMap::new(),
            parts: HashMap::new(),
            facts: HashSet::new(),
            is_ill_typed: false,
        };
        for word in words(WORDS) {
            all.number(word.as_ref());
        }
        for triple in all.axioms(graph.iter().chain(claim)).iter().chain(graph) {
            let fact = parts(triple).map(|part| all.number(part));
            all.facts.insert(fact);
        }
        if regime != Regime::Simple {
            for value in terms(VALUES) {
                all.add_example(&value);
            }
        }
        all.is_ill_typed = graph.iter().any(|triple| all.has_ill_typed(triple));
        for triple in claim
            .iter()
            .filter(|triple| !all.has_ill_typed(triple))
            .collect::<Vec<_>>()
        {
            all.mention(triple);
        }
        all.close();
        all
    }

    fn axioms<'a>(&self, triples: impl Iterator<Item = &'a Triple>) -> Vec<Triple> {
        let mut members = BTreeSet::from(["rdf:_1".to_owned()]);
        for triple in triples {
            // A term is written with its whole IRI also inside of a triple term.
            for iri in triple.to_string().split(['<', '>']) {
                if let Some(number) =
                    iri.strip_prefix("http://www.w3.org/1999/02/22-rdf-syntax-ns#_")
                {
                    members.insert(format!("rdf:_{number}"));
                }
            }
        }
        let mut axioms = String::new();
        if self.regime != Regime::Simple {
            axioms.push_str(RDF_AXIOMS);
            for member in &members {
                axioms.push_str(&format!("{member} rdf:type rdf:Property ."));
            }
        }
        if self.regime == Regime::Rdfs {
            axioms.push_str(RDFS_AXIOMS);
            axioms.push_str("_:proposition rdf:type rdfs:Proposition .");
            for member in &members {
                axioms.push_str(&format!(
                    "{member} rdf:type rdfs:ContainerMembershipProperty ;
                        rdfs:domain rdfs:Resource ; rdfs:range rdfs:Resource ."
                ));
            }
            for datatype in self.datatypes.iter() {
                axioms.push_str(&format!("{} rdf:type rdfs:Datatype .", datatype.iri()));
            }
        }
        turtle(&axioms)
    }

    /// Adds a literal for the same value, if a recognized datatype has it.
    fn add_example(&mut self, value: &Term) {
        let Term::Literal(value) = value else {
            unreachable!("examples are literals");
        };
        let others = self.datatypes.iter();
        let others = others.map(|other| Literal::new_typed_literal(value.value(), other.iri()));
        let same = std::iter::once(value.clone()).chain(others).find(|other| {
            let same = Datatypes::ALL.read(other) == Datatypes::ALL.read(value);
            same && matches!(self.datatypes.read(other), Reading::Value(_))
        });
        if let Some(literal) = same {
            self.number(literal.as_ref().into());
        }
    }

    /// The IRIs and the literals of a claim stand for something. That its triple terms do is not known.
    fn mention(&mut self, triple: &Triple) {
        for part in parts(triple) {
            match part {
                TermRef::BlankNode(_) => {},
                TermRef::Triple(triple) => self.mention(triple),
                TermRef::NamedNode(_) | TermRef::Literal(_) => {
                    let number = self.number(part);
                    if self.regime == Regime::Rdfs {
                        self.facts.insert([number, TYPE, RESOURCE]);
                    }
                },
            }
        }
    }

    fn read(&self, literal: &Literal) -> Reading {
        let tagged = literal.language().is_some();
        let datatypes = if tagged {
            Datatypes::RDF
        } else {
            self.datatypes
        };
        datatypes.read(literal)
    }

    fn has_ill_typed(&self, triple: &Triple) -> bool {
        parts(triple).into_iter().any(|part| match part {
            TermRef::Literal(literal) => self.read(&literal.into_owned()) == Reading::IllTyped,
            TermRef::Triple(triple) => self.has_ill_typed(triple),
            TermRef::NamedNode(_) | TermRef::BlankNode(_) => false,
        })
    }

    fn known(&self, term: TermRef<'_>) -> Option<usize> {
        if let TermRef::Literal(literal) = term
            && let Reading::Value(value) = self.read(&literal.into_owned())
        {
            return self.values.get(&value).copied();
        }
        if let TermRef::Triple(triple) = term {
            let [subject, predicate, object] = parts(triple).map(|part| self.known(part));
            let parts = [subject?, predicate?, object?];
            let mut all = self.parts.iter();
            return all.find_map(|(number, others)| (*others == parts).then_some(*number));
        }
        self.numbers.get(&term.into_owned()).copied()
    }

    fn number(&mut self, term: TermRef<'_>) -> usize {
        if let TermRef::Triple(triple) = term {
            let _ = parts(triple).map(|part| self.number(part));
        }
        if let Some(known) = self.known(term) {
            return known;
        }
        let new = self.terms.len();
        self.terms.push(term.into_owned());
        self.numbers.insert(term.into_owned(), new);
        match term {
            TermRef::Literal(literal) => {
                let literal = literal.into_owned();
                let of = if let Reading::Value(value) = self.read(&literal) {
                    let all = self
                        .datatypes
                        .iter()
                        .filter(|datatype| datatype.has(&value));
                    let all = all.collect();
                    self.values.insert(value, new);
                    all
                } else {
                    let own = Datatype::from_iri(literal.datatype().as_str());
                    let own = own.filter(|own| self.datatypes.contains(*own));
                    Vec::from_iter(own)
                };
                if self.regime != Regime::Simple {
                    for datatype in of {
                        let datatype = self.number(datatype.iri().into());
                        self.facts.insert([new, TYPE, datatype]);
                    }
                }
            },
            TermRef::Triple(triple) => {
                let parts = parts(triple).map(|part| self.number(part));
                self.parts.insert(new, parts);
                if self.regime != Regime::Simple {
                    self.facts.insert([parts[1], TYPE, PROPERTY]);
                }
                if self.regime == Regime::Rdfs {
                    self.facts.insert([new, TYPE, PROPOSITION]);
                    self.facts.insert([parts[0], TYPE, RESOURCE]);
                    self.facts.insert([parts[2], TYPE, RESOURCE]);
                }
            },
            TermRef::NamedNode(_) | TermRef::BlankNode(_) => {},
        }
        new
    }

    fn datatype(&self, number: usize) -> Option<Datatype> {
        let Term::NamedNode(iri) = &self.terms[number] else {
            return None;
        };
        Datatype::from_iri(iri.as_str()).filter(|datatype| self.datatypes.contains(*datatype))
    }

    fn close(&mut self) {
        let recognized: Vec<_> = self.datatypes.iter().collect();
        let recognized = recognized
            .into_iter()
            .map(|one| (one, self.number(one.iri().into())));
        let recognized: Vec<_> = recognized.collect();
        while self.regime != Regime::Simple {
            let known: Vec<_> = self.facts.iter().copied().collect();
            let mut said_of = vec![Vec::new(); self.terms.len()];
            for &[subject, predicate, object] in &known {
                said_of[subject].push([predicate, object]);
            }
            for &[subject, predicate, object] in &known {
                self.facts.insert([predicate, TYPE, PROPERTY]);
                if predicate == TYPE
                    && let Some(part) = self.datatype(object)
                {
                    let whole = recognized
                        .iter()
                        .filter(|(whole, _)| part.is_part_of(*whole));
                    self.facts
                        .extend(whole.map(|(_, whole)| [subject, TYPE, *whole]));
                }
                if self.regime == Regime::Rdfs {
                    self.apply([subject, predicate, object], &said_of);
                }
            }
            if self.facts.len() == known.len() {
                break;
            }
        }
    }

    fn apply(&mut self, [subject, predicate, object]: Fact, said_of: &[Vec<[usize; 2]>]) {
        for thing in [subject, predicate, object] {
            self.facts.insert([thing, TYPE, RESOURCE]);
        }
        match (predicate, object) {
            (TYPE, CLASS) => self.facts.extend([
                [subject, SUB_CLASS, RESOURCE],
                [subject, SUB_CLASS, subject],
            ]),
            (TYPE, PROPERTY) => self.facts.extend([[subject, SUB_PROPERTY, subject]]),
            (TYPE, MEMBERSHIP) => self.facts.extend([[subject, SUB_PROPERTY, MEMBER]]),
            (TYPE, DATATYPE) => self.facts.extend([[subject, SUB_CLASS, LITERAL]]),
            _ => {},
        }
        for &[word, what] in &said_of[predicate] {
            self.facts.extend(match word {
                DOMAIN => Some([subject, TYPE, what]),
                RANGE => Some([object, TYPE, what]),
                SUB_PROPERTY => Some([subject, what, object]),
                _ => None,
            });
        }
        for &[word, what] in &said_of[object] {
            self.facts.extend(match (predicate, word) {
                (TYPE, SUB_CLASS) => Some([subject, TYPE, what]),
                (SUB_CLASS, SUB_CLASS) => Some([subject, SUB_CLASS, what]),
                (SUB_PROPERTY, SUB_PROPERTY) => Some([subject, SUB_PROPERTY, what]),
                _ => None,
            });
        }
    }

    pub fn is_consistent(&self) -> bool {
        let mut datatypes = HashMap::<usize, Vec<Datatype>>::new();
        for &[subject, predicate, object] in &self.facts {
            if predicate == TYPE
                && self.regime != Regime::Simple
                && let Some(datatype) = self.datatype(object)
            {
                datatypes.entry(subject).or_default().push(datatype);
            }
        }
        let values = [VALUES, OTHER_VALUES].map(terms).concat();
        let values = values.into_iter().map(|value| match value {
            Term::Literal(literal) => Datatypes::ALL.read(&literal),
            _ => unreachable!("examples are literals"),
        });
        let values: Vec<_> = values.collect();
        !self.is_ill_typed
            && datatypes.iter().all(|(thing, all)| {
                let has = |value: &Reading| match value {
                    Reading::Value(value) => all.iter().all(|datatype| datatype.has(value)),
                    _ => unreachable!("each example has a value"),
                };
                match &self.terms[*thing] {
                    Term::Literal(literal) if self.read(literal) != Reading::Unknown => {
                        has(&self.read(literal))
                    },
                    _ => values.iter().any(has),
                }
            })
    }

    /// Tries all statements for each one of the claim.
    pub fn follows(&self, claim: &[Triple]) -> bool {
        let is_ill_typed = claim.iter().any(|triple| self.has_ill_typed(triple));
        !is_ill_typed && self.fits(claim, &HashMap::new())
    }

    fn fits(&self, claim: &[Triple], blanks: &HashMap<BlankNode, usize>) -> bool {
        let Some((first, rest)) = claim.split_first() else {
            return true;
        };
        self.facts.iter().any(|fact| {
            let mut blanks = blanks.clone();
            self.matches(first, fact, &mut blanks) && self.fits(rest, &blanks)
        })
    }

    fn matches(
        &self,
        triple: &Triple,
        fact: &Fact,
        blanks: &mut HashMap<BlankNode, usize>,
    ) -> bool {
        let mut pairs = parts(triple).into_iter().zip(fact);
        pairs.all(|(part, &number)| match part {
            TermRef::BlankNode(node) => {
                *blanks.entry(node.into_owned()).or_insert(number) == number
            },
            TermRef::Triple(triple) => {
                let parts = self.parts.get(&number);
                parts.is_some_and(|parts| self.matches(triple, parts, blanks))
            },
            _ => self.known(part) == Some(number),
        })
    }

    /// All facts that a graph can state, with a blank node for a subject that is neither an IRI nor one itself.
    pub fn statements(&self) -> Vec<Triple> {
        let facts: BTreeSet<_> = self.facts.iter().collect();
        let statements = facts
            .into_iter()
            .filter_map(|&[subject, predicate, object]| {
                let Term::NamedNode(predicate) = &self.terms[predicate] else {
                    return None;
                };
                let object = self.terms[object].clone();
                Some(match &self.terms[subject] {
                    Term::NamedNode(subject) => {
                        Triple::new(subject.clone(), predicate.clone(), object)
                    },
                    Term::BlankNode(subject) => {
                        Triple::new(subject.clone(), predicate.clone(), object)
                    },
                    _ => Triple::new(BlankNode::default(), predicate.clone(), object),
                })
            });
        statements.collect()
    }
}
