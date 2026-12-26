mod define;
mod inverse;
mod process;

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use serde_json::Value;

use crate::iri;
use crate::keyword::{is_keyword, resembles_keyword};

pub(crate) use inverse::{Inverse, Selector, language_key};
pub(crate) use process::Step;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Direction {
    LeftToRight,
    RightToLeft,
}

impl Direction {
    pub(crate) fn parse(text: &str) -> Option<Self> {
        match text {
            "ltr" => Some(Self::LeftToRight),
            "rtl" => Some(Self::RightToLeft),
            _ => None,
        }
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::LeftToRight => "ltr",
            Self::RightToLeft => "rtl",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct Container(u8);

impl Container {
    pub(crate) const NONE: Self = Self(0);
    pub(crate) const GRAPH: Self = Self(1);
    pub(crate) const ID: Self = Self(1 << 1);
    pub(crate) const INDEX: Self = Self(1 << 2);
    pub(crate) const LANGUAGE: Self = Self(1 << 3);
    pub(crate) const LIST: Self = Self(1 << 4);
    pub(crate) const SET: Self = Self(1 << 5);
    pub(crate) const TYPE: Self = Self(1 << 6);

    pub(crate) fn parse(keyword: &str) -> Option<Self> {
        Some(match keyword {
            "@graph" => Self::GRAPH,
            "@id" => Self::ID,
            "@index" => Self::INDEX,
            "@language" => Self::LANGUAGE,
            "@list" => Self::LIST,
            "@set" => Self::SET,
            "@type" => Self::TYPE,
            _ => return None,
        })
    }

    pub(crate) const fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub(crate) const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    pub(crate) const fn has(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    pub(crate) const fn has_any(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    pub(crate) const fn count(self) -> u32 {
        self.0.count_ones()
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Scope {
    pub(crate) id: u64,
    pub(crate) context: Arc<Value>,
    pub(crate) base: Option<Arc<str>>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Definition {
    pub(crate) iri: Option<String>,
    pub(crate) prefix: bool,
    pub(crate) protected: bool,
    pub(crate) reverse: bool,
    pub(crate) scope: Option<Scope>,
    pub(crate) container: Container,
    pub(crate) direction: Option<Option<Direction>>,
    pub(crate) index: Option<String>,
    pub(crate) language: Option<Option<String>>,
    pub(crate) nest: Option<String>,
    pub(crate) coercion: Option<String>,
}

impl Definition {
    pub(crate) fn agrees_with(&self, other: &Self) -> bool {
        let scopes_agree = match (&self.scope, &other.scope) {
            (None, None) => true,
            (Some(left), Some(right)) => left.context == right.context && left.base == right.base,
            _ => false,
        };
        scopes_agree
            && self.iri == other.iri
            && self.prefix == other.prefix
            && self.reverse == other.reverse
            && self.container == other.container
            && self.direction == other.direction
            && self.index == other.index
            && self.language == other.language
            && self.nest == other.nest
            && self.coercion == other.coercion
    }
}

#[derive(Debug, Default)]
pub(crate) struct Context {
    pub(crate) id: u64,
    pub(crate) base: Option<Arc<str>>,
    pub(crate) original_base: Option<Arc<str>>,
    pub(crate) vocab: Option<String>,
    pub(crate) language: Option<String>,
    pub(crate) direction: Option<Direction>,
    pub(crate) previous: Option<Arc<Context>>,
    terms: Arc<HashMap<String, Arc<Definition>>>,
    inverse: OnceLock<Inverse>,
}

impl Context {
    pub(crate) fn initial(id: u64, original_base: Option<Arc<str>>) -> Self {
        Self {
            id,
            base: original_base.clone(),
            original_base,
            ..Self::default()
        }
    }

    pub(crate) fn successor(&self, id: u64) -> Self {
        Self {
            id,
            base: self.base.clone(),
            original_base: self.original_base.clone(),
            vocab: self.vocab.clone(),
            language: self.language.clone(),
            direction: self.direction,
            previous: self.previous.clone(),
            terms: Arc::clone(&self.terms),
            inverse: OnceLock::new(),
        }
    }

    pub(crate) fn term(&self, term: &str) -> Option<&Arc<Definition>> {
        self.terms.get(term)
    }

    pub(crate) fn terms(&self) -> impl Iterator<Item = (&str, &Definition)> {
        self.terms
            .iter()
            .map(|(term, definition)| (term.as_str(), &**definition))
    }

    pub(crate) fn has_protected_terms(&self) -> bool {
        self.terms.values().any(|definition| definition.protected)
    }

    /// How many the next change copies.
    fn shared_terms(&self) -> usize {
        if Arc::strong_count(&self.terms) == 1 {
            0
        } else {
            self.terms.len()
        }
    }

    fn insert(&mut self, term: &str, definition: Arc<Definition>) {
        Arc::make_mut(&mut self.terms).insert(term.to_owned(), definition);
    }

    fn remove(&mut self, term: &str) -> Option<Arc<Definition>> {
        self.terms.contains_key(term).then(|| {
            Arc::make_mut(&mut self.terms)
                .remove(term)
                .expect("the term was just found")
        })
    }

    pub(crate) fn inverse(&self) -> &Inverse {
        self.inverse.get_or_init(|| Inverse::new(self))
    }

    pub(crate) fn container(&self, term: Option<&str>) -> Container {
        term.and_then(|term| self.term(term))
            .map_or(Container::NONE, |definition| definition.container)
    }

    pub(crate) fn coercion(&self, term: Option<&str>) -> Option<&str> {
        self.term(term?)?.coercion.as_deref()
    }

    pub(crate) fn language_for(&self, term: Option<&str>) -> Option<&str> {
        term.and_then(|term| self.term(term))
            .and_then(|definition| definition.language.as_ref())
            .map_or(self.language.as_deref(), Option::as_deref)
    }

    pub(crate) fn direction_for(&self, term: Option<&str>) -> Option<Direction> {
        term.and_then(|term| self.term(term))
            .and_then(|definition| definition.direction)
            .unwrap_or(self.direction)
    }

    pub(crate) fn means(&self, value: &str, keyword: &str) -> bool {
        value == keyword
            || self
                .term(value)
                .is_some_and(|definition| definition.iri.as_deref() == Some(keyword))
    }

    pub(crate) fn default_language_key(&self) -> Cow<'_, str> {
        if self.language.is_none() && self.direction.is_none() {
            Cow::Borrowed("@none")
        } else {
            language_key(self.language.as_deref(), self.direction)
        }
    }

    pub(crate) fn vocab_suffix<'v>(&self, iri: &'v str) -> Option<&'v str> {
        let suffix = iri.strip_prefix(self.vocab.as_deref()?)?;
        if suffix.is_empty() || self.term(suffix).is_some() {
            return None;
        }
        let plain = !suffix.contains([':', '@']);
        (plain || self.expand_vocab(suffix).as_deref() == Some(iri)).then_some(suffix)
    }

    pub(crate) fn expand_vocab<'v>(&'v self, value: &'v str) -> Option<Cow<'v, str>> {
        self.expand_iri(value, false, true)
    }

    pub(crate) fn expand_iri<'v>(
        &'v self,
        value: &'v str,
        relative: bool,
        vocab: bool,
    ) -> Option<Cow<'v, str>> {
        if is_keyword(value) {
            return Some(Cow::Borrowed(value));
        }
        if resembles_keyword(value) {
            return None;
        }
        if let Some(mapped) = self.mapped(value, vocab) {
            return mapped.map(Cow::Borrowed);
        }
        if let Some((prefix, suffix)) = iri::split_compact(value)
            && let Some(expanded) = self.expand_prefixed(value, prefix, suffix)
        {
            return Some(expanded);
        }
        Some(self.expand_plain(value, relative, vocab))
    }

    fn mapped(&self, value: &str, vocab: bool) -> Option<Option<&str>> {
        let iri = self.term(value)?.iri.as_deref();
        (vocab || iri.is_some_and(is_keyword)).then_some(iri)
    }

    fn expand_prefixed<'v>(
        &self,
        value: &'v str,
        prefix: &str,
        suffix: &str,
    ) -> Option<Cow<'v, str>> {
        if prefix == "_" || suffix.starts_with("//") {
            return Some(Cow::Borrowed(value));
        }
        if let Some(definition) = self.term(prefix)
            && definition.prefix
            && let Some(mapping) = &definition.iri
        {
            return Some(Cow::Owned(format!("{mapping}{suffix}")));
        }
        iri::is_iri(value).then_some(Cow::Borrowed(value))
    }

    fn expand_plain<'v>(&self, value: &'v str, relative: bool, vocab: bool) -> Cow<'v, str> {
        match (&self.vocab, &self.base) {
            (Some(mapping), _) if vocab => Cow::Owned(format!("{mapping}{value}")),
            (_, Some(base)) if relative => Cow::Owned(iri::resolve(base, value)),
            _ => Cow::Borrowed(value),
        }
    }
}
