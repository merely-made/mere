//! Texts by number, one after another in large chunks.

use std::sync::Arc;

use quadstore::{TermId, next_id};

/// The most bytes in a chunk of text. A longer text has a chunk of its own.
const CHUNK: usize = 1 << 16;
/// The most entries in a chunk of them.
const ENTRIES: usize = 1 << 13;
/// The bits of an entry that are for the tag.
const TAG: u32 = 24;

/// A copy is cheap and shares the chunks. What is added after that copies the last of them at most.
#[derive(Clone, Debug, Default)]
pub(super) struct Texts {
    chunks: Vec<Arc<String>>,
    /// For each text the chunk, where it begins there, and its tag.
    entries: Vec<Arc<Vec<u64>>>,
}

impl Texts {
    pub(super) fn len(&self) -> usize {
        let last = self.entries.last().map_or(0, |last| last.len());
        self.entries.len().saturating_sub(1) * ENTRIES + last
    }

    /// Adds a text, which is given in two pieces, and a tag of 24 bits.
    pub(super) fn push(&mut self, tag: u32, text: [&str; 2]) -> TermId {
        let id = next_id(self.len());
        let length = text[0].len() + text[1].len();
        // An empty text needs a place too.
        let fits = |chunk: &Arc<String>| chunk.len() + length.max(1) <= CHUNK;
        if !self.chunks.last().is_some_and(fits) {
            self.chunks.push(Arc::default());
        }
        let at = self.chunks.len() - 1;
        assert!(at < 1 << 24, "no more than a terabyte of text");
        let chunk = Arc::make_mut(&mut self.chunks[at]);
        let place = at * CHUNK + chunk.len();
        chunk.extend(text);

        self.entry_for(id, place, tag)
    }

    #[cfg(feature = "query")]
    pub(super) fn take_large(&mut self, tag: u32, text: String) -> TermId {
        let id = next_id(self.len());
        let at = self.chunks.len();
        assert!(at < 1 << 24);
        self.chunks.push(Arc::new(text));
        self.entry_for(id, at * CHUNK, tag)
    }

    #[cfg(feature = "query")]
    pub(super) fn shared(&self, id: TermId) -> Option<Arc<String>> {
        let (chunk, offset) = place(self.entry(id.as_u32() as usize - 1)?);
        let value = self.chunks.get(chunk)?;
        (offset == 0 && value.len() > CHUNK).then(|| Arc::clone(value))
    }

    fn entry_for(&mut self, id: TermId, place: usize, tag: u32) -> TermId {
        if !self.entries.last().is_some_and(|last| last.len() < ENTRIES) {
            self.entries.push(Arc::default());
        }
        let entries = self.entries.last_mut().expect("there is a last one");
        Arc::make_mut(entries).push((place as u64) << TAG | u64::from(tag));
        id
    }

    /// The tag of a text, and the text.
    #[inline]
    pub(super) fn get(&self, id: TermId) -> Option<(u32, &str)> {
        let at = id.as_u32() as usize - 1;
        let entry = self.entry(at)?;
        let (chunk, start) = place(entry);
        let text = &self.chunks[chunk];
        // It ends where the next one begins.
        let next = self.entry(at + 1).map(place).filter(|next| next.0 == chunk);
        let end = next.map_or(text.len(), |next| next.1);
        Some((entry as u32 & ((1 << TAG) - 1), &text[start..end]))
    }

    fn entry(&self, at: usize) -> Option<u64> {
        self.entries.get(at / ENTRIES)?.get(at % ENTRIES).copied()
    }

    pub(super) fn memory_bytes(&self) -> usize {
        let texts = self
            .chunks
            .iter()
            .map(|chunk| size_of::<String>() + chunk.capacity());
        let entries = self
            .entries
            .iter()
            .map(|chunk| size_of::<Vec<u64>>() + chunk.capacity() * size_of::<u64>());
        (self.chunks.capacity() + self.entries.capacity()) * size_of::<usize>()
            + texts
                .chain(entries)
                .map(|bytes| bytes + 2 * size_of::<usize>())
                .sum::<usize>()
    }
}

fn place(entry: u64) -> (usize, usize) {
    let place = (entry >> TAG) as usize;
    (place / CHUNK, place % CHUNK)
}
