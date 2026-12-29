//! Personal statement visibility is device state, outside session exports,
//! journal replay, revision digests, view logs and personal synchronization.
use crate::{Author, GraphSession, SessionError};
use mere::session::{PersonalView, SessionGraph};
use muniment::Backend;
use oxrdf::Quad;

fn slot(prefix: &str, value: &[u8]) -> String {
    format!("{prefix}{}.nq", blake3::hash(value).to_hex())
}

impl<B: Backend, G: SessionGraph> GraphSession<B, G> {
    fn hidden_prefix(&self, person: &Author) -> String {
        let graph = self.manifest().root_graph_id.0;
        let user = blake3::hash(person.asserter_iri().as_bytes()).to_hex();
        format!("local/hidden-statements/v1/{user}/{graph}/")
    }

    /// Hide one exact statement for this graph and person on this device.
    /// A separate key for each statement avoids replacing a different view's edits.
    ///
    /// # Errors
    /// Reports a local storage failure without changing the graph.
    pub async fn hide_statement(&self, person: &Author, quad: &Quad) -> Result<(), SessionError> {
        let text = format!("{quad} .\n");
        let key = slot(&self.hidden_prefix(person), text.as_bytes());
        self.backend().put(&key, text.as_bytes()).await?;
        Ok(())
    }

    /// Remove a local filter. A statement since withdrawn remains withdrawn.
    ///
    /// # Errors
    /// Reports a local storage failure without changing the graph.
    pub async fn show_statement(&self, person: &Author, quad: &Quad) -> Result<(), SessionError> {
        let text = format!("{quad} .\n");
        let key = slot(&self.hidden_prefix(person), text.as_bytes());
        self.backend().delete(&key).await?;
        Ok(())
    }

    /// Load this person's current filter, shared by views of this graph on this device.
    ///
    /// # Errors
    /// A missing or corrupt backend is not treated as an empty filter.
    pub async fn personal_view(&self, person: &Author) -> Result<PersonalView, SessionError> {
        let prefix = self.hidden_prefix(person);
        let keys = self.backend().list(&prefix).await?;
        let mut view = PersonalView::new(self.manifest().root_graph_id.0, person);
        for key in keys {
            let Some(bytes) = self.backend().get(&key).await? else {
                // Another view has just restored visibility.
                continue;
            };
            let invalid = || SessionError::Corrupt("invalid hidden statement".into());
            if slot(&prefix, &bytes) != key {
                return Err(invalid());
            }
            let quad: Quad = std::str::from_utf8(&bytes)
                .ok()
                .and_then(|s| s.parse().ok())
                .ok_or_else(invalid)?;
            if format!("{quad} .\n").as_bytes() != bytes {
                return Err(invalid());
            }
            view.hide(&quad);
        }
        Ok(view)
    }

    /// Take a filtered snapshot for personal queries. Use the ordinary graph for export and edits.
    ///
    /// # Errors
    /// Returns errors loading or checking the filter.
    pub async fn personal_index(
        &self,
        person: &Author,
    ) -> Result<mere::dataset::IndexedDataset, SessionError> {
        let view = self.personal_view(person).await?;
        let dataset = mere::dataset::IndexedDataset::for_graph(self.graph());
        Ok(view.index(self.manifest().root_graph_id.0, person, &dataset))
    }
}
