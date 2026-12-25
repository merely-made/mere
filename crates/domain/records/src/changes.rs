//! Checking the records a save changes, instead of everything a domain holds.

use crate::keyed::{Merging, Records, Vocabulary, canonical};
use crate::{Held, HeldResource, HeldStatement, record_of};
use mere::model::{
    PersistedResourceRecord, RESOURCE_CLASSIFICATIONS, RESOURCE_PROPERTIES, ResourceNode,
};
use mere::session::SessionGraph;
use petgraph::visit::EdgeRef;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

/// How often a check may ask to see more.
pub const MOST_ROUNDS: usize = 4;

/// A resource with the statements that leave it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shown {
    pub record: PersistedResourceRecord,
    pub statements: Vec<HeldStatement>,
}

/// One resource as it was before a save and as it is after.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Changed {
    pub iri: String,
    pub was: Option<Shown>,
    pub is: Option<Shown>,
}

/// What a check must see before it can answer, by IRI.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Wanted {
    One(String),
    Under(String),
}

/// What was asked for, read from the graph as it is after the save.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Found {
    pub asked: Vec<Wanted>,
    pub shown: Vec<Shown>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Answer {
    Accepted,
    More(Vec<Wanted>),
}

/// Why a rule gave no yes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    Refused(String),
    Unseen(Wanted),
}

impl From<String> for Fault {
    fn from(reason: String) -> Self {
        Self::Refused(reason)
    }
}

impl From<&str> for Fault {
    fn from(reason: &str) -> Self {
        Self::Refused(reason.into())
    }
}

/// The other records a rule may look at, all as they are after the save.
/// Keys, not IRIs.
pub struct Look<'a> {
    seen: &'a Records,
    asked: Option<&'a [Wanted]>,
}

impl<'a> Look<'a> {
    fn all(records: &'a Records) -> Self {
        Self {
            seen: records,
            asked: None,
        }
    }

    pub fn one(&self, key: &str) -> Result<Option<&'a Value>, Fault> {
        let held = self.seen.0.get(key);
        let covered = |wanted: &Wanted| match wanted {
            Wanted::One(one) => one == key,
            Wanted::Under(prefix) => key.starts_with(prefix.as_str()),
        };
        if held.is_some() || self.asked.is_none_or(|asked| asked.iter().any(covered)) {
            return Ok(held);
        }
        Err(Fault::Unseen(Wanted::One(key.into())))
    }

    pub fn under(
        &self,
        prefix: &str,
    ) -> Result<impl Iterator<Item = (&'a String, &'a Value)> + use<'a>, Fault> {
        let covered = |wanted: &Wanted| match wanted {
            Wanted::One(_) => false,
            Wanted::Under(asked) => prefix.starts_with(asked.as_str()),
        };
        if self.asked.is_some_and(|asked| !asked.iter().any(covered)) {
            return Err(Fault::Unseen(Wanted::Under(prefix.into())));
        }
        let from = prefix.to_owned();
        let held = self.seen.0.range(prefix.to_owned()..);
        Ok(held.take_while(move |(key, _)| key.starts_with(&from)))
    }
}

/// Rules that judge one record by itself and by the records it looks at.
///
/// A record that is taken away is checked too, with no `is`: a rule that needs
/// it to stay looks for whatever still names it.
pub trait ByRecord {
    fn check(
        &self,
        key: &str,
        was: Option<&Value>,
        is: Option<&Value>,
        look: &Look<'_>,
    ) -> Result<(), Fault>;
}

/// Checks a whole set with rules that go by record.
pub fn check_all(rules: &dyn ByRecord, records: &Records) -> Result<(), String> {
    let look = Look::all(records);
    for (key, body) in &records.0 {
        match rules.check(key, None, Some(body), &look) {
            Ok(()) => {},
            Err(Fault::Refused(reason)) => return Err(reason),
            Err(Fault::Unseen(_)) => return Err(format!("{key} could not be checked")),
        }
    }
    Ok(())
}

