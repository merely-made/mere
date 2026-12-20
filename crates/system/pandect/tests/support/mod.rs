#![allow(dead_code)]

pub use mere_test_surface::*;

#[cfg(all(feature = "personal-sync", not(target_arch = "wasm32")))]
mod sync;
#[cfg(all(feature = "personal-sync", not(target_arch = "wasm32")))]
#[allow(unused_imports)]
pub use sync::StatementFold;

use mere::session::SessionGraph;
use muniment::{Backend, WriteOp};
use pandect::SessionError;
use pandect::graph_codicil::CodicilHook;
use pandect::graph_session::{Publication, PublicationHook, PublishedGeneration, SessionBackend};
use uuid::Uuid;

pub const UNPUBLISHABLE: Uuid = Uuid::from_u128(0xdead);

pub fn head_key(container: Uuid) -> String {
    format!("surfaces/{container}/head")
}

pub fn generation_of(graph: &Surface) -> String {
    let bytes = serde_json::to_vec(&graph.to_snapshot()).expect("serializable snapshot");
    blake3::hash(&bytes).to_hex().to_string()
}

fn published(backend: SessionBackend<'_>, container: Uuid) -> PublishedGeneration<'_> {
    Box::pin(async move {
        let head = backend
            .get(&head_key(container))
            .await?
            .ok_or_else(|| SessionError::Corrupt("no surface publication".into()))?;
        String::from_utf8(head).map_err(|error| SessionError::Corrupt(error.to_string()))
    })
}

pub static PUBLICATION: PublicationHook<Surface> = PublicationHook {
    check: |graph| match graph.shown(UNPUBLISHABLE) {
        Some(_) => Err(SessionError::Validation(
            "surface refuses publication".into(),
        )),
        None => Ok(()),
    },
    prepare: |graph, _backend, container| {
        let generation = generation_of(graph);
        let (key, value) = (head_key(container), generation.clone().into_bytes());
        Ok(Publication {
            generation,
            writes: Box::new(move |_reader| vec![WriteOp::Put { key, value }]),
        })
    },
    revision: |graph, _backend, _container| Ok(generation_of(graph)),
    published,
};

pub static CODICIL: CodicilHook<Surface> = CodicilHook {
    graph_schema: b"p8.surface-snapshot/v1",
    profiled_schema: b"p8.surface-snapshot-profiled/v1",
    v3_profiled_schema: b"p8.surface-snapshot/v0-profiled",
    v2_schema: b"p8.surface-snapshot/v0-facets",
    v1_schema: b"p8.surface-snapshot/v0",
    redact: |_, _| {},
};
