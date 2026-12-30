//! The terms of a dataset by number, each once and in few bytes.

use std::hash::{BuildHasher, Hasher, RandomState};

use mere_rdfc::{write_canonical_iri, write_canonical_term};
use oxrdf::vocab::xsd;
use oxrdf::{
    BaseDirection, BlankNode, LiteralRef, NamedNode, NamedNodeRef, NamedOrBlankNode, Term, TermRef,
    Triple,
};
use quadstore::{HashIndex, TermId};
use texts::Texts;

#[cfg(test)]
pub(super) mod tests;
mod texts;

/// The number of a name is in the tag of a term, or in front of its text if it is not below this one.
const LONG: u32 = if cfg!(test) { 9 } else { (1 << 20) - 1 };

/// A copy is cheap and shares its memory with the original.
#[derive(Clone, Debug, Default)]
pub(crate) struct Terms {
    kept: AllKept,
    by_hash: HashIndex,
    names_by_hash: HashIndex,
}

#[derive(Clone, Debug, Default)]
struct AllKept {
    terms: Texts,
    /// Namespaces, datatypes and languages.
    names: Texts,
    hasher: RandomState,
    /// The hash of each term, while many are added.
    hashes: Option<Vec<u64>>,
    // A transient dictionary may split an index block after finishing a large
    // group. Never rescan the whole string during that split.
    #[cfg(feature = "query")]
    large_hashes: std::collections::BTreeMap<u32, u64>,
}

/// A term in the form in which it is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Kept<'a> {
    pub(crate) kind: Kind,
    pub(crate) name: &'a str,
    pub(crate) text: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// The name is the namespace.
    Iri,
    Blank,
    /// A blank node whose label is a number. The text has it as `digits`.
    Numbered,
    Simple,
    /// The name is the datatype.
    Typed,
    /// The name is the language.
    Language,
    LeftToRight,
    RightToLeft,
    /// The text has the numbers of the three terms as `digits`.
    Triple,
}

const KINDS: [Kind; 9] = [
    Kind::Iri,
    Kind::Blank,
    Kind::Numbered,
    Kind::Simple,
    Kind::Typed,
    Kind::Language,
    Kind::LeftToRight,
    Kind::RightToLeft,
    Kind::Triple,
];

impl<'a> Kept<'a> {
    /// The numbers of the terms in a triple.
    pub(crate) fn parts(&self) -> [u32; 3] {
        [0, 5, 10].map(|at| digits(&self.text[at..at + 5]) as u32)
    }

    pub(crate) fn literal(&self) -> Option<LiteralRef<'a>> {
        let Self { kind, name, text } = *self;
        let directed = LiteralRef::new_directional_language_tagged_literal_unchecked;
        Some(match kind {
            Kind::Simple => LiteralRef::new_simple_literal(text),
            Kind::Typed => LiteralRef::new_typed_literal(text, NamedNodeRef::new_unchecked(name)),
            Kind::Language => LiteralRef::new_language_tagged_literal_unchecked(text, name),
            Kind::LeftToRight => directed(text, name, BaseDirection::Ltr),
            Kind::RightToLeft => directed(text, name, BaseDirection::Rtl),
            Kind::Iri | Kind::Blank | Kind::Numbered | Kind::Triple => return None,
        })
    }
}

impl Terms {
    /// An empty store for many terms, which this one can `adopt` later. It takes more memory until it is `finished`.
    pub(super) fn for_many(&self) -> Self {
        let mut empty = Self::default();
        empty.kept.hasher = self.kept.hasher.clone();
        empty.kept.hashes = Some(Vec::new());
        empty
    }

    pub(super) fn finished(mut self) -> Self {
        self.kept.hashes = None;
        self
    }

    pub(crate) fn len(&self) -> usize {
        self.kept.terms.len()
    }