impl Vocabulary {
    /// Checks a save by what it changes. Records of other vocabularies are
    /// passed over, so an application with several asks each in turn.
    pub fn check(
        &self,
        rules: &impl Merging,
        changed: &[Changed],
        found: &Found,
    ) -> Result<Answer, String> {
        let before = self.shown(changed.iter().filter_map(|one| one.was.as_ref()))?;
        let after = self.shown(changed.iter().filter_map(|one| one.is.as_ref()))?;
        let keys = changed
            .iter()
            .filter_map(|one| one.iri.strip_prefix(self.prefix));
        let keys: Vec<&str> = keys.collect();
        let asked: Vec<Wanted> = found
            .asked
            .iter()
            .filter_map(|one| self.keyed(one))
            .collect();
        let mut seen = self.shown(found.shown.iter())?;
        seen.0
            .extend(after.0.iter().map(|(k, v)| (k.clone(), v.clone())));
        let Some(rules_by_record) = rules.by_record() else {
            let everything = Wanted::Under(String::new());
            if keys.is_empty() || asked.contains(&everything) {
                return rules.validate(&seen).map(|()| Answer::Accepted);
            }
            return Ok(Answer::More(vec![self.named(everything)]));
        };
        let look = Look {
            seen: &seen,
            asked: Some(&asked),
        };
        let mut more = BTreeSet::new();
        for key in keys {
            let (was, is) = (before.0.get(key), after.0.get(key));
            match rules_by_record.check(key, was, is, &look) {
                Ok(()) => {},
                Err(Fault::Refused(reason)) => return Err(reason),
                Err(Fault::Unseen(wanted)) => {
                    more.insert(self.named(wanted));
                },
            }
        }
        Ok(match more.is_empty() {
            true => Answer::Accepted,
            false => Answer::More(more.into_iter().collect()),
        })
    }

    fn show(&self, key: &str, body: &Value) -> Result<Shown, String> {
        let iri = self.iri(key);
        let property = self.property(&iri, canonical(body));
        Ok(Shown {
            record: record_of(&iri, self.class, &[property])?,
            statements: Vec::new(),
        })
    }

    fn shown<'a>(&self, shown: impl Iterator<Item = &'a Shown>) -> Result<Records, String> {
        let (mut resources, mut statements) = (Vec::new(), Vec::new());
        for one in shown {
            resources.push(held(&one.record)?);
            statements.extend(one.statements.iter().cloned());
        }
        self.read_held(&Held {
            resources,
            statements,
        })
    }

    fn named(&self, wanted: Wanted) -> Wanted {
        match wanted {
            Wanted::One(key) => Wanted::One(format!("{}{key}", self.prefix)),
            Wanted::Under(key) => Wanted::Under(format!("{}{key}", self.prefix)),
        }
    }

    fn keyed(&self, wanted: &Wanted) -> Option<Wanted> {
        Some(match wanted {
            Wanted::One(iri) => Wanted::One(iri.strip_prefix(self.prefix)?.into()),
            Wanted::Under(iri) => Wanted::Under(iri.strip_prefix(self.prefix)?.into()),
        })
    }
}

fn held(record: &PersistedResourceRecord) -> Result<HeldResource, String> {
    let facets = record.facets.iter();
    Ok(HeldResource {
        iri: record.canonical_iri.clone(),
        facets: facets.map(|facet| facet.facet.clone()).collect(),
        properties: facet(record, RESOURCE_PROPERTIES)?,
        classes: facet(record, RESOURCE_CLASSIFICATIONS)?,
    })
}

fn facet<T: DeserializeOwned>(
    record: &PersistedResourceRecord,
    name: &str,
) -> Result<Vec<T>, String> {
    let Some(facet) = record.facets.iter().find(|facet| facet.facet == name) else {
        return Ok(Vec::new());
    };
    serde_json::from_str(&facet.value_json)
        .map_err(|error| format!("{}: {error}", record.canonical_iri))
}

fn shown_at<G: SessionGraph>(graph: &G, id: Uuid) -> Option<Shown> {
    let resources = graph.resources();
    let record = resources.resource_record(id)?;
    let key = resources.key_of(&id)?;
    let statements = resources.inner().edges(key).flat_map(|edge| {
        let to = resources.node(edge.target()).expect("a statement's end");
        edge.weight()
            .held_assertions()
            .map(|statement| HeldStatement {
                from: record.canonical_iri.clone(),
                to: to.canonical_iri().to_owned(),
                id: statement.statement_id.clone(),
                predicate: statement.predicate.clone(),
            })
    });
    let mut statements: Vec<_> = statements.collect();
    statements.sort_unstable_by(|a, b| a.id.cmp(&b.id));
    Some(Shown { statements, record })
}

