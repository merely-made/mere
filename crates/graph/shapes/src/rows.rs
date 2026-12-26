//! What a thread keeps of the nodes that it checks.

use mere::dataset::TermId;

use crate::Data;

/// The most rows of a node that are read at once. One with more is asked for each property.
const ROWS: usize = 256;

/// What the nodes that are being checked say, each as its properties and values in order.
#[derive(Debug, Default)]
pub struct Loaded {
    nodes: Vec<(TermId, Vec<(TermId, TermId)>)>,
    spare: Vec<Vec<(TermId, TermId)>>,
}

impl Loaded {
    /// Reads all rows of a node, if there are not too many.
    pub fn load(&mut self, data: &Data, node: TermId) -> bool {
        let mut rows = self.spare.pop().unwrap_or_default();
        let found = data.rows(Some(node), None, None).take(ROWS + 1);
        rows.extend(found.map(|row| (row.predicate, row.object)));
        if rows.len() > ROWS {
            self.keep(rows);
            return false;
        }
        rows.sort_unstable();
        if data.repeats() {
            rows.dedup();
        }
        self.nodes.push((node, rows));
        true
    }

    /// Forgets the node that was loaded last.
    pub fn unload(&mut self) {
        if let Some((_, rows)) = self.nodes.pop() {
            self.keep(rows);
        }
    }

    fn keep(&mut self, mut rows: Vec<(TermId, TermId)>) {
        rows.clear();
        self.spare.push(rows);
    }

    /// The properties and values of a node, if it is the one that was loaded last.
    pub fn rows(&self, node: TermId) -> Option<&[(TermId, TermId)]> {
        let (of, rows) = self.nodes.last()?;
        (*of == node).then_some(rows)
    }
}

/// How many verdicts a thread remembers for a shape.
const REMEMBERED: usize = 1 << 12;

/// The last verdicts for each shape, each in the place that its node has.
#[derive(Debug)]
pub struct Remembered<V> {
    shapes: Vec<Vec<Option<(TermId, V)>>>,
    places: usize,
}

impl<V: Copy> Remembered<V> {
    pub fn new(shapes: usize, terms: usize) -> Self {
        Self {
            shapes: vec![Vec::new(); shapes],
            places: terms.next_power_of_two().min(REMEMBERED),
        }
    }

    pub fn get(&self, shape: usize, node: TermId) -> Option<V> {
        let place = self.shapes[shape].get(self.place(node))?;
        place.filter(|(of, _)| *of == node).map(|(_, it)| it)
    }

    pub fn set(&mut self, shape: usize, node: TermId, verdict: V) {
        let place = self.place(node);
        let verdicts = &mut self.shapes[shape];
        if verdicts.is_empty() {
            verdicts.resize(self.places, None);
        }
        verdicts[place] = Some((node, verdict));
    }

    fn place(&self, node: TermId) -> usize {
        node.as_u32() as usize % self.places
    }
}
