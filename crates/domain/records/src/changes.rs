//! Checking the records a save changes, instead of everything a domain holds.

use crate::keyed::{Merging, Records, Vocabulary, canonical};
use crate::{Held, HeldResource, HeldStatement, record_of};
use mere::model::{
    PersistedResourceFacet, PersistedResourceRecord, RESOURCE_CLASSIFICATIONS, RESOURCE_PROPERTIES,
    ResourceNode,
};
use mere::session::SessionGraph;
use petgraph::visit::EdgeRef;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

mod judged;
pub use judged::{judged_both_ways, judged_over};

/// How often a check may ask to see more.
pub const MOST_ROUNDS: usize = 4;

/// A resource with the statements that leave it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shown {
    pub record: PersistedResourceRecord,
    pub statements: Vec<HeldStatement>,
}

impl Shown {
    /// `facets` by name and value, `statements` by id, predicate and end.
    pub fn of_parts(
        iri: String,
        facets: impl Iterator<Item = (String, String)>,
        statements: impl Iterator<Item = (String, String, String)>,
    ) -> Self {
        let statements = statements.map(|(id, predicate, to)| HeldStatement {
            from: iri.clone(),
            to,
            id,
            predicate,
        });
        let facets = facets.map(|(facet, value_json)| PersistedResourceFacet { facet, value_json });
        Self {
            statements: statements.collect(),
            record: PersistedResourceRecord {
                facets: facets.collect(),
                canonical_iri: iri,
            },
        }
    }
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
    Unseen(Vec<Wanted>),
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
        Ok(self.each([key])?[0])
    }

    /// Several at once. Asked for one by one, each takes a round.
    pub fn each<const N: usize>(&self, keys: [&str; N]) -> Result<[Option<&'a Value>; N], Fault> {
        let wanted = keys.map(|key| Wanted::One(key.into()));
        self.asked_for(&wanted)?;
        Ok(keys.map(|key| self.seen.0.get(key)))
    }

    /// Those records of `keys` that there are, and all those under `prefixes`.
    pub fn part<'k>(
        &self,
        keys: impl IntoIterator<Item = &'k str>,
        prefixes: &[&str],
    ) -> Result<Records, Fault> {
        let ones = keys.into_iter().map(|key| Wanted::One(key.into()));
        let under = prefixes
            .iter()
            .map(|prefix| Wanted::Under((*prefix).into()));
        let wanted: Vec<Wanted> = ones.chain(under).collect();
        self.asked_for(&wanted)?;
        let mut part = Records::default();
        for wanted in &wanted {
            match wanted {
                Wanted::One(key) => {
                    let held = self.seen.0.get(key);
                    part.0.extend(held.map(|body| (key.clone(), body.clone())));
                },
                Wanted::Under(prefix) => {
                    let held = self.under(prefix)?;
                    part.0
                        .extend(held.map(|(key, body)| (key.clone(), body.clone())));
                },
            }
        }
        Ok(part)
    }

    fn asked_for(&self, wanted: &[Wanted]) -> Result<(), Fault> {
        let Some(asked) = self.asked else {
            return Ok(());
        };
        let covers = |one: &Wanted, wanted: &Wanted| match (one, wanted) {
            (Wanted::One(one), Wanted::One(key)) => one == key,
            (Wanted::One(_), Wanted::Under(_)) => false,
            (Wanted::Under(prefix), Wanted::One(key) | Wanted::Under(key)) => {
                key.starts_with(prefix.as_str())
            },
        };
        let unseen = |wanted: &&Wanted| {
            let here = matches!(wanted, Wanted::One(key) if self.seen.0.contains_key(key));
            !here && !asked.iter().any(|one| covers(one, wanted))
        };
        let unseen: Vec<Wanted> = wanted.iter().filter(unseen).cloned().collect();
        match unseen.is_empty() {
            true => Ok(()),
            false => Err(Fault::Unseen(unseen)),
        }
    }

    pub fn under(
        &self,
        prefix: &str,
    ) -> Result<impl Iterator<Item = (&'a String, &'a Value)> + use<'a>, Fault> {
        self.asked_for(&[Wanted::Under(prefix.into())])?;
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
    /// Records that are judged together share a name, and one of them is
    /// checked for all. What the others were is then not known.
    fn together<'k>(&self, key: &'k str) -> &'k str {
        key
    }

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
    let mut done = BTreeSet::new();
    for (key, body) in &records.0 {
        if !done.insert(rules.together(key)) {
            continue;
        }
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
        let (mut more, mut done) = (BTreeSet::new(), BTreeSet::new());
        for key in keys {
            if !done.insert(rules_by_record.together(key)) {
                continue;
            }
            let (was, is) = (before.0.get(key), after.0.get(key));
            match rules_by_record.check(key, was, is, &look) {
                Ok(()) => {},
                Err(Fault::Refused(reason)) => return Err(reason),
                Err(Fault::Unseen(wanted)) => {
                    more.extend(wanted.into_iter().map(|one| self.named(one)));
                },
            }
        }
        Ok(match more.is_empty() {
            true => Answer::Accepted,
            false => Answer::More(more.into_iter().collect()),
        })
    }

    /// The records of `graph`, given those of an earlier version of it. Nothing
    /// if what changed in between is not known.
    pub fn read_since<G: SessionGraph>(
        &self,
        (earlier, held): (&G, &Records),
        graph: &G,
    ) -> Option<Result<Records, String>> {
        let version = earlier.resources().version();
        graph.resources().changed_since(version)?;
        let changed = changes(Some(earlier), graph);
        let mut records = held.clone();
        for one in &changed {
            if let Some(key) = one.iri.strip_prefix(self.prefix) {
                records.0.remove(key);
            }
        }
        let now = self.shown(changed.iter().filter_map(|one| one.is.as_ref()));
        Some(now.map(|now| {
            records.0.extend(now.0);
            records
        }))
    }

    /// Checks a graph made from one that was already accepted.
    pub fn check_from<G: SessionGraph>(
        &self,
        rules: &impl Merging,
        from: Option<&G>,
        graph: &G,
    ) -> Result<(), String> {
        if from.is_none() || rules.by_record().is_none() {
            return rules.validate(&self.read(graph)?);
        }
        self.settle(rules, &changes(from, graph), |asked| find(graph, asked))
    }

    fn settle(
        &self,
        rules: &impl Merging,
        changed: &[Changed],
        find: impl Fn(&[Wanted]) -> Vec<Shown>,
    ) -> Result<(), String> {
        let mut found = Found::default();
        for _ in 0..MOST_ROUNDS {
            match self.check(rules, changed, &found)? {
                Answer::Accepted => return Ok(()),
                Answer::More(more) => found.asked.extend(more),
            }
            found.shown = find(&found.asked);
        }
        Err("the rules asked too many times".into())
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

/// Answers `domain-changes` of `mere:script` in a guest that `wit_bindgen`
/// generated: the guest's type, the generated module, and the check.
#[macro_export]
macro_rules! check_by_changes {
    ($guest:ty, $wit:path, $check:expr) => {
        const _: () = {
            use $crate::changes as own;
            use $wit as wit;

            fn shown(shown: wit::Shown) -> own::Shown {
                own::Shown::of_parts(
                    shown.iri,
                    shown
                        .facets
                        .into_iter()
                        .map(|one| (one.name, one.value_json)),
                    shown
                        .statements
                        .into_iter()
                        .map(|one| (one.id, one.predicate, one.to)),
                )
            }

            impl wit::Guest for $guest {
                fn check(
                    changed: Vec<wit::Changed>,
                    found: wit::Found,
                ) -> Result<wit::Answer, String> {
                    let changed = changed.into_iter().map(|one| own::Changed {
                        iri: one.iri,
                        was: one.was.map(shown),
                        is: one.is.map(shown),
                    });
                    let changed: Vec<own::Changed> = changed.collect();
                    let asked = found.asked.into_iter().map(|wanted| match wanted {
                        wit::Wanted::One(iri) => own::Wanted::One(iri),
                        wit::Wanted::Under(iri) => own::Wanted::Under(iri),
                    });
                    let found = own::Found {
                        asked: asked.collect(),
                        shown: found.shown.into_iter().map(shown).collect(),
                    };
                    Ok(match $check(&changed, &found)? {
                        own::Answer::Accepted => wit::Answer::Accepted,
                        own::Answer::More(more) => {
                            let more = more.into_iter().map(|wanted| match wanted {
                                own::Wanted::One(iri) => wit::Wanted::One(iri),
                                own::Wanted::Under(iri) => wit::Wanted::Under(iri),
                            });
                            wit::Answer::More(more.collect())
                        },
                    })
                }
            }
        };
    };
}

#[cfg(test)]
mod tests;