    pub(crate) fn memory_bytes(&self) -> usize {
        let hashes = self.kept.hashes.as_ref().map_or(0, Vec::capacity);
        self.kept.terms.memory_bytes()
            + self.kept.names.memory_bytes()
            + self.by_hash.memory_bytes()
            + self.names_by_hash.memory_bytes()
            + hashes * size_of::<u64>()
    }

    pub(crate) fn intern<'a>(&mut self, term: impl Into<TermRef<'a>>) -> TermId {
        let mut numbers = String::new();
        let kept = kept_form(term.into(), &mut numbers, |term| Some(self.intern(term)));
        let kept = kept.expect("every term gets a number");
        self.add(self.kept.hash(&kept), &kept)
    }

    /// Adds all terms of a store that this one gave out, in their order, and gives their numbers here.
    pub(super) fn adopt(&mut self, other: &Self) -> Vec<TermId> {
        let mut ids: Vec<TermId> = Vec::with_capacity(other.len());
        for number in 1..=other.len() as u32 {
            let id = TermId::from_u32(number).expect("numbers begin at 1");
            let mut kept = other.kept(id).expect("it has a number");
            let mut numbers = String::new();
            let mut hash = other.kept.hash_of(id);
            if kept.kind == Kind::Triple {
                for id in kept.parts() {
                    push_digits(&mut numbers, ids[id as usize - 1].as_u32().into(), 5);
                }
                kept.text = &numbers;
                hash = self.kept.hash(&kept);
            }
            ids.push(self.add(hash, &kept));
        }
        ids
    }

    fn add(&mut self, hash: u64, kept: &Kept<'_>) -> TermId {
        if let Some(id) = self.find(hash, kept) {
            return id;
        }
        let name = self.name(kept.name);
        let tag = |name: u32| name << 4 | kept.kind as u32;
        let terms = &mut self.kept.terms;
        let id = if name < LONG {
            terms.push(tag(name), ["", kept.text])
        } else {
            let mut number = String::new();
            push_digits(&mut number, name.into(), 5);
            terms.push(tag(LONG), [&number, kept.text])
        };
        if let Some(hashes) = &mut self.kept.hashes {
            hashes.push(hash);
        }
        self.by_hash.insert(hash, id, |id| self.kept.hash_of(id));
        id
    }

    pub(crate) fn lookup<'a>(&self, term: impl Into<TermRef<'a>>) -> Option<TermId> {
        let mut numbers = String::new();
        let kept = kept_form(term.into(), &mut numbers, |term| self.lookup(term))?;
        self.find(self.kept.hash(&kept), &kept)
    }

    // A large simple literal has a private block. Keep the same in-memory
    // dictionary hash and exact comparison as lookup, with checkpoints.
    #[cfg(feature = "query")]
    pub(crate) fn large(
        &self,
        text: &str,
        stop: &impl Fn() -> bool,
    ) -> Option<(u64, Option<TermId>)> {
        let mut h = self.kept.hasher.build_hasher();
        h.write_u8(Kind::Simple as u8);
        h.write(&[]);
        for block in text.as_bytes().chunks(1 << 16) {
            if stop() {
                return None;
            }
            h.write(block);
        }
        let hash = h.finish();
        let id = self.by_hash.find(hash, |id| {
            let Some(k) = self.kept(id) else { return false };
            k.kind == Kind::Simple
                && k.text.len() == text.len()
                && text
                    .as_bytes()
                    .chunks(1 << 16)
                    .zip(k.text.as_bytes().chunks(1 << 16))
                    .all(|(a, b)| !stop() && a == b)
        });
        (!stop()).then_some((hash, id))
    }

    #[cfg(feature = "query")]
    pub(crate) fn add_large(&mut self, hash: u64, text: String) -> TermId {
        let id = self.kept.terms.take_large(Kind::Simple as u32, text);
        self.kept.large_hashes.insert(id.as_u32(), hash);
        if let Some(hashes) = &mut self.kept.hashes {
            hashes.push(hash);
        }
        self.by_hash.insert(hash, id, |id| self.kept.hash_of(id));
        id
    }

    #[cfg(feature = "query")]
    pub(crate) fn large_string(&self, id: TermId) -> Option<std::sync::Arc<String>> {
        let s = self.kept.terms.shared(id)?;
        (self.kept(id)?.kind == Kind::Simple).then_some(s)
    }

    /// The number of a triple from those of its terms.
    pub(crate) fn lookup_triple(&self, terms: [TermId; 3]) -> Option<TermId> {
        let mut numbers = String::new();
        for id in terms {
            push_digits(&mut numbers, id.as_u32().into(), 5);
        }
        let (kind, name, text) = (Kind::Triple, "", numbers.as_str());
        let kept = Kept { kind, name, text };
        self.find(self.kept.hash(&kept), &kept)
    }

    /// Every namespace, datatype and language, without saying which it is.
    pub(super) fn names(&self) -> impl Iterator<Item = &str> {
        let names = &self.kept.names;
        (1..=names.len() as u32).filter_map(|id| Some(names.get(TermId::from_u32(id)?)?.1))
    }

    fn find(&self, hash: u64, kept: &Kept<'_>) -> Option<TermId> {
        self.by_hash
            .find(hash, |id| self.kept(id).as_ref() == Some(kept))
    }

    fn name(&mut self, name: &str) -> u32 {
        if name.is_empty() {
            return 0;
        }
        let AllKept { names, hasher, .. } = &mut self.kept;
        let hash = hasher.hash_one(name);
        let same = |id| names.get(id).is_some_and(|(_, text)| text == name);
        if let Some(id) = self.names_by_hash.find(hash, same) {
            return id.as_u32();
        }
        let id = names.push(0, ["", name]);
        self.names_by_hash.insert(hash, id, |id| {
            let (_, text) = names.get(id).expect("a name has a number");
            hasher.hash_one(text)
        });
        id.as_u32()
    }

    pub(crate) fn kept(&self, id: TermId) -> Option<Kept<'_>> {
        self.kept.get(id)
    }

    pub(crate) fn term(&self, id: TermId) -> Option<Term> {
        let kept = self.kept(id)?;
        let Kept { kind, name, text } = kept;
        Some(match kind {
            Kind::Iri => NamedNode::new_unchecked([name, text].concat()).into(),
            Kind::Blank => BlankNode::new_unchecked(text).into(),
            Kind::Numbered => BlankNode::new_from_unique_id(digits(text)).into(),
            Kind::Triple => {
                let [subject, property, object] = kept.parts().map(TermId::from_u32);
                Term::Triple(Box::new(Triple {
                    subject: node(self.term(subject?)?),
                    predicate: predicate(self.term(property?)?),
                    object: self.term(object?)?,
                }))
            },
            _ => kept.literal()?.into_owned().into(),
        })
    }
}

