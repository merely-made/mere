//! What a run reads from the dataset, by number.

use std::collections::HashSet;

use mere_rdfc::Texts;
use oxrdf::BlankNode;

use super::collect_blanks;
use super::terms::{DEFAULT_GRAPH, Id, Terms};
use crate::cores;
use crate::dataset::{Graphs, IndexedDataset, ReadView, TermId, View};

/// The statements of these graphs in the order of their texts, each with its graph. The order decides which proof
/// is found first, and must not depend on the numbers.
pub(super) fn statements(
    dataset: &IndexedDataset,
    terms: &mut Terms,
    graphs: impl IntoIterator<Item = Id>,
) -> Vec<[Id; 4]> {
    let mut rows = Vec::new();
    let mut used = Vec::new();
    for graph in graphs.into_iter().filter_map(TermId::from_u32) {
        let view = ReadView::Asserted(View::Live);
        for quad in dataset.pattern(None, None, None, Graphs::One(graph), view) {
            let row = [quad.subject, quad.predicate, quad.object].map(TermId::as_u32);
            if terms.is_working(row[1]) {
                continue;
            }
            for id in row {
                terms.read(id, &mut |id| used.push(id));
            }
            rows.push([row[0], row[1], row[2], graph.as_u32()]);
        }
        if graph != TermId::DEFAULT_GRAPH {
            terms.read(graph.as_u32(), &mut |id| used.push(id));
        }
    }
    let by_text = Texts::of(&used, |id, text| terms.write(id, text)).order();
    let id_at = |at: u32| used[at as usize];
    let mut ranks = vec![0; terms.len() + 1];
    for (rank, &at) in (1..).zip(&by_text) {
        ranks[id_at(at) as usize] = rank;
    }
    // A text that another one begins with comes before it, and so does its statement, because what follows in the
    // other one comes after a space. The default graph has no text and comes first.
    let rank = |id: Id| ranks.get(id as usize).copied().unwrap_or(0);
    rows.iter_mut().for_each(|row| *row = row.map(rank));
    cores::sort_by_key(&mut rows, |row| *row);
    let id = |rank: u32| match rank {
        0 => DEFAULT_GRAPH,
        rank => id_at(by_text[rank as usize - 1]),
    };
    rows.iter_mut().for_each(|row| *row = row.map(id));
    rows
}

/// Every blank node that a statement of the dataset mentions, also one that is gone.
pub(super) fn blanks(dataset: &IndexedDataset, terms: &Terms) -> HashSet<BlankNode> {
    let mut blanks = HashSet::new();
    let mut met = vec![false; terms.len() + 1];
    let view = ReadView::Asserted(View::History);
    for quad in dataset.pattern(None, None, None, Graphs::All, view) {
        for id in [quad.subject, quad.object, quad.graph] {
            if let Some(met) = met.get_mut(id.as_u32() as usize)
                && !std::mem::replace(met, true)
            {
                collect_blanks(&terms.term(id.as_u32()), &mut blanks);
            }
        }
    }
    blanks
}

#[cfg(test)]
#[path = "held_tests.rs"]
mod tests;
