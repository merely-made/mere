mod path;
mod record;
pub mod vocab;

pub use path::{Members, Membership, RelPath, Scope};
pub use record::{
    Buffer, Change, Content, Dependency, FileVersion, GitBase, MAX_RECORD_BYTES, Mode,
    ObjectFormat, PrivateDraft, ProjectReference, Record, Repository, Revision, Version,
};

use mere::model::{GraphScope, NodeProperty, RESOURCE_CLASSIFICATIONS, RESOURCE_PROPERTIES};
use mere::session::SessionGraph;
use mere_records::{Held, HeldResource, class_variant, put_record, put_statement, record_of};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

pub const DOMAIN: &str = "projects";
pub const PREFIX: &str = "mere://projects/";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Projects {
    pub references: BTreeMap<Revision, ProjectReference>,
    pub drafts: BTreeMap<Revision, PrivateDraft>,
}

impl Projects {
    pub fn reference_heads(&self, project: Uuid) -> BTreeSet<Revision> {
        heads(self.references.iter().filter(|(_, r)| r.project == project))
    }

    pub fn draft_heads(&self, project: Uuid) -> BTreeMap<Uuid, BTreeSet<Revision>> {
        let ids: BTreeSet<Uuid> = self
            .drafts
            .values()
            .filter(|draft| draft.project == project)
            .map(|draft| draft.draft)
            .collect();
        ids.into_iter()
            .map(|id| (id, heads(self.drafts.iter().filter(|(_, d)| d.draft == id))))
            .collect()
    }
}

fn heads<'a, R: Record + 'a>(
    records: impl Iterator<Item = (&'a Revision, &'a R)>,
) -> BTreeSet<Revision> {
    let (mut all, mut followed) = (BTreeSet::new(), BTreeSet::new());
    for (revision, record) in records {
        all.insert(*revision);
        followed.extend(record.follows());
    }
    &all - &followed
}

pub fn address<R: Record>(revision: Revision) -> String {
    format!("{PREFIX}{}/{revision}", R::KIND)
}

pub fn save_reference<G: SessionGraph>(
    graph: &mut G,
    asserter: &str,
    reference: &ProjectReference,
) -> Result<Revision, String> {
    save(graph, asserter, reference, vocab::PROJECT_REFERENCE, None)
}

pub fn save_draft<G: SessionGraph>(
    graph: &mut G,
    asserter: &str,
    draft: &PrivateDraft,
) -> Result<Revision, String> {
    let reference = address::<ProjectReference>(draft.reference);
    save(
        graph,
        asserter,
        draft,
        vocab::PRIVATE_DRAFT,
        Some(reference),
    )
}

fn save<G: SessionGraph, R: Record + Clone + Joins>(
    graph: &mut G,
    asserter: &str,
    record: &R,
    class: &str,
    draft_of: Option<String>,
) -> Result<Revision, String> {
    let mut held = read(graph)?;
    let revision = record.revision()?;
    record.clone().join(revision, &mut held);
    check(&held)?;
    let iri = address::<R>(revision);
    put_record(
        graph,
        record_of(&iri, class, &[property(&iri, record.canonical()?)])?,
    )?;
    let follows = record
        .follows()
        .iter()
        .map(|r| (address::<R>(*r), vocab::FOLLOWS));
    for (to, predicate) in follows.chain(draft_of.map(|to| (to, vocab::DRAFT_OF))) {
        put_statement(
            graph,
            asserter,
            &iri,
            &to,
            &link(&iri, predicate, &to),
            predicate,
        )?;
    }
    validate(graph)?;
    Ok(revision)
}

trait Joins {
    fn join(self, revision: Revision, held: &mut Projects);
}

impl Joins for ProjectReference {
    fn join(self, revision: Revision, held: &mut Projects) {
        held.references.insert(revision, self);
    }
}

impl Joins for PrivateDraft {
    fn join(self, revision: Revision, held: &mut Projects) {
        held.drafts.insert(revision, self);
    }
}

fn property(iri: &str, value: String) -> NodeProperty {
    NodeProperty {
        statement_id: format!("{iri}#record"),
        predicate: vocab::RECORD.into(),
        value,
        datatype: Some(vocab::RDF_JSON.into()),
        lang: None,
        graph_scope: GraphScope::Default,
        provenance_iri: None,
        asserted_at_ms: None,
    }
}

fn link(from: &str, predicate: &str, to: &str) -> String {
    let local = predicate
        .strip_prefix(vocab::NAMESPACE)
        .unwrap_or(predicate);
    let to = to.rsplit('/').next().unwrap_or(to);
    format!("{from}#{local}-{to}")
}

