//! An explicit personal filter, never an assertion, journal entry or SPARQL update.
use oxrdf::Quad;
use std::collections::HashSet;
use uuid::Uuid;

use crate::dataset::{IndexedDataset, View};
use crate::model::Author;

/// Identifies the graph and person to whom this filter belongs. A quad includes
/// its named graph, literal datatype, language and direction, not just its text.
#[derive(Debug, Clone)]
pub struct PersonalView {
    graph: Uuid,
    person: String,
    hidden: HashSet<Quad>,
}

impl PersonalView {
    pub fn new(graph: Uuid, author: &Author) -> Self {
        Self {
            graph,
            person: author.asserter_iri(),
            hidden: HashSet::new(),
        }
    }

    pub fn belongs_to(&self, graph: Uuid, author: &Author) -> bool {
        self.graph == graph && self.person == author.asserter_iri()
    }

    /// Hide exactly this statement, even if several people assert it.
    pub fn hide(&mut self, statement: &Quad) -> bool {
        self.hidden.insert(statement.clone())
    }

    /// Remove the filter. This cannot revive a withdrawn assertion.
    pub fn show(&mut self, statement: &Quad) -> bool {
        self.hidden.remove(statement)
    }

    pub fn hidden(&self) -> impl Iterator<Item = &Quad> {
        self.hidden.iter()
    }

    /// A projection for display or personal queries. Updates, export and
    /// validation of the underlying graph continue to use the source.
    pub fn visible<'a>(
        &'a self,
        graph: Uuid,
        author: &Author,
        source: &'a IndexedDataset,
    ) -> impl Iterator<Item = Quad> + 'a {
        let applies = self.belongs_to(graph, author);
        source
            .quads(View::Live)
            .filter(move |q| !applies || !self.hidden.contains(q))
    }

    pub fn index(&self, graph: Uuid, author: &Author, source: &IndexedDataset) -> IndexedDataset {
        IndexedDataset::from_quads(self.visible(graph, author, source).map(|q| (q, true)))
    }
}
