//! The JSON reader reports bytes. Record continuation bytes on the serial
//! fallback path, not the input text. ASCII blocks need no entries.
use super::{Failure, Watch};
use std::io::{self, Read};
use std::sync::{Arc, Mutex, atomic::Ordering};

#[derive(Default)]
struct Columns {
    offset: u64,
    blocks: Vec<(u64, u64)>,
}

impl Columns {
    fn add(&mut self, bytes: &[u8]) {
        if !bytes.is_ascii() {
            for (i, &b) in bytes.iter().enumerate() {
                if b & 0xc0 == 0x80 {
                    let pos = self.offset + i as u64;
                    let block = pos / 64;
                    let bit = 1u64 << (pos % 64);
                    if let Some((last, bits)) = self.blocks.last_mut()
                        && *last == block
                    {
                        *bits |= bit;
                    } else {
                        self.blocks.push((block, bit));
                    }
                }
            }
        }
        self.offset += bytes.len() as u64;
    }

    fn characters(&self, end: u64, column: u64) -> u64 {
        let start = end.saturating_sub(column);
        let first = self.blocks.partition_point(|(i, _)| *i < start / 64);
        let mut count = column;
        for &(i, mut bits) in &self.blocks[first..] {
            if i * 64 >= end {
                break;
            }
            if i == start / 64 {
                bits &= u64::MAX << (start % 64);
            }
            if i == end / 64 {
                bits &= (1u64 << (end % 64)) - 1;
            }
            count -= u64::from(bits.count_ones());
        }
        count
    }
}

pub(super) struct Locations(Arc<Mutex<Columns>>);

impl Locations {
    pub(super) fn failure(&self, error: oxjsonld::JsonLdParseError) -> Failure {
        let columns = self.0.lock().unwrap();
        Failure::json(error, |end, column| columns.characters(end, column))
    }
}

struct Tracked<'a, R> {
    inner: R,
    columns: Arc<Mutex<Columns>>,
    watch: &'a Watch<'a>,
}

impl<R: Read> Read for Tracked<'_, R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buffer)?;
        let mut columns = self.columns.lock().unwrap();
        columns.add(&buffer[..n]);
        let bytes = columns.blocks.capacity() * size_of::<(u64, u64)>();
        self.watch.columns.store(bytes as u64, Ordering::Relaxed);
        if self
            .watch
            .options
            .limits
            .memory
            .is_some_and(|limit| bytes > limit)
        {
            return Err(io::Error::other("JSON column index exceeds the load limit"));
        }
        Ok(n)
    }
}

pub(super) fn tracked<'a, R: Read + Send + 'a>(
    inner: R,
    watch: &'a Watch<'a>,
) -> (impl Read + Send + 'a, Locations) {
    let columns = Arc::new(Mutex::new(Columns::default()));
    (
        Tracked {
            inner,
            columns: Arc::clone(&columns),
            watch,
        },
        Locations(columns),
    )
}
