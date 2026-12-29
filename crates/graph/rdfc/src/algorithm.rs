use std::collections::{BTreeMap, HashMap};

use sha2::{Digest, Sha256, Sha384};

use crate::lines::{Lines, write_line};
use crate::{CanonicalRows, Error, HashAlgorithm, Options, Terms, cores};

/// The blank nodes that one core takes at a time.
const PIECE: u32 = if cfg!(test) { 3 } else { 1 << 8 };

/// One of SHA-256 has zeros at the end.
type Hash = [u8; 48];

struct Budget {
    calls: usize,
    permutations: usize,
    max_calls: Option<usize>,
    max_permutations: Option<usize>,
}

impl Budget {
    fn call(&mut self) -> Result<(), Error> {
        self.calls += 1;
        match self.max_calls {
            Some(limit) if self.calls > limit => Err(Error::HndqCallLimitExceeded(limit)),
            _ => Ok(()),
        }
    }

    fn permutation(&mut self) -> Result<(), Error> {
        self.permutations += 1;
        match self.max_permutations {
            Some(limit) if self.permutations > limit => Err(Error::PermutationLimitExceeded(limit)),
            _ => Ok(()),
        }
    }
}

/// Labels that begin with `_:b`, by blank node.
#[derive(Clone, Default)]
struct Issuer {
    labels: HashMap<u32, usize>,
    order: Vec<u32>,
}

impl Issuer {
    fn issue(&mut self, blank: u32) -> usize {
        *self.labels.entry(blank).or_insert_with(|| {
            self.order.push(blank);
            self.order.len() - 1
        })
    }
}

struct Permutations {
    items: Vec<u32>,
    started: bool,
}

impl Permutations {
    fn new(mut items: Vec<u32>) -> Self {
        items.sort_unstable();
        Self {
            items,
            started: false,
        }
    }
}

impl Iterator for Permutations {
    type Item = Vec<u32>;

    fn next(&mut self) -> Option<Self::Item> {
        if !self.started {
            self.started = true;
            return Some(self.items.clone());
        }
        let a = &mut self.items;
        let i = (0..a.len().checked_sub(1)?)
            .rev()
            .find(|&i| a[i] < a[i + 1])?;
        let j = (i + 1..a.len()).rev().find(|&j| a[j] > a[i])?;
        a.swap(i, j);
        a[i + 1..].reverse();
        Some(a.clone())
    }
}

/// The rows that mention a blank node, for each of them.
struct Mentions {
    ends: Vec<usize>,
    rows: Vec<u32>,
}

impl Mentions {
    fn of(lines: &Lines, blanks: usize) -> Self {
        let mut ends = vec![0; blanks + 1];
        each_mention(lines, |blank, _| ends[blank as usize + 1] += 1);
        for at in 1..ends.len() {
            ends[at] += ends[at - 1];
        }
        // While the rows are filled in, an end is the place for the next row.
        let mut rows = vec![0; ends[blanks]];
        each_mention(lines, |blank, row| {
            rows[ends[blank as usize]] = row;
            ends[blank as usize] += 1;
        });
        Self { ends, rows }
    }

    fn get(&self, blank: u32) -> &[u32] {
        let at = blank as usize;
        let start = at.checked_sub(1).map_or(0, |before| self.ends[before]);
        &self.rows[start..self.ends[at]]
    }
}

/// A row that mentions a blank node twice counts once.
fn each_mention(lines: &Lines, mut found: impl FnMut(u32, u32)) {
    for (row, codes) in (0..).zip(&lines.rows) {
        let [subject, _, object, graph] = codes.map(|code| lines.blank(code));
        let object = object.filter(|_| object != subject);
        let graph = graph.filter(|_| graph != subject && graph != object);
        for blank in [subject, object, graph].into_iter().flatten() {
            found(blank, row);
        }
    }
}

struct Canonicalizer<'a> {
    lines: &'a Lines,
    hash: HashAlgorithm,
    mentions: Mentions,
    /// What Hash First Degree Quads gives for each blank node.
    first: Vec<Hash>,
    /// The number of the canonical label of each blank node.
    canonical: Vec<Option<u32>>,
    issued: u32,
}

