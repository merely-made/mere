use std::collections::HashMap;

use oxrdf::{NamedNode, NamedOrBlankNode, Quad, Term, Triple};

/// For keys made of our own numbers, which nobody outside can choose to collide.
pub(super) type IdMap<K, V> = HashMap<K, V, foldhash::fast::RandomState>;
pub(super) type IdSet<K> = std::collections::HashSet<K, foldhash::fast::RandomState>;

pub(super) type Id = u32;
pub(super) const UNBOUND: Id = Id::MAX;

/// Every term one closure reads or makes, by number.
#[derive(Clone, Debug, Default)]
pub(super) struct Terms {
    ids: HashMap<Term, Id>,
    terms: Vec<Term>,
    /// The parts of each triple term, so a quoted pattern matches by number.
    parts: IdMap<Id, [Id; 3]>,
    quoted: IdMap<[Id; 3], Id>,
}

impl Terms {
    pub fn intern(&mut self, term: &Term) -> Id {
        if let Some(&id) = self.ids.get(term) {
            return id;
        }
        let parts = if let Term::Triple(triple) = term {
            Some(self.intern_triple(triple))
        } else {
            None
        };
        let id = Id::try_from(self.terms.len()).expect("fewer than 2^32 terms");
        self.ids.insert(term.clone(), id);
        self.terms.push(term.clone());
        if let Some(parts) = parts {
            self.parts.insert(id, parts);
            self.quoted.insert(parts, id);
        }
        id
    }

    pub fn intern_triple(&mut self, triple: &Triple) -> [Id; 3] {
        [
            self.intern(&triple.subject.clone().into()),
            self.intern(&triple.predicate.clone().into()),
            self.intern(&triple.object),
        ]
    }

    pub fn intern_quoted(&mut self, parts: [Id; 3]) -> Option<Id> {
        if let Some(&id) = self.quoted.get(&parts) {
            return Some(id);
        }
        let triple = self.triple(parts)?;
        Some(self.intern(&triple.into()))
    }

    pub fn get(&self, term: &Term) -> Option<Id> {
        self.ids.get(term).copied()
    }

    pub fn get_statement(&self, quad: &Quad) -> Option<[Id; 3]> {
        Some([
            self.get(&quad.subject.clone().into())?,
            self.get(&quad.predicate.clone().into())?,
            self.get(&quad.object)?,
        ])
    }

    pub fn quoted(&self, parts: [Id; 3]) -> Option<Id> {
        self.quoted.get(&parts).copied()
    }

    pub fn parts(&self, id: Id) -> Option<[Id; 3]> {
        self.parts.get(&id).copied()
    }

    pub fn term(&self, id: Id) -> &Term {
        &self.terms[id as usize]
    }

    /// `None` when the terms cannot stand in these positions of a triple.
    pub fn triple(&self, [subject, predicate, object]: [Id; 3]) -> Option<Triple> {
        Some(Triple::new(
            NamedOrBlankNode::try_from(self.term(subject).clone()).ok()?,
            NamedNode::try_from(self.term(predicate).clone()).ok()?,
            self.term(object).clone(),
        ))
    }

    pub fn is_statement(&self, [subject, predicate, _]: [Id; 3]) -> bool {
        matches!(self.term(subject), Term::NamedNode(_) | Term::BlankNode(_))
            && matches!(self.term(predicate), Term::NamedNode(_))
    }
}
