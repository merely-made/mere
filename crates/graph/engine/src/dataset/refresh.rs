use std::collections::{BTreeSet, HashMap, HashSet};
use std::mem::size_of;

use super::{
    Contribution, IndexedDataset, Parts, ReadView, Row,
    derived::{BoundRevision, held_assertion},
    meta, subject_term,
};
use crate::RdfSource;
use crate::projection::ProjectionSource;
use muniment::journal::Seq;
use quadstore::{Graphs, View};

/// A term stays when its last statement goes. An index that has more terms than this, and twice as many as at
/// first, is built anew.
const MANY_TERMS: usize = 1 << 14;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refresh {
    Current,
    Incremental,
    Rebuilt,
}

impl IndexedDataset {
    /// Reads the `touched` sources again, and the resources that say themselves that they changed.
    ///
    /// Whoever names a source that is gone also names the sources that pointed at it.
    pub fn refresh<S: RdfSource + ?Sized>(
        &mut self,
        graph: &S,
        touched: &[ProjectionSource],
    ) -> Refresh {
        self.clear_derived();
        self.bound = None;
        self.refresh_projection(graph, touched)
    }

    pub fn refresh_at<S: RdfSource + ?Sized>(
        &mut self,
        graph: &S,
        cursor: Seq,
        touched: &[ProjectionSource],
    ) -> Refresh {
        let refresh = self.refresh_projection(graph, touched);
        if refresh != Refresh::Current
            || self
                .bound
                .as_ref()
                .is_none_or(|bound| bound.cursor != cursor)
        {
            self.bound = Some(BoundRevision::new(cursor));
        }
        refresh
    }

    fn refresh_projection<S: RdfSource + ?Sized>(
        &mut self,
        graph: &S,
        touched: &[ProjectionSource],
    ) -> Refresh {
        if self.is_current(graph) {
            return Refresh::Current;
        }
        let outgrown = |parts: &Parts| self.terms.len() > MANY_TERMS.max(2 * parts.terms);
        if self.parts.as_ref().is_some_and(outgrown) || self.try_refresh(graph, touched).is_none() {
            *self = Self::for_graph(graph);
            return Refresh::Rebuilt;
        }
        Refresh::Incremental
    }

    fn try_refresh<S: RdfSource + ?Sized>(
        &mut self,
        graph: &S,
        touched: &[ProjectionSource],
    ) -> Option<()> {
        self.key?;
        let parts = self.parts.as_mut()?;
        let mut queue: BTreeSet<ProjectionSource> = touched.iter().copied().collect();
        let resources_version = graph.resource_graph().version();
        if let Some(changed) = graph
            .resource_graph()
            .changed_since(parts.resources_version)
        {
            queue.extend(changed.into_iter().map(ProjectionSource::Resource));
        } else if !queue
            .iter()
            .any(|source| matches!(source, ProjectionSource::Resource(_)))
        {
            queue.insert(ProjectionSource::Resources);
        }
        if queue.remove(&ProjectionSource::Resources) {
            let is_resource =
                |source: &ProjectionSource| matches!(source, ProjectionSource::Resource(_));
            queue.extend(parts.sources.keys().copied().filter(is_resource));
            queue.extend(
                graph
                    .sources()
                    .unwrap_or_default()
                    .into_iter()
                    .filter(is_resource),
            );
        }

        let mut net: HashMap<Row, i64> = HashMap::new();
        let mut done: HashSet<ProjectionSource> = HashSet::new();
        while let Some(source) = queue.pop_first() {
            if !done.insert(source) {
                continue;
            }
            let old = parts.sources.remove(&source);
            let read = graph.source_quads(source);
            let present = read.is_some();
            if !present && old.is_none() {
                continue;
            }
            let quads = read.unwrap_or_default();
            if let Some(old_subject) = old.as_ref().and_then(|old| old.subject) {
                let same = quads
                    .subject
                    .as_deref()
                    .and_then(subject_term)
                    .and_then(|term| self.terms.lookup(term))
                    == Some(old_subject);
                if !same {
                    let dependents = graph.dependents(source);
                    queue.extend(dependents.into_iter().filter(|other| !done.contains(other)));
                }
            }
            let new = Contribution::new(&mut self.terms, &quads);
            let old_rows: &[Row] = old.as_ref().map_or(&[], |old| &old.rows);
            diff(old_rows, &new.rows, &mut net);
            if present {
                parts.sources.insert(source, new);
            }
        }

        let (mut asserted, mut removed) = (Vec::new(), Vec::new());
        for (row, change) in net {
            if change == 0 {
                continue;
            }
            let before = match parts.shared.get(&row) {
                Some(&count) => i64::from(count),
                None if row.1 => {
                    i64::from(held_assertion(&self.index, self.derived.as_ref(), &row.0))
                },
                None => i64::from(self.index.contains(&row.0, &meta(row.1))),
            };
            let after = before + change;
            (after >= 0).then_some(())?;
            if row.1
                && (before > 0) != (after > 0)
                && let Some(layer) = &mut self.derived
            {
                layer.note(row.0, after > 0);
            }
            if !(row.1
                && self
                    .derived
                    .as_mut()
                    .is_some_and(|layer| layer.set_asserted(&row.0, after > 0)))
            {
                match (before, after) {
                    (0, 1..) => asserted.push((row.0, meta(row.1))),
                    (1.., 0) => removed.push((row.0, meta(row.1))),
                    _ => {},
                }
            }
            if after >= 2 {
                parts
                    .shared
                    .insert(row, u32::try_from(after).expect("sources fit u32"));
            } else {
                parts.shared.remove(&row);
            }
        }
        self.index.apply(asserted, [], removed);
        parts.resources_version = resources_version;
        self.key = Some(graph.projection_key());
        Some(())
    }

