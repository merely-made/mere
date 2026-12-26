use quadstore::{Graphs, Place, TermId};

use super::{IndexedDataset, ReadView};

impl IndexedDataset {
    /// How many quads a pattern has, without looking at each one.
    pub(crate) fn count(
        &self,
        subject: Option<TermId>,
        predicate: Option<TermId>,
        object: Option<TermId>,
        graphs: Graphs,
        view: ReadView,
    ) -> usize {
        let view = view.index_view();
        let quads = self.index.pattern(subject, predicate, object, graphs, view);
        quads.count()
    }

    /// The different terms that these quads have in a place, each with how many of them have it, if the index can
    /// say so without looking at each quad.
    pub(crate) fn counts(
        &self,
        subject: Option<TermId>,
        predicate: Option<TermId>,
        object: Option<TermId>,
        graphs: Graphs,
        place: Place,
        view: ReadView,
    ) -> Option<impl Iterator<Item = (TermId, usize)>> {
        let view = view.index_view();
        self.index
            .counts(subject, predicate, object, graphs, place, view)
    }
}
