use std::collections::{HashMap, HashSet};
use std::fmt::Write;

use oxrdf::{GraphName, NamedNode, NamedOrBlankNode, Quad, Term, Triple};

use crate::dataset::{self, Kept, Kind, TermId, graph_id};
use crate::rules::WORKING;

/// For keys made of our own numbers, which nobody outside can choose to collide.
pub(super) type IdMap<K, V> = HashMap<K, V, foldhash::fast::RandomState>;
pub(super) type IdSet<K> = HashSet<K, foldhash::fast::RandomState>;

pub(super) type Id = u32;
/// No term has this number.
pub(super) const DEFAULT_GRAPH: Id = TermId::DEFAULT_GRAPH.as_u32();
pub(super) const UNBOUND: Id = Id::MAX;

/// What the rules ask about a term over and over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sort {
    Unread,
    Iri,
    /// An IRI that makes the statements with this predicate working ones.
    Working,
    Blank,
    Literal,
    Triple,
}

/// The terms of a dataset under the numbers that they have there, and after them those that only the rules know.
#[derive(Clone, Debug)]
pub(super) struct Terms {
    all: dataset::Terms,
    /// By number.
    sorts: Vec<Sort>,
}

impl Terms {
    pub fn of(dataset: &dataset::Terms) -> Self {
        Self {
            all: dataset.clone(),
            sorts: vec![Sort::Unread; dataset.len() + 1],
        }
    }

    /// The highest number.
    pub fn len(&self) -> usize {
        self.all.len()
    }

    /// Notes the sorts of a term and of those in it. `new` gets each that had none.
    pub fn read(&mut self, id: Id, new: &mut impl FnMut(Id)) {
        if self.sorts[id as usize] != Sort::Unread {
            return;
        }
        self.sorts[id as usize] = self.look(id);
        new(id);
        for part in self.parts(id).into_iter().flatten() {
            self.read(part, new);
        }
    }

    fn look(&self, id: Id) -> Sort {
        let Kept { kind, name, text } = self.kept(id);
        match kind {
            Kind::Iri => {
                let working = match WORKING.strip_prefix(name) {
                    Some(rest) => text.starts_with(rest),
                    None => name.starts_with(WORKING),
                };
                if working { Sort::Working } else { Sort::Iri }
            },
            Kind::Blank | Kind::Numbered => Sort::Blank,
            Kind::Triple => Sort::Triple,
            _ => Sort::Literal,
        }
    }

    pub fn sort(&self, id: Id) -> Sort {
        match self.sorts[id as usize] {
            Sort::Unread => self.look(id),
            sort => sort,
        }
    }

    pub fn intern(&mut self, term: impl Into<Term>) -> Id {
        let id = self.all.intern(term).as_u32();
        self.sorts.resize(self.all.len() + 1, Sort::Unread);
        self.read(id, &mut |_| {});
        id
    }

    pub fn intern_graph(&mut self, name: &GraphName) -> Id {
        let id = graph_id(name, |term| Some(self.all.intern(term)));
        self.sorts.resize(self.all.len() + 1, Sort::Unread);
        id.expect("every name gets a number").as_u32()
    }

    pub fn intern_triple(&mut self, triple: &Triple) -> [Id; 3] {
        [
            self.intern(triple.subject.clone()),
            self.intern(triple.predicate.clone()),
            self.intern(triple.object.clone()),
        ]
    }

    pub fn intern_quoted(&mut self, parts: [Id; 3]) -> Option<Id> {
        if let Some(id) = self.quoted(parts) {
            return Some(id);
        }
        let triple = self.triple(parts)?;
        Some(self.intern(Term::from(triple)))
    }

    /// Gives the number that a term has in `dataset`. These began as a copy of that, which is still as it was, and
    /// gets the new terms that are asked for.
    pub fn numbers_in<'a>(&'a self, dataset: &'a mut dataset::Terms) -> impl FnMut(Id) -> TermId {
        let known = dataset.len();
        let mut new = IdMap::default();
        move |id| {
            if id as usize <= known || id == DEFAULT_GRAPH {
                return number(id);
            }
            let term = || dataset.intern(self.term(id));
            *new.entry(id).or_insert_with(term)
        }
    }

    pub fn get(&self, term: impl Into<Term>) -> Option<Id> {
        self.all.lookup(term).map(TermId::as_u32)
    }

    pub fn get_graph(&self, name: &GraphName) -> Option<Id> {
        graph_id(name, |term| self.all.lookup(term)).map(TermId::as_u32)
    }

    pub fn get_statement(&self, quad: &Quad) -> Option<[Id; 3]> {
        Some([
            self.get(quad.subject.clone())?,
            self.get(quad.predicate.clone())?,
            self.get(quad.object.clone())?,
        ])
    }

    pub fn quoted(&self, parts: [Id; 3]) -> Option<Id> {
        self.all
            .lookup_triple(parts.map(number))
            .map(TermId::as_u32)
    }

    pub fn parts(&self, id: Id) -> Option<[Id; 3]> {
        (self.sort(id) == Sort::Triple).then(|| self.kept(id).parts())
    }

    pub fn kept(&self, id: Id) -> Kept<'_> {
        self.all.kept(number(id)).expect("a term has its number")
    }

    pub fn term(&self, id: Id) -> Term {
        self.all.term(number(id)).expect("a term has its number")
    }

    pub fn graph(&self, id: Id) -> GraphName {
        match id {
            DEFAULT_GRAPH => GraphName::DefaultGraph,
            id => NamedOrBlankNode::try_from(self.term(id))
                .expect("graphs have IRIs or blank nodes as names")
                .into(),
        }
    }

    /// `None` when the terms cannot stand in these positions of a triple.
    pub fn triple(&self, [subject, predicate, object]: [Id; 3]) -> Option<Triple> {
        Some(Triple::new(
            NamedOrBlankNode::try_from(self.term(subject)).ok()?,
            NamedNode::try_from(self.term(predicate)).ok()?,
            self.term(object),
        ))
    }

    pub fn is_statement(&self, [subject, predicate, _]: [Id; 3]) -> bool {
        let is_iri = |sort: Sort| matches!(sort, Sort::Iri | Sort::Working);
        let subject = self.sort(subject);
        (is_iri(subject) || subject == Sort::Blank) && is_iri(self.sort(predicate))
    }

    /// Whether the statements with this predicate are working ones.
    pub fn is_working(&self, predicate: Id) -> bool {
        self.sort(predicate) == Sort::Working
    }

    /// Writes a term as it is in N-Triples.
    pub fn write(&self, id: Id, text: &mut String) {
        let kept = self.kept(id);
        let written = match (kept.kind, kept.literal()) {
            (Kind::Iri, _) => write!(text, "<{}{}>", kept.name, kept.text),
            (_, Some(literal)) => write!(text, "{}", literal.into_owned()),
            _ => write!(text, "{}", self.term(id)),
        };
        written.expect("writing to a String");
    }
}

fn number(id: Id) -> TermId {
    TermId::from_u32(id).expect("numbers begin at 1")
}