pub(crate) fn canonicalize_rows(
    terms: &impl Terms,
    rows: Vec<[u32; 4]>,
    options: &Options,
) -> Result<CanonicalRows, Error> {
    let (lines, blanks) = Lines::without_labels(terms, rows)?;
    let mut state = Canonicalizer {
        lines: &lines,
        hash: options.hash,
        mentions: Mentions::of(&lines, blanks.len()),
        first: Vec::new(),
        canonical: vec![None; blanks.len()],
        issued: 0,
    };
    let (calls, permutations) = options.limits(blanks.len());
    let mut budget = Budget {
        calls: 0,
        permutations: 0,
        max_calls: Some(calls),
        max_permutations: Some(permutations),
    };
    state.run(&mut budget)?;
    let label = |label: &Option<u32>| label.expect("each blank node gets a label");
    let labels: Vec<_> = state.canonical.iter().map(label).collect();
    Ok(CanonicalRows {
        lines: lines.labelled(&labels),
        issued: blanks.into_iter().zip(labels).collect(),
        hndq_calls: budget.calls,
        permutations: budget.permutations,
    })
}

impl Canonicalizer<'_> {
    fn run(&mut self, budget: &mut Budget) -> Result<(), Error> {
        let count = self.canonical.len() as u32;
        let pieces = (0..count).step_by(PIECE as usize);
        let first = cores::each(pieces.collect(), |start| {
            let (mut rows, mut text) = (Vec::new(), String::new());
            let blanks = start..count.min(start + PIECE);
            let hash = |blank| self.hash_first_degree_quads(blank, &mut rows, &mut text);
            blanks.map(hash).collect::<Vec<_>>()
        });
        self.first = first.concat();

        let mut by_hash: Vec<u32> = (0..count).collect();
        cores::sort_by_key(&mut by_hash, |&blank| (self.first[blank as usize], blank));
        let same = |a: &u32, b: &u32| self.first[*a as usize] == self.first[*b as usize];
        let groups: Vec<_> = by_hash.chunk_by(same).collect();
        for blanks in &groups {
            if let [blank] = blanks {
                self.canonical[*blank as usize] = Some(self.issued);
                self.issued += 1;
            }
        }
        for blanks in groups.into_iter().filter(|blanks| blanks.len() > 1) {
            let mut results = Vec::new();
            for &blank in blanks {
                if self.canonical[blank as usize].is_some() {
                    continue;
                }
                let mut issuer = Issuer::default();
                issuer.issue(blank);
                results.push(self.hash_n_degree_quads(blank, &issuer, budget)?);
            }
            results.sort_by_key(|(_, hash)| *hash);
            for blank in results.into_iter().flat_map(|(issuer, _)| issuer.order) {
                let label = &mut self.canonical[blank as usize];
                if label.is_none() {
                    *label = Some(self.issued);
                    self.issued += 1;
                }
            }
        }
        Ok(())
    }

    fn hash_first_degree_quads(
        &self,
        reference: u32,
        rows: &mut Vec<[(u8, u32); 4]>,
        text: &mut String,
    ) -> Hash {
        // `_:a` comes before `_:z`, and both come after everything else.
        let place = |code| match self.lines.blank(code) {
            None => (0, code),
            Some(blank) if blank == reference => (1, 0),
            Some(_) => (2, 0),
        };
        rows.clear();
        let mentions = self.mentions.get(reference).iter();
        rows.extend(mentions.map(|&row| self.lines.rows[row as usize].map(place)));
        rows.sort_unstable();
        text.clear();
        for row in rows {
            let texts = row.map(|place| match place {
                (0, 0) => None,
                (0, code) => Some(self.lines.text_of(code)),
                (1, _) => Some("_:a"),
                _ => Some("_:z"),
            });
            write_line(texts, text);
        }
        self.hash(text)
    }

    /// The canonical label of a blank node, or the one that `issuer` gave it.
    fn write_label(&self, blank: u32, issuer: &Issuer, text: &mut String) -> bool {
        let (prefix, number) = match self.canonical[blank as usize] {
            Some(number) => ("_:c14n", number as usize),
            None => match issuer.labels.get(&blank) {
                Some(&number) => ("_:b", number),
                None => return false,
            },
        };
        text.push_str(prefix);
        text.push_str(&number.to_string());
        true
    }

    fn hash_related_blank_node(
        &self,
        related: u32,
        predicate: &str,
        issuer: &Issuer,
        position: char,
    ) -> Hash {
        let mut input = String::from(position);
        if position != 'g' {
            input.push_str(predicate);
        }
        if !self.write_label(related, issuer, &mut input) {
            self.write_hex(&self.first[related as usize], &mut input);
        }
        self.hash(&input)
    }

    fn hash_n_degree_quads(
        &self,
        identifier: u32,
        issuer: &Issuer,
        budget: &mut Budget,
    ) -> Result<(Issuer, Hash), Error> {
        budget.call()?;
        let mut issuer = issuer.clone();
        let mut h_n = BTreeMap::<Hash, Vec<u32>>::new();
        for &row in self.mentions.get(identifier) {
            let [subject, predicate, object, graph] = self.lines.rows[row as usize];
            let predicate = without_escapes(self.lines.text_of(predicate));
            for (code, position) in [(subject, 's'), (object, 'o'), (graph, 'g')] {
                let related = self.lines.blank(code);
                let Some(related) = related.filter(|related| *related != identifier) else {
                    continue;
                };
                let hash = self.hash_related_blank_node(related, &predicate, &issuer, position);
                h_n.entry(hash).or_default().push(related);
            }
        }
        let mut data_to_hash = String::new();
        for (related_hash, blank_node_list) in h_n {
            self.write_hex(&related_hash, &mut data_to_hash);
            let mut chosen_path = String::new();
            let mut chosen_issuer = Issuer::default();
            let is_worse = |path: &str, chosen: &str| {
                !chosen.is_empty() && path.len() >= chosen.len() && path > chosen
            };
            'perm: for p in Permutations::new(blank_node_list) {
                budget.permutation()?;
                let mut issuer_copy = issuer.clone();
                let mut path = String::new();
                let mut recursion_list = Vec::new();
                for related in p {
                    if !self.write_label(related, &issuer_copy, &mut path) {
                        recursion_list.push(related);
                        issuer_copy.issue(related);
                        self.write_label(related, &issuer_copy, &mut path);
                    }
                    if is_worse(&path, &chosen_path) {
                        continue 'perm;
                    }
                }
                for related in recursion_list {
                    let (result_issuer, result_hash) =
                        self.hash_n_degree_quads(related, &issuer_copy, budget)?;
                    self.write_label(related, &issuer_copy, &mut path);
                    path.push('<');
                    self.write_hex(&result_hash, &mut path);
                    path.push('>');
                    issuer_copy = result_issuer;
                    if is_worse(&path, &chosen_path) {
                        continue 'perm;
                    }
                }
                if chosen_path.is_empty() || path < chosen_path {
                    chosen_path = path;
                    chosen_issuer = issuer_copy;
                }
            }
            data_to_hash.push_str(&chosen_path);
            issuer = chosen_issuer;
        }
        Ok((issuer, self.hash(&data_to_hash)))
    }

    fn hash(&self, input: &str) -> Hash {
        let mut hash = [0; 48];
        match self.hash {
            HashAlgorithm::Sha256 => hash[..32].copy_from_slice(&Sha256::digest(input)),
            HashAlgorithm::Sha384 => hash.copy_from_slice(&Sha384::digest(input)),
        }
        hash
    }

    fn write_hex(&self, hash: &Hash, text: &mut String) {
        let bytes = match self.hash {
            HashAlgorithm::Sha256 => 32,
            HashAlgorithm::Sha384 => 48,
        };
        for byte in &hash[..bytes] {
            for digit in [byte >> 4, byte & 15] {
                text.extend(char::from_digit(digit.into(), 16));
            }
        }
    }
}

/// An IRI in brackets as it is hashed for a related blank node, from its canonical form.
fn without_escapes(iri: &str) -> String {
    let mut parts = iri.split("\\u");
    let mut text = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let (code, rest) = part.split_at(4);
        let code = u32::from_str_radix(code, 16).expect("four digits come after the escape");
        text.extend(char::from_u32(code));
        text.push_str(rest);
    }
    text
}

#[cfg(test)]
mod tests;
