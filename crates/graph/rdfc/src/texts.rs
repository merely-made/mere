use crate::cores;

/// The texts that one core writes before it takes more.
const PIECE: usize = if cfg!(test) { 3 } else { 1 << 10 };
/// Fewer texts than this are compared as a whole, and so are those that are the same for longer than this.
const FEW: usize = if cfg!(test) { 3 } else { 1 << 5 };
const LONG: usize = if cfg!(test) { 24 } else { 1 << 8 };

/// Many texts, which all cores write and sort.
#[derive(Debug, Default)]
pub struct Texts {
    pieces: Vec<Piece>,
}

#[derive(Debug)]
struct Piece {
    text: String,
    ends: Vec<usize>,
}

impl Texts {
    /// The texts that `write` adds for each of the items.
    pub fn of<T: Copy + Sync>(items: &[T], write: impl Fn(T, &mut String) + Sync) -> Self {
        let pieces = cores::each(items.chunks(PIECE).collect(), |items: &[T]| {
            let mut text = String::new();
            let end = |&item: &T| {
                write(item, &mut text);
                text.len()
            };
            let ends = items.iter().map(end).collect();
            text.shrink_to_fit();
            Piece { text, ends }
        });
        Self { pieces }
    }

    /// The text of the item that had this place in the list.
    ///
    /// # Panics
    ///
    /// If the list had no such place.
    pub fn get(&self, at: u32) -> &str {
        let at = at as usize;
        let Piece { text, ends } = &self.pieces[at / PIECE];
        let at = at % PIECE;
        let start = at.checked_sub(1).map_or(0, |before| ends[before]);
        &text[start..ends[at]]
    }

    /// The places in the order of their texts, byte by byte. The places of equal texts come in any order.
    pub fn order(&self) -> Vec<u32> {
        let count = self.pieces.iter().map(|piece| piece.ends.len()).sum();
        let mut entries = Vec::with_capacity(count);
        for Piece { text, ends } in &self.pieces {
            let mut start = 0;
            for &end in ends {
                let at = entries.len() as u32;
                let text = &text.as_bytes()[start..end];
                entries.push(Entry { next: 0, text, at });
                start = end;
            }
        }
        sort(&mut entries, 0);
        entries.iter().map(|entry| entry.at).collect()
    }
}

struct Entry<'a> {
    /// The part of the text that is compared next. It is here because reading a text takes much longer.
    next: u64,
    text: &'a [u8],
    at: u32,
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
    let count = entries.len();
    let same = entries.chunk_by_mut(|a, b| a.next == b.next);
    let same = same.filter(|entries| entries.len() > 1);
    let go_on = |entries: &mut [Entry<'_>]| sort(entries, depth + 8);
    // It takes a while to wake another core.
    if count < PIECE {
        same.for_each(go_on);
    } else {
        cores::each(same.collect(), go_on);
    }
}

/// The eight bytes from `depth` on, with zeros after the end.
fn eight(text: &[u8], depth: usize) -> u64 {
    let rest = text.get(depth..).unwrap_or_default();
    let mut bytes = [0; 8];
    let count = rest.len().min(8);
    bytes[..count].copy_from_slice(&rest[..count]);
    u64::from_be_bytes(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::Random;

    #[test]
    fn texts_come_in_the_order_of_their_bytes() {
        for seed in 1..=200 {
            let mut random = Random::new(seed);
            let count = [0, 1, 2, 3, 4, 30, 200][seed as usize % 7];
            let text = |random: &mut Random| {
                let same = "eight...".repeat(random.below(5) as usize);
                let end =
                    ["", "a", "aa", "aaaaaaaa", "\0", "a\0", "é", "z"][random.below(8) as usize];
                format!("{same}{end}")
            };
            let mut wanted: Vec<_> = (0..count).map(|_| text(&mut random)).collect();
            let places: Vec<_> = (0..count).collect();
            let texts = Texts::of(&places, |at, text| text.push_str(&wanted[at]));
            for (at, text) in (0..).zip(&wanted) {
                assert_eq!(texts.get(at), text);
            }
            let mut order = texts.order();
            let found: Vec<_> = order.iter().map(|&at| texts.get(at).to_owned()).collect();
            wanted.sort();
            assert_eq!(found, wanted, "seed {seed}");
            order.sort_unstable();
            assert!(order.into_iter().eq(0..count as u32), "each place once");
        }
    }
}
