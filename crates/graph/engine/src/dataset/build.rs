//! The index of a whole graph, from what each of its sources states.

use muniment::journal::Seq;
use quadstore::QuadIndex;
#[cfg(feature = "parallel")]
use rayon::prelude::*;

use super::derived::BoundRevision;
use super::{Contribution, IndexedDataset, Parts, Row, Terms, meta};
use crate::RdfSource;
use crate::projection::ProjectionSource;

/// The sources that a core reads before it takes more.
#[cfg(feature = "parallel")]
const PIECE: usize = if cfg!(test) { 3 } else { 1 << 10 };

type Read = Vec<(ProjectionSource, Contribution)>;

impl IndexedDataset {
    /// Reads the whole graph, on every core with the feature `parallel`.
    pub fn for_graph<S: RdfSource + ?Sized>(graph: &S) -> Self {
        let key = Some(graph.projection_key());
        let Some(sources) = graph.sources() else {
            let held = graph.held_quads().map(|quad| (quad, true));
            let withdrawn = graph
                .withdrawn_reifier_quads()
                .into_iter()
                .map(|quad| (quad, false));
            return Self {
                key,
                ..Self::from_quads(held.chain(withdrawn))
            };
        };
        let resources_version = graph.resource_graph().version();
        let (terms, read) = read(graph, &sources);
        let rows = read.iter().flat_map(|(_, contribution)| &contribution.rows);
        let mut rows: Vec<Row> = rows.copied().collect();
        #[cfg(feature = "parallel")]
        rows.par_sort_unstable();
        #[cfg(not(feature = "parallel"))]
        rows.sort_unstable();
        let shared = rows.chunk_by(|a, b| a == b).filter(|run| run.len() > 1);
        let shared = shared.map(|run| (run[0], u32::try_from(run.len()).expect("sources fit u32")));
        let parts = Parts {
            shared: shared.collect(),
            sources: read.into_iter().collect(),
            resources_version,
            terms: terms.len(),
        };
        let index = QuadIndex::build(rows.into_iter().map(|(quad, held)| (quad, meta(held))));
        Self {
            key,
            parts: Some(parts),
            ..Self::of(terms, index)
        }
    }

    pub fn for_graph_at<S: RdfSource + ?Sized>(graph: &S, cursor: Seq) -> Self {
        Self {
            bound: Some(BoundRevision::new(cursor)),
            ..Self::for_graph(graph)
        }
    }
}

fn read_into<S: RdfSource + ?Sized>(
    terms: &mut Terms,
    graph: &S,
    sources: &[ProjectionSource],
) -> Read {
    let read = sources.iter().filter_map(|source| {
        let quads = graph.source_quads(*source)?;
        Some((*source, Contribution::new(terms, &quads)))
    });
    read.collect()
}

#[cfg(not(feature = "parallel"))]
fn read<S: RdfSource + ?Sized>(graph: &S, sources: &[ProjectionSource]) -> (Terms, Read) {
    let mut terms = Terms::default();
    let read = read_into(&mut terms, graph, sources);
    (terms, read)
}

/// Each core numbers the terms that it reads. Then they get the numbers that a single core gives them.
#[cfg(feature = "parallel")]
fn read<S: RdfSource + ?Sized>(graph: &S, sources: &[ProjectionSource]) -> (Terms, Read) {
    let empty = Terms::default().for_many();
    let pieces = sources.par_chunks(PIECE).map(|sources| {
        let mut terms = empty.clone();
        let read = read_into(&mut terms, graph, sources);
        (terms, read)
    });
    let mut pieces = pieces.collect::<Vec<_>>().into_iter();
    let Some((mut terms, mut read)) = pieces.next() else {
        return Default::default();
    };
    let pieces: Vec<_> = pieces
        .map(|(own, read)| (terms.adopt(&own), read))
        .collect();
    let rest = pieces.into_par_iter().flat_map_iter(|(ids, mut read)| {
        for (_, contribution) in &mut read {
            contribution.renumber(&ids);
        }
        read
    });
    read.par_extend(rest);
    (terms.finished(), read)
}

#[cfg(all(test, feature = "parallel"))]
mod tests {
    use super::*;
    use crate::ResourceGraph;
    use crate::model::{EdgePayload, ResourceNode, SemanticStatementSpec};

    #[test]
    fn many_cores_number_the_terms_as_one_does() {
        let mut graph = ResourceGraph::new();
        let named = |at: usize| ResourceNode::for_term(&format!("https://n.test/{at}"));
        for at in 0..20 {
            graph.insert(named(at).into());
        }
        for at in 0..40 {
            let mut payload = EdgePayload::new();
            payload.assert_semantic_statement(SemanticStatementSpec {
                predicate: format!("https://v.test/p{}", at % 7),
                ..Default::default()
            });
            let ends = [at * 3 % 20, at * 7 % 20];
            let [from, to] = ends.map(|at| graph.key_of(&named(at).id()).unwrap());
            graph.connect(from, to, payload.into());
        }
        let sources = graph.sources().unwrap();
        assert!(sources.len() > 3 * PIECE);
        let mut terms = Terms::default();
        let one = read_into(&mut terms, &graph, &sources);
        let (many_terms, many) = read(&graph, &sources);
        assert_eq!(terms.len(), many_terms.len());
        assert_eq!(one.len(), many.len());
        for (one, many) in one.iter().zip(&many) {
            assert_eq!(one.0, many.0);
            assert_eq!(one.1.subject, many.1.subject);
            assert_eq!(one.1.rows, many.1.rows);
        }
    }
}
