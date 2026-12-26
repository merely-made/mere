use crate::texts::Texts;
use crate::{Error, Terms, cores};

/// The rows that one core takes at a time.
const PIECE: usize = if cfg!(test) { 3 } else { 1 << 12 };

/// Statements in the order of their canonical lines, each once.
#[derive(Debug, Default)]
pub struct Lines {
    /// The codes of subjects, predicates, objects and graphs: 0 for the default graph, then `terms`, then `blanks`.
    pub(crate) rows: Vec<[u32; 4]>,
    terms: Sorted,
    /// Those with a canonical label.
    blanks: Sorted,
}

/// Texts by their place in the order.
#[derive(Debug, Default)]
struct Sorted {
    texts: Texts,
    order: Vec<u32>,
}

impl Sorted {
    fn of<T: Copy + Sync>(items: &[T], write: impl Fn(T, &mut String) + Sync) -> Self {
        let texts = Texts::of(items, write);
        let order = texts.order();
        Self { texts, order }
    }

    fn get(&self, at: u32) -> &str {
        self.texts.get(self.order[at as usize])
    }

    /// The place of the first text that does not come before this one.
    fn find(&self, text: &str) -> usize {
        self.order.partition_point(|&at| self.texts.get(at) < text)
    }
}

impl Lines {
    /// The statements of these rows. A row has the numbers of a subject, a predicate, an object and a graph, and 0
    /// is the default graph. Blank nodes keep their labels.
    pub fn of(terms: &impl Terms, mut rows: Vec<[u32; 4]>) -> Self {
        let used = used(terms, &rows);
        let terms = Sorted::of(&used, |number, text| terms.write(number, text));
        Self::coded(terms, &used, &[], &mut rows).sorted()
    }

    /// For RDFC-1.0. The codes of blank nodes are in the order of their numbers. They have no text until they are
    /// `labelled`. Their places in `text_at` come with the lines.
    pub(crate) fn without_labels(
        terms: &impl Terms,
        mut rows: Vec<[u32; 4]>,
    ) -> Result<(Self, Vec<u32>), Error> {
        let used = used(terms, &rows);
        let mut terms = Sorted::of(&used, |number, text| terms.write(number, text));
        let triple = terms.order.get(terms.find("<<("));
        if triple.is_some_and(|&at| terms.texts.get(at).starts_with("<<(")) {
            return Err(Error::TripleTerm);
        }
        // `"` and `<` come before `_`.
        let mut blanks = terms.order.split_off(terms.find("_"));
        blanks.sort_unstable();
        Ok((Self::coded(terms, &used, &blanks, &mut rows), blanks))
    }

    fn coded(mut terms: Sorted, used: &[u32], blanks: &[u32], rows: &mut Vec<[u32; 4]>) -> Self {
        let mut codes = vec![0; used.last().map_or(0, |&last| last as usize) + 1];
        let mut last = None;
        let mut code = 0;
        let all = terms.order.len();
        let texts = &terms.texts;
        terms.order.retain(|&at| {
            let text = Some(texts.get(at));
            let is_new = text != last;
            last = text;
            code += u32::from(is_new);
            codes[used[at as usize] as usize] = code;
            is_new
        });
        for (code, &at) in (code + 1..).zip(blanks) {
            codes[used[at as usize] as usize] = code;
        }
        cores::each(
            rows.chunks_mut(PIECE).collect(),
            |rows: &mut [[u32; 4]]| {
                let code = |number| codes[number as usize];
                rows.iter_mut().for_each(|row| *row = row.map(code));
            },
        );
        let lines = Self {
            rows: std::mem::take(rows),
            blanks: Sorted::default(),
            terms,
        };
        // Two terms can have one text, such as those whose languages differ in capitals.
        match lines.terms.order.len() < all {
            true => lines.sorted(),
            false => lines,
        }
    }

    fn sorted(mut self) -> Self {
        cores::sort_by_key(&mut self.rows, |row| *row);
        self.rows.dedup();
        self
    }

    /// Which of the blank nodes it is.
    pub(crate) fn blank(&self, code: u32) -> Option<u32> {
        code.checked_sub(self.terms.order.len() as u32 + 1)
    }

    /// Gives each blank node the label with its number in `canonical`.
    pub(crate) fn labelled(mut self, canonical: &[u32]) -> Self {
        let numbers: Vec<_> = (0..canonical.len()).collect();
        self.blanks = Sorted::of(&numbers, |number, text| {
            text.push_str("_:c14n");
            text.push_str(&number.to_string());
        });
        let first = self.terms.order.len() as u32 + 1;
        let mut codes = vec![0; canonical.len()];
        for (code, &number) in (first..).zip(&self.blanks.order) {
            codes[number as usize] = code;
        }
        for code in self.rows.iter_mut().flatten() {
            if let Some(blank) = code.checked_sub(first) {
                *code = codes[canonical[blank as usize] as usize];
            }
        }
        self.sorted()
    }

    /// The text of a code above 0.
    pub(crate) fn text_of(&self, code: u32) -> &str {
        match self.blank(code) {
            None => self.terms.get(code - 1),
            Some(at) => self.blanks.get(at),
        }
    }

    /// The text that a term had before it got a code.
    pub(crate) fn text_at(&self, at: u32) -> &str {
        self.terms.texts.get(at)
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// Gives all lines to `write` in their order, many at a time.
    pub fn write(&self, mut write: impl FnMut(&str)) {
        for rows in self.rows.chunks(PIECE * 4 * cores::count()) {
            let texts = cores::each(rows.chunks(PIECE).collect(), |rows: &[[u32; 4]]| {
                let mut text = String::new();
                for &row in rows {
                    let texts = row.map(|code| (code > 0).then(|| self.text_of(code)));
                    write_line(texts, &mut text);
                }
                text
            });
            texts.iter().for_each(|text| write(text));
        }
    }

    pub fn text(&self) -> String {
        let bytes = cores::each(self.rows.chunks(PIECE).collect(), |rows: &[[u32; 4]]| {
            let codes = rows.iter().flatten().filter(|&&code| code > 0);
            let texts: usize = codes.map(|&code| self.text_of(code).len() + 1).sum();
            texts + 2 * rows.len()
        });
        let mut all = String::with_capacity(bytes.iter().sum());
        self.write(|text| all.push_str(text));
        all
    }
}

/// The numbers in these rows, each once and in their order.
fn used(terms: &impl Terms, rows: &[[u32; 4]]) -> Vec<u32> {
    let mut is_used = vec![false; terms.count() + 1];
    for &number in rows.iter().flatten() {
        is_used[number as usize] = true;
    }
    (1..)
        .zip(&is_used[1..])
        .filter(|(_, is_used)| **is_used)
        .map(|(number, _)| number)
        .collect()
}

/// Writes a statement from the texts of its terms. The default graph has none.
pub(crate) fn write_line(texts: [Option<&str>; 4], line: &mut String) {
    for text in texts.into_iter().flatten() {
        line.push_str(text);
        line.push(' ');
    }
    line.push_str(".\n");
}

#[cfg(test)]
#[path = "lines_tests.rs"]
mod tests;