pub fn validate<G: SessionGraph>(graph: &G) -> Result<(), String> {
    read(graph).map(drop)
}

pub fn read<G: SessionGraph>(graph: &G) -> Result<Projects, String> {
    let held = Held::of(graph);
    let mut projects = Projects::default();
    for resource in &held.resources {
        let Some(name) = resource.iri.strip_prefix(PREFIX) else {
            if resource
                .properties
                .iter()
                .any(|p| p.predicate.starts_with(vocab::NAMESPACE))
            {
                return Err("project statements belong on a project record".into());
            }
            continue;
        };
        match name.split_once('/') {
            Some((ProjectReference::KIND, _)) => {
                let (revision, record) =
                    record::<ProjectReference>(resource, vocab::PROJECT_REFERENCE)?;
                projects.references.insert(revision, record);
            },
            Some((PrivateDraft::KIND, _)) => {
                let (revision, record) = record::<PrivateDraft>(resource, vocab::PRIVATE_DRAFT)?;
                projects.drafts.insert(revision, record);
            },
            _ => return Err(format!("unknown project record {}", resource.iri)),
        }
    }
    check(&projects)?;
    check_links(&held, &projects)?;
    Ok(projects)
}

fn record<R: Record>(resource: &HeldResource, class: &str) -> Result<(Revision, R), String> {
    let mut facets = resource.facets.clone();
    facets.sort();
    if facets != [RESOURCE_CLASSIFICATIONS, RESOURCE_PROPERTIES]
        || resource.classes != [class_variant(&resource.iri, class)]
    {
        return Err("a project record holds other facts".into());
    }
    let [held] = resource.properties.as_slice() else {
        return Err("a project record holds exactly one body".into());
    };
    if held.value.len() > MAX_RECORD_BYTES {
        return Err("a project record is too large".into());
    }
    let record: R = serde_json::from_str(&held.value).map_err(|e| e.to_string())?;
    let revision = record.revision()?;
    if resource.iri != address::<R>(revision)
        || *held != property(&resource.iri, record.canonical()?)
    {
        return Err("a project record differs from its address".into());
    }
    Ok((revision, record))
}

fn check(projects: &Projects) -> Result<(), String> {
    for reference in projects.references.values() {
        reference.validate()?;
        for earlier in &reference.follows {
            let earlier = projects
                .references
                .get(earlier)
                .ok_or("a project reference follows one that is absent")?;
            if earlier.project != reference.project {
                return Err("a project reference follows another project's".into());
            }
        }
    }
    for draft in projects.drafts.values() {
        draft.validate()?;
        let reference = projects
            .references
            .get(&draft.reference)
            .ok_or("a draft's project reference is absent")?;
        if reference.project != draft.project {
            return Err("a draft belongs to another project than its reference".into());
        }
        if let (Some(base), Some(repository)) = (&draft.base, &reference.repository)
            && base.repository != *repository
        {
            return Err("a draft's base is in another repository than its project".into());
        }
        draft.check_scope(&reference.scope)?;
        for earlier in &draft.follows {
            let earlier = projects
                .drafts
                .get(earlier)
                .ok_or("a draft follows one that is absent")?;
            if (earlier.draft, earlier.project) != (draft.draft, draft.project) {
                return Err("a draft follows another draft's revision".into());
            }
        }
    }
    Ok(())
}

fn check_links(held: &Held, projects: &Projects) -> Result<(), String> {
    let mut expected = BTreeSet::new();
    let mut expect = |from: &str, predicate: &'static str, to: String| {
        expected.insert((
            link(from, predicate, &to),
            from.to_owned(),
            predicate.to_owned(),
            to,
        ));
    };
    for (revision, reference) in &projects.references {
        let from = address::<ProjectReference>(*revision);
        for earlier in &reference.follows {
            expect(&from, vocab::FOLLOWS, address::<ProjectReference>(*earlier));
        }
    }
    for (revision, draft) in &projects.drafts {
        let from = address::<PrivateDraft>(*revision);
        expect(
            &from,
            vocab::DRAFT_OF,
            address::<ProjectReference>(draft.reference),
        );
        for earlier in &draft.follows {
            expect(&from, vocab::FOLLOWS, address::<PrivateDraft>(*earlier));
        }
    }
    let found: BTreeSet<_> = held
        .statements
        .iter()
        .filter(|s| s.from.starts_with(PREFIX) || s.predicate.starts_with(vocab::NAMESPACE))
        .map(|s| {
            (
                s.id.clone(),
                s.from.clone(),
                s.predicate.clone(),
                s.to.clone(),
            )
        })
        .collect();
    if found != expected {
        return Err("a project record's links differ from its body".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests;
