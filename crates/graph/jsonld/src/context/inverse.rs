use std::borrow::Cow;
use std::collections::HashMap;

use super::{Container, Context, Definition, Direction};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Selector {
    Language,
    Type,
    Any,
}

#[derive(Debug, Default)]
struct Choices {
    language: HashMap<String, String>,
    coercion: HashMap<String, String>,
    any: String,
}

#[derive(Debug, Default)]
pub(crate) struct Inverse {
    choices: HashMap<String, Vec<(Container, Choices)>>,
    prefixes: Vec<(String, String)>,
}

pub(crate) fn language_key(language: Option<&str>, direction: Option<Direction>) -> Cow<'_, str> {
    let language = language.unwrap_or_default();
    match direction {
        Some(direction) => Cow::Owned(format!(
            "{}_{}",
            language.to_lowercase(),
            direction.as_str()
        )),
        None if language.contains(char::is_uppercase) => Cow::Owned(language.to_lowercase()),
        None => Cow::Borrowed(language),
    }
}

impl Inverse {
    pub(super) fn new(context: &Context) -> Self {
        let fallback = context.default_language_key();
        let mut terms: Vec<_> = context.terms().collect();
        terms.sort_by_cached_key(|(term, _)| (term.chars().count(), (*term).to_owned()));
        let mut inverse = Self::default();
        for (term, definition) in terms {
            let Some(iri) = &definition.iri else {
                continue;
            };
            if definition.prefix && term != "_" {
                inverse.prefixes.push((iri.clone(), term.to_owned()));
            }
            let choices = inverse.choices_for(iri, definition.container, term);
            choices.admit(term, definition, &fallback);
        }
        inverse
    }

    fn choices_for(&mut self, iri: &str, container: Container, term: &str) -> &mut Choices {
        let by_container = self.choices.entry(iri.to_owned()).or_default();
        let at = by_container
            .iter()
            .position(|(held, _)| *held == container)
            .unwrap_or_else(|| {
                by_container.push((
                    container,
                    Choices {
                        any: term.to_owned(),
                        ..Choices::default()
                    },
                ));
                by_container.len() - 1
            });
        &mut by_container[at].1
    }

    pub(crate) fn knows(&self, iri: &str) -> bool {
        self.choices.contains_key(iri)
    }

    pub(crate) fn select(
        &self,
        iri: &str,
        containers: &[Container],
        selector: Selector,
        preferred: &[&str],
    ) -> Option<&str> {
        let by_container = self.choices.get(iri)?;
        containers.iter().find_map(|container| {
            let (_, choices) = by_container.iter().find(|(held, _)| held == container)?;
            preferred
                .iter()
                .find_map(|wanted| choices.pick(selector, wanted))
        })
    }

    pub(crate) fn prefixes_of<'i>(
        &'i self,
        iri: &'i str,
    ) -> impl Iterator<Item = (&'i str, &'i str)> {
        self.prefixes.iter().filter_map(move |(mapping, term)| {
            iri.strip_prefix(mapping.as_str())
                .filter(|suffix| !suffix.is_empty() && !suffix.starts_with("//"))
                .map(|suffix| (term.as_str(), suffix))
        })
    }
}

impl Choices {
    fn admit(&mut self, term: &str, definition: &Definition, fallback: &str) {
        let mut by_coercion = |key: &str| {
            self.coercion
                .entry(key.to_owned())
                .or_insert_with(|| term.to_owned());
        };
        let mut by_language = |key: &str| {
            self.language
                .entry(key.to_owned())
                .or_insert_with(|| term.to_owned());
        };
        if definition.reverse {
            by_coercion("@reverse");
            return;
        }
        match definition.coercion.as_deref() {
            Some("@none") => {
                by_language("@any");
                by_coercion("@any");
                return;
            },
            Some(coercion) => {
                by_coercion(coercion);
                return;
            },
            None => {},
        }
        match (&definition.language, definition.direction) {
            (Some(None), Some(None)) => by_language("@null"),
            (Some(language), Some(direction)) => {
                by_language(&language_key(language.as_deref(), direction));
            },
            (Some(None), None) => by_language("@null"),
            (Some(Some(language)), None) => by_language(&language.to_lowercase()),
            (None, Some(None)) => by_language("@none"),
            (None, Some(direction)) => by_language(&language_key(None, direction)),
            (None, None) => {
                by_language(fallback);
                by_language("@none");
                by_coercion("@none");
            },
        }
    }

    fn pick(&self, selector: Selector, wanted: &str) -> Option<&str> {
        let found = match selector {
            Selector::Language => self.language.get(wanted),
            Selector::Type => self.coercion.get(wanted),
            Selector::Any => (wanted == "@none").then_some(&self.any),
        };
        found.map(String::as_str)
    }
}