impl AllKept {
    #[inline]
    fn get(&self, id: TermId) -> Option<Kept<'_>> {
        let (tag, mut text) = self.terms.get(id)?;
        let mut name = tag >> 4;
        if name == LONG {
            let (number, rest) = text.split_at(5);
            (name, text) = (digits(number) as u32, rest);
        }
        let name = TermId::from_u32(name).and_then(|name| self.names.get(name));
        Some(Kept {
            kind: KINDS[tag as usize & 15],
            name: name.map_or("", |(_, name)| name),
            text,
        })
    }

    fn hash_of(&self, id: TermId) -> u64 {
        #[cfg(feature = "query")]
        if let Some(hash) = self.large_hashes.get(&id.as_u32()) {
            return *hash;
        }
        match &self.hashes {
            Some(hashes) => hashes[id.as_u32() as usize - 1],
            None => self.hash(&self.get(id).expect("it has a number")),
        }
    }

    fn hash(&self, kept: &Kept<'_>) -> u64 {
        let mut hasher = self.hasher.build_hasher();
        hasher.write_u8(kept.kind as u8);
        hasher.write(kept.name.as_bytes());
        for block in kept.text.as_bytes().chunks(1 << 16) {
            hasher.write(block);
        }
        hasher.finish()
    }
}

