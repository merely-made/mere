use quadstore::{Graphs, Place, QuadIndex, TermId};

use super::{IndexedDataset, ReadView};

impl IndexedDataset {
    /// The index, if a view shows every quad that it has. A layer of derived quads is in the same
    /// index, so the asserted ones have to be told apart one by one.
    fn whole_index(&self, view: ReadView) -> Option<&QuadIndex> {
        (self.derived.is_none() || matches!(view, ReadView::Combined)).then_some(&self.index)
    }

    /// How many quads a pattern has, if the index can say so without looking at each one.
    pub(crate) fn count(
        &self,
        subject: Option<TermId>,
        predicate: Option<TermId>,
        object: Option<TermId>,
        graphs: Graphs,
        view: ReadView,
    ) -> Option<usize> {
        let index = self.whole_index(view)?;
        let quads = index.pattern(subject, predicate, object, graphs, view.index_view());
        Some(quads.count())
    }

    /// The different terms that these quads have in a place, each with how many of them have it.
    pub(crate) fn counts(
        &self,
        subject: Option<TermId>,
        predicate: Option<TermId>,
        object: Option<TermId>,
        graphs: Graphs,
        place: Place,
        view: ReadView,
    ) -> Option<impl Iterator<Item = (TermId, usize)>> {
        let index = self.whole_index(view)?;
        index.counts(subject, predicate, object, graphs, place, view.index_view())
    }
}