    pub fn refresh_bytes(&self) -> usize {
        let Some(parts) = &self.parts else {
            return 0;
        };
        let rows: usize = parts
            .sources
            .values()
            .map(|contribution| contribution.rows.len() * size_of::<Row>())
            .sum();
        let sources =
            parts.sources.capacity() * (size_of::<(ProjectionSource, Contribution)>() + 1);
        let shared = parts.shared.capacity() * (size_of::<(Row, u32)>() + 1);
        rows + sources + shared
    }

    pub fn verify_against_fresh<S: RdfSource + ?Sized>(&self, graph: &S) -> Result<(), String> {
        let fresh = Self::for_graph(graph);
        for view in [View::Live, View::History] {
            let (mine, theirs) = (self.quad_set(view), fresh.quad_set(view));
            if let Some(extra) = mine.difference(&theirs).next() {
                return Err(format!("{view:?}: refreshed has {extra:?}, fresh does not"));
            }
            if let Some(missing) = theirs.difference(&mine).next() {
                return Err(format!(
                    "{view:?}: fresh has {missing:?}, refreshed does not"
                ));
            }
        }
        Ok(())
    }

    fn quad_set(&self, view: View) -> HashSet<(oxrdf::Quad, bool)> {
        self.pattern(None, None, None, Graphs::All, ReadView::Asserted(view))
            .map(|quad| {
                (
                    self.externalize_quad(&quad),
                    held_assertion(&self.index, self.derived.as_ref(), &quad),
                )
            })
            .collect()
    }
}

fn diff(old: &[Row], new: &[Row], net: &mut HashMap<Row, i64>) {
    let (mut i, mut j) = (0, 0);
    while i < old.len() || j < new.len() {
        match (old.get(i), new.get(j)) {
            (Some(a), Some(b)) if a == b => {
                i += 1;
                j += 1;
            },
            (Some(a), Some(b)) if a < b => {
                *net.entry(*a).or_default() -= 1;
                i += 1;
            },
            (Some(a), None) => {
                *net.entry(*a).or_default() -= 1;
                i += 1;
            },
            (_, Some(b)) => {
                *net.entry(*b).or_default() += 1;
                j += 1;
            },
            (None, None) => unreachable!(),
        }
    }
}

#[cfg(test)]
#[path = "refresh_tests.rs"]
mod tests;