impl mere_rdfc::Terms for Terms {
    fn count(&self) -> usize {
        self.len()
    }

    fn write(&self, number: u32, text: &mut String) {
        let id = TermId::from_u32(number).expect("numbers begin at 1");
        let kept = self.kept(id).expect("it has a number");
        match kept.literal() {
            Some(literal) => write_canonical_term(literal.into(), text),
            None if kept.kind == Kind::Iri => write_canonical_iri([kept.name, kept.text], text),
            None => {
                let term = self.term(id).expect("it has a number");
                write_canonical_term(term.as_ref(), text);
            },
        }
    }
}

/// # Panics
///
/// If it is a literal or a triple. A statement is never about one.
pub(crate) fn node(term: Term) -> NamedOrBlankNode {
    NamedOrBlankNode::try_from(term).expect("subjects and graph names are IRIs or blank nodes")
}

/// # Panics
///
/// If it is not an IRI.
pub(crate) fn predicate(term: Term) -> NamedNode {
    NamedNode::try_from(term).expect("predicates are IRIs")
}

/// `id` gives the numbers of the terms in a triple. If one has none, the triple has none. `numbers` is empty and
/// holds what has to be written for the text.
fn kept_form<'a>(
    term: TermRef<'a>,
    numbers: &'a mut String,
    mut id: impl FnMut(TermRef<'a>) -> Option<TermId>,
) -> Option<Kept<'a>> {
    let (kind, name, text) = match term {
        TermRef::NamedNode(node) => {
            let (namespace, local) = split(node.as_str());
            (Kind::Iri, namespace, local)
        },
        TermRef::BlankNode(node) => match node.unique_id() {
            Some(number) => {
                push_digits(numbers, number, 19);
                (Kind::Numbered, "", numbers.as_str())
            },
            None => (Kind::Blank, "", node.as_str()),
        },
        TermRef::Literal(literal) => {
            let kind = match (literal.language(), literal.direction()) {
                (Some(_), Some(BaseDirection::Ltr)) => Kind::LeftToRight,
                (Some(_), Some(BaseDirection::Rtl)) => Kind::RightToLeft,
                (Some(_), None) => Kind::Language,
                (None, _) if literal.datatype() == xsd::STRING => Kind::Simple,
                (None, _) => Kind::Typed,
            };
            let name = match kind {
                Kind::Simple => "",
                Kind::Typed => literal.datatype().as_str(),
                _ => literal.language().unwrap_or_default(),
            };
            (kind, name, literal.value())
        },
        TermRef::Triple(triple) => {
            let parts = [
                triple.subject.as_ref().into(),
                triple.predicate.as_ref().into(),
                triple.object.as_ref(),
            ];
            for part in parts {
                push_digits(numbers, id(part)?.as_u32().into(), 5);
            }
            (Kind::Triple, "", numbers.as_str())
        },
    };
    Some(Kept { kind, name, text })
}

/// The namespace goes up to the last `/`, `#` or `:` that is not the end of the IRI.
fn split(iri: &str) -> (&str, &str) {
    let before = &iri.as_bytes()[..iri.len().saturating_sub(1)];
    let end = before
        .iter()
        .rposition(|byte| matches!(byte, b'/' | b'#' | b':'));
    iri.split_at(end.map_or(0, |end| end + 1))
}

/// Writes a number as characters of 7 bits each, because a text has to be UTF-8.
fn push_digits(text: &mut String, number: u128, count: u32) {
    text.extend((0..count).map(|at| char::from((number >> (7 * at)) as u8 & 0x7F)));
}

fn digits(text: &str) -> u128 {
    text.bytes()
        .rev()
        .fold(0, |number, digit| number << 7 | u128::from(digit))
}