/// Every resource that differs between two graphs. Without a first, all.
pub fn changes<G: SessionGraph>(before: Option<&G>, after: &G) -> Vec<Changed> {
    let ids = |graph: &G| -> BTreeSet<Uuid> {
        let resources = graph.resources().resource_nodes();
        resources.map(|resource| resource.id()).collect()
    };
    let touched = match before {
        Some(before) => {
            let known = after
                .resources()
                .changed_since(before.resources().version());
            let known = known.map(|ids| ids.into_iter().collect());
            known.unwrap_or_else(|| &ids(before) | &ids(after))
        },
        None => ids(after),
    };
    let changed = touched.into_iter().filter_map(|id| {
        let was = before.and_then(|graph| shown_at(graph, id));
        let is = shown_at(after, id);
        let iri = is.as_ref().or(was.as_ref())?.record.canonical_iri.clone();
        (was != is).then(|| Changed { iri, was, is })
    });
    changed.collect()
}

/// What a check asked to see, for the host that answers it.
pub fn find<G: SessionGraph>(graph: &G, asked: &[Wanted]) -> Vec<Shown> {
    let one = |wanted: &Wanted| match wanted {
        Wanted::One(iri) => Some(ResourceNode::for_term(iri).id()),
        Wanted::Under(_) => None,
    };
    let mut ids: BTreeSet<Uuid> = asked.iter().filter_map(one).collect();
    let prefixes: Vec<&str> = asked
        .iter()
        .filter_map(|wanted| match wanted {
            Wanted::One(_) => None,
            Wanted::Under(prefix) => Some(prefix.as_str()),
        })
        .collect();
    if !prefixes.is_empty() {
        let under = |iri: &str| prefixes.iter().any(|prefix| iri.starts_with(prefix));
        let resources = graph.resources().resource_nodes();
        let named = resources.filter(|resource| under(resource.canonical_iri()));
        ids.extend(named.map(|resource| resource.id()));
    }
    ids.into_iter()
        .filter_map(|id| shown_at(graph, id))
        .collect()
}

/// Judges one save whole and by its changes, for an application's tests.
/// Gives the verdict, and panics when the two differ.
pub fn judged_both_ways(
    vocabulary: &Vocabulary,
    rules: &impl Merging,
    before: &Records,
    after: &Records,
) -> Result<(), String> {
    let shelf = |records: &Records| -> BTreeMap<String, Shown> {
        let shown = records.0.iter().map(|(key, body)| {
            let shown = vocabulary.show(key, body).expect("a record");
            (shown.record.canonical_iri.clone(), shown)
        });
        shown.collect()
    };
    let (was, is) = (shelf(before), shelf(after));
    let covers = |asked: &[Wanted], iri: &str| {
        asked.iter().any(|wanted| match wanted {
            Wanted::One(one) => one == iri,
            Wanted::Under(prefix) => iri.starts_with(prefix.as_str()),
        })
    };
    let whole = rules.validate(after);
    let judge = |changed: &[Changed]| {
        let mut found = Found::default();
        for _ in 0..MOST_ROUNDS {
            match vocabulary.check(rules, changed, &found)? {
                Answer::Accepted => return Ok(()),
                Answer::More(more) => found.asked.extend(more),
            }
            let shown = is.iter().filter(|(iri, _)| covers(&found.asked, iri));
            found.shown = shown.map(|(_, shown)| shown.clone()).collect();
        }
        Err("the rules asked too many times".to_owned())
    };
    let iris: BTreeSet<&String> = was.keys().chain(is.keys()).collect();
    let changed = iris.into_iter().filter(|iri| was.get(*iri) != is.get(*iri));
    let changed = changed.map(|iri| Changed {
        iri: iri.clone(),
        was: was.get(iri).cloned(),
        is: is.get(iri).cloned(),
    });
    let changed: Vec<Changed> = changed.collect();
    let together = judge(&changed);
    let apart = changed
        .iter()
        .try_for_each(|one| judge(std::slice::from_ref(one)));
    assert_eq!(whole.is_ok(), together.is_ok(), "{whole:?}, {together:?}");
    assert_eq!(whole.is_ok(), apart.is_ok(), "{whole:?}, {apart:?}");
    whole
}

#[cfg(test)]
mod tests;
