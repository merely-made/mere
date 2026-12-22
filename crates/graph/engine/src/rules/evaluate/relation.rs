use std::collections::HashMap;

use oxrdf::{NamedNode, NamedOrBlankNode, Term, Triple};

use super::super::WORKING;
use super::Supports;

type Rows = Vec<usize>;

#[derive(Clone, Default)]
pub(super) struct Relation {
    rows: Vec<(Triple, Supports)>,
    ids: HashMap<Triple, usize>,
    subjects: HashMap<NamedOrBlankNode, Rows>,
    objects: HashMap<Term, Rows>,
    predicates: HashMap<NamedNode, Predicate>,
}

#[derive(Clone, Default)]
struct Predicate {
    all: Rows,
    subjects: HashMap<NamedOrBlankNode, Rows>,
    objects: HashMap<Term, Rows>,
}

impl Relation {
    pub fn insert(&mut self, triple: Triple, support: Vec<usize>) -> bool {
        if let Some(&id) = self.ids.get(&triple) {
            return self.rows[id].1.insert(support);
        }
        let id = self.rows.len();
        let mut supports = Supports::default();
        supports.insert(support);
        push(&mut self.subjects, &triple.subject, id);
        push(&mut self.objects, &triple.object, id);
        let predicate = self.predicates.entry(triple.predicate.clone()).or_default();
        predicate.all.push(id);
        push(&mut predicate.subjects, &triple.subject, id);
        push(&mut predicate.objects, &triple.object, id);
        self.ids.insert(triple.clone(), id);
        self.rows.push((triple, supports));
        true
    }

    /// A pattern that names no predicate does not see working triples.
    pub fn matching<'a>(
        &'a self,
        subject: Option<&Term>,
        predicate: Option<&NamedNode>,
        object: Option<&Term>,
    ) -> Box<dyn Iterator<Item = (&'a Triple, &'a Supports)> + 'a> {
        let subject = match subject.map(|term| NamedOrBlankNode::try_from(term.clone())) {
            Some(Err(_)) => return Box::new(std::iter::empty()),
            Some(Ok(subject)) => Some(subject),
            None => None,
        };
        let (all, subjects, objects) = match predicate {
            Some(predicate) => match self.predicates.get(predicate) {
                Some(rows) => (Some(&rows.all), &rows.subjects, &rows.objects),
                None => return Box::new(std::iter::empty()),
            },
            None => (None, &self.subjects, &self.objects),
        };
        let candidates =
            match (subject, object) {
                (Some(subject), None) => subjects.get(&subject),
                (None, Some(object)) => objects.get(object),
                (Some(subject), Some(object)) => subjects
                    .get(&subject)
                    .zip(objects.get(object))
                    .map(|(left, right)| {
                        if left.len() < right.len() {
                            left
                        } else {
                            right
                        }
                    }),
                (None, None) => match all {
                    Some(all) => Some(all),
                    None => {
                        let rows = self.rows.iter().map(|(triple, rows)| (triple, rows));
                        return Box::new(rows.filter(|(triple, _)| !working(triple)));
                    },
                },
            };
        let named = predicate.is_some();
        Box::new(candidates.into_iter().flatten().filter_map(move |&id| {
            let (triple, supports) = &self.rows[id];
            (named || !working(triple)).then_some((triple, supports))
        }))
    }
}

fn working(triple: &Triple) -> bool {
    triple.predicate.as_str().starts_with(WORKING)
}

fn push<K: Clone + Eq + std::hash::Hash>(index: &mut HashMap<K, Rows>, key: &K, id: usize) {
    if let Some(rows) = index.get_mut(key) {
        rows.push(id);
    } else {
        index.insert(key.clone(), vec![id]);
    }
}
