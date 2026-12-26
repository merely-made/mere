//! What a run reads from the dataset, by number.

use std::collections::HashSet;

use oxrdf::BlankNode;

use super::collect_blanks;
use super::terms::{DEFAULT_GRAPH, Id, Terms};
use crate::cores;
use crate::dataset::{Graphs, IndexedDataset, ReadView, TermId, View};

/// The terms whose texts one core writes before it takes more.
const PIECE: usize = if cfg!(test) { 3 } else { 1 << 10 };
/// Fewer texts than this are compared as a whole, and so are those that are the same for longer than this.
const FEW: usize = if cfg!(test) { 3 } else { 1 << 5 };
const LONG: usize = if cfg!(test) { 16 } else { 1 << 8 };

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
    let by_text = by_text(terms, &used);
    let mut ranks = vec![0; terms.len() + 1];
    for (rank, &id) in (1..).zip(&by_text) {
        ranks[id as usize] = rank;
    }
    // A text that another one begins with comes before it, and so does its statement, because what follows in the
    // other one comes after a space. The default graph has no text and comes first.
    let rank = |id: Id| ranks.get(id as usize).copied().unwrap_or(0);
    rows.iter_mut().for_each(|row| *row = row.map(rank));
    cores::sort_by_key(&mut rows, |row| *row);
    let id = |rank: u32| match rank {
        0 => DEFAULT_GRAPH,
        rank => by_text[rank as usize - 1],
    };
    rows.iter_mut().for_each(|row| *row = row.map(id));
    rows
}

struct Entry<'a> {
    /// The part of the text that is compared next. It is here because reading a text takes much longer.
    next: u64,
    text: &'a [u8],
    id: Id,
}

fn by_text(terms: &Terms, ids: &[Id]) -> Vec<Id> {
    let pieces = cores::each(ids.chunks(PIECE).collect(), |ids: &[Id]| {
        let mut texts = String::new();
        let end = |&id: &Id| {
            terms.write(id, &mut texts);
            texts.len()
        };
        let ends: Vec<_> = ids.iter().map(end).collect();
        (texts, ends)
    });
    let mut entries = Vec::with_capacity(ids.len());
    for (ids, (texts, ends)) in ids.chunks(PIECE).zip(&pieces) {
        let mut start = 0;
        for (&id, &end) in ids.iter().zip(ends) {
            let text = &texts.as_bytes()[start..end];
            entries.push(Entry { next: 0, text, id });
            start = end;
        }
    }
    sort(&mut entries, 0);
    entries.iter().map(|entry| entry.id).collect()
}

/// Sorts texts that have the same first `depth` bytes.
fn sort(entries: &mut [Entry<'_>], depth: usize) {
    if entries.len() < FEW || depth >= LONG {
        return entries.sort_unstable_by(|a, b| a.text.cmp(b.text));
    }
    cores::each(entries.chunks_mut(PIECE).collect(), |entries| {
        for entry in entries {
            entry.next = eight(entry.text, depth);
        }
    });
    cores::sort_by_key(entries, |entry| entry.next);
    let same = entries.chunk_by_mut(|a, b| a.next == b.next);
    let same = same.filter(|entries| entries.len() > 1).collect();
    cores::each(same, |entries| sort(entries, depth + 8));
}

/// The eight bytes from `depth` on, with zeros after the end.
fn eight(text: &[u8], depth: usize) -> u64 {
    let rest = text.get(depth..).unwrap_or_default();
    let mut bytes = [0; 8];
    let count = rest.len().min(8);
    bytes[..count].copy_from_slice(&rest[..count]);
    u64::from_be_bytes(bytes)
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
