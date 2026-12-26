use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;

use serde_json::Value;

use super::process::parse_direction;
use super::{Container, Context, Definition, Scope, Step};
use crate::error::{Error, ErrorCode, invalid};
use crate::iri;
use crate::keyword::{is_keyword, resembles_keyword};
use crate::processor::Processor;
use crate::value::{Object, as_slice};

pub(super) struct Definer<'d> {
    context: &'d mut Context,
    local: &'d Object,
    base: Option<&'d Arc<str>>,
    remote: &'d [Arc<str>],
    protected: bool,
    step: Step,
    defined: HashMap<String, bool>,
}

impl<'d> Definer<'d> {
    pub(super) fn new(
        context: &'d mut Context,
        local: &'d Object,
        base: Option<&'d Arc<str>>,
        remote: &'d [Arc<str>],
        protected: bool,
        step: Step,
    ) -> Self {
        Self {
            context,
            local,
            base,
            remote,
            protected,
            step,
            defined: HashMap::new(),
        }
    }

    fn finish(&mut self, term: &str) {
        self.defined.insert(term.to_owned(), true);
    }
}

struct Entries<'e> {
    term: &'e str,
    map: Cow<'e, Object>,
    simple: bool,
}

impl Entries<'_> {
    fn get(&self, key: &str) -> Option<&Value> {
        self.map.get(key)
    }
}

impl Processor<'_> {
    pub(super) fn define(&mut self, definer: &mut Definer<'_>, term: &str) -> Result<(), Error> {
        match definer.defined.get(term) {
            Some(true) => return Ok(()),
            Some(false) => return Err(invalid(ErrorCode::CyclicIriMapping, term)),
            None => {},
        }
        self.spend(1 + definer.context.shared_terms() / 16)?;
        if term.is_empty() {
            return Err(invalid(ErrorCode::InvalidTermDefinition, "an empty term"));
        }
        definer.defined.insert(term.to_owned(), false);
        let value = definer.local.get(term).unwrap_or(&Value::Null);
        self.check_name(term, value)?;
        if term != "@type" && resembles_keyword(term) {
            definer.finish(term);
            return Ok(());
        }
        let previous = definer.context.remove(term);
        let entries = entries(term, value)?;
        let mut definition = Definition {
            protected: self.protection(&entries, definer.protected)?,
            ..Definition::default()
        };
        if let Some(coercion) = entries.get("@type") {
            definition.coercion = Some(self.coercion(definer, coercion)?);
        }
        if !self.map_term(definer, &entries, &mut definition)? {
            definer.finish(term);
            return Ok(());
        }
        self.shape(definer, &entries, &mut definition)?;
        self.scope(definer, &entries, &mut definition)?;
        self.annotate(&entries, &mut definition)?;
        let definition = match previous {
            Some(previous) if previous.protected && !definer.step.override_protected => {
                if !definition.agrees_with(&previous) {
                    return Err(invalid(ErrorCode::ProtectedTermRedefinition, term));
                }
                previous
            },
            _ => Arc::new(definition),
        };
        definer.context.insert(term, definition);
        definer.finish(term);
        Ok(())
    }

    fn check_name(&self, term: &str, value: &Value) -> Result<(), Error> {
        let refused = || Err(invalid(ErrorCode::KeywordRedefinition, term));
        if term == "@type" {
            let allowed = value.as_object().is_some_and(|map| {
                !map.is_empty()
                    && map.iter().all(|(key, value)| match key.as_str() {
                        "@container" => value == "@set",
                        "@protected" => true,
                        _ => false,
                    })
            });
            return if allowed && !self.is_1_0() {
                Ok(())
            } else {
                refused()
            };
        }
        if is_keyword(term) { refused() } else { Ok(()) }
    }

    fn protection(&self, entries: &Entries<'_>, default: bool) -> Result<bool, Error> {
        match entries.get("@protected") {
            None => Ok(default),
            Some(_) if self.is_1_0() => Err(term_error(entries, "@protected needs JSON-LD 1.1")),
            Some(Value::Bool(flag)) => Ok(*flag),
            Some(value) => Err(invalid(ErrorCode::InvalidProtectedValue, value.to_string())),
        }
    }

    fn coercion(&mut self, definer: &mut Definer<'_>, value: &Value) -> Result<String, Error> {
        let refused = || invalid(ErrorCode::InvalidTypeMapping, value.to_string());
        let expanded = self
            .expand_defining(definer, value.as_str().ok_or_else(refused)?)?
            .ok_or_else(refused)?;
        let accepted = match expanded.as_str() {
            "@id" | "@vocab" => true,
            "@json" | "@none" => !self.is_1_0(),
            other => iri::is_iri(other),
        };
        accepted.then_some(expanded).ok_or_else(refused)
    }

    fn map_term(
        &mut self,
        definer: &mut Definer<'_>,
        entries: &Entries<'_>,
        definition: &mut Definition,
    ) -> Result<bool, Error> {
        if let Some(reverse) = entries.get("@reverse") {
            return self.map_reverse(definer, entries, reverse, definition);
        }
        let term = entries.term;
        match entries.get("@id") {
            Some(Value::Null) => return Ok(true),
            Some(id) if id != term => return self.map_id(definer, entries, id, definition),
            _ => {},
        }
        definition.iri = Some(if let Some((prefix, suffix)) = iri::split_compact(term) {
            if prefix != "_" && !suffix.starts_with("//") {
                self.define_dependency(definer, prefix)?;
                let mapping = definer
                    .context
                    .term(prefix)
                    .and_then(|definition| definition.iri.as_ref());
                mapping.map_or_else(|| term.to_owned(), |mapping| format!("{mapping}{suffix}"))
            } else {
                term.to_owned()
            }
        } else if term.contains('/') {
            let expanded = definer.context.expand_plain(term, false, true);
            if !iri::is_iri(&expanded) {
                return Err(invalid(ErrorCode::InvalidIriMapping, term));
            }
            expanded.into_owned()
        } else if term == "@type" {
            term.to_owned()
        } else if let Some(vocab) = &definer.context.vocab {
            format!("{vocab}{term}")
        } else {
            return Err(invalid(
                ErrorCode::InvalidIriMapping,
                format!("{term} has no @id and there is no @vocab"),
            ));
        });
        Ok(true)
    }

    fn map_reverse(
        &mut self,
        definer: &mut Definer<'_>,
        entries: &Entries<'_>,
        reverse: &Value,
        definition: &mut Definition,
    ) -> Result<bool, Error> {
        if entries.get("@id").is_some() || entries.get("@nest").is_some() {
            return Err(invalid(
                ErrorCode::InvalidReverseProperty,
                format!("{} has @id or @nest beside @reverse", entries.term),
            ));
        }
        let refused = || invalid(ErrorCode::InvalidIriMapping, reverse.to_string());
        let text = reverse.as_str().ok_or_else(refused)?;
        if resembles_keyword(text) {
            return Ok(false);
        }
        let mapping = self
            .expand_defining(definer, text)?
            .filter(|iri| iri::is_iri(iri) || iri::is_blank(iri))
            .ok_or_else(refused)?;
        definition.iri = Some(mapping);
        definition.reverse = true;
        if let Some(container) = entries.get("@container")
            && !(container.is_null() || container == "@set" || container == "@index")
        {
            return Err(invalid(
                ErrorCode::InvalidReverseProperty,
                format!("{} has the container {container}", entries.term),
            ));
        }
        Ok(true)
    }

    fn map_id(
        &mut self,
        definer: &mut Definer<'_>,
        entries: &Entries<'_>,
        id: &Value,
        definition: &mut Definition,
    ) -> Result<bool, Error> {
        let term = entries.term;
        let refused = || invalid(ErrorCode::InvalidIriMapping, format!("{term}: {id}"));
        let text = id.as_str().ok_or_else(refused)?;
        if resembles_keyword(text) && !is_keyword(text) {
            return Ok(false);
        }
        let mapping = self
            .expand_defining(definer, text)?
            .filter(|iri| is_keyword(iri) || iri::is_iri(iri) || iri::is_blank(iri))
            .ok_or_else(refused)?;
        if mapping == "@context" {
            return Err(invalid(ErrorCode::InvalidKeywordAlias, term));
        }
        let inner_colon = term
            .char_indices()
            .any(|(at, letter)| letter == ':' && at > 0 && at + 1 < term.len());
        if inner_colon || term.contains('/') {
            definer.finish(term);
            if self.expand_defining(definer, term)?.as_ref() != Some(&mapping) {
                return Err(refused());
            }
        }
        definition.prefix = entries.simple
            && !term.contains([':', '/'])
            && (iri::ends_as_prefix(&mapping) || iri::is_blank(&mapping));
        definition.iri = Some(mapping);
        Ok(true)
    }

    fn shape(
        &mut self,
        definer: &mut Definer<'_>,
        entries: &Entries<'_>,
        definition: &mut Definition,
    ) -> Result<(), Error> {
        if let Some(container) = entries.get("@container")
            && !(definition.reverse && container.is_null())
        {
            definition.container = self.container(container)?;
            if definition.container.has(Container::TYPE) {
                let coercion = definition.coercion.get_or_insert_with(|| "@id".to_owned());
                if !matches!(coercion.as_str(), "@id" | "@vocab") {
                    return Err(invalid(ErrorCode::InvalidTypeMapping, coercion.as_str()));
                }
            }
        }
        if let Some(index) = entries.get("@index") {
            let refused = || term_error(entries, "@index needs an @index container and an IRI");
            if self.is_1_0() || !definition.container.has(Container::INDEX) {
                return Err(refused());
            }
            let text = index.as_str().ok_or_else(refused)?;
            self.expand_defining(definer, text)?
                .filter(|iri| iri::is_iri(iri))
                .ok_or_else(refused)?;
            definition.index = Some(text.to_owned());
        }
        Ok(())
    }

    fn container(&self, value: &Value) -> Result<Container, Error> {
        let refused = || invalid(ErrorCode::InvalidContainerMapping, value.to_string());
        let names = as_slice(value);
        let mut container = Container::NONE;
        for name in names {
            let part = name
                .as_str()
                .and_then(Container::parse)
                .filter(|part| !container.has(*part))
                .ok_or_else(refused)?;
            container = container.with(part);
        }
        let rest = container.without(Container::SET);
        let well_formed = if container.has(Container::LIST) {
            container == Container::LIST
        } else if container.has(Container::GRAPH) {
            rest.count() <= 2 && !rest.has_any(Container::LANGUAGE.with(Container::TYPE))
        } else {
            rest.count() <= 1
        };
        let newer = Container::GRAPH.with(Container::ID).with(Container::TYPE);
        let in_mode = !self.is_1_0() || (value.is_string() && !container.has_any(newer));
        if names.is_empty() || !well_formed || !in_mode {
            return Err(refused());
        }
        Ok(container)
    }

    fn scope(
        &mut self,
        definer: &mut Definer<'_>,
        entries: &Entries<'_>,
        definition: &mut Definition,
    ) -> Result<(), Error> {
        let Some(context) = entries.get("@context") else {
            return Ok(());
        };
        if self.is_1_0() {
            return Err(term_error(entries, "a scoped context needs JSON-LD 1.1"));
        }
        let active = Arc::new(definer.context.successor(self.fresh_id()));
        self.nested(|processor| {
            let (base, remote) = (definer.base, definer.remote);
            processor.process(&active, context, base, remote, Step::VALIDATION)
        })
        .map_err(|error| match error {
            Error::Invalid { code, detail } => invalid(
                ErrorCode::InvalidScopedContext,
                format!("{}: {code}: {detail}", entries.term),
            ),
            other => other,
        })?;
        definition.scope = Some(Scope {
            id: self.fresh_id(),
            context: Arc::new(context.clone()),
            base: definer.base.cloned(),
        });
        Ok(())
    }

    fn annotate(&self, entries: &Entries<'_>, definition: &mut Definition) -> Result<(), Error> {
        if entries.get("@type").is_none() {
            if let Some(language) = entries.get("@language") {
                definition.language = Some(match language {
                    Value::Null => None,
                    Value::String(language) => Some(language.clone()),
                    _ => {
                        return Err(invalid(
                            ErrorCode::InvalidLanguageMapping,
                            language.to_string(),
                        ));
                    },
                });
            }
            if let Some(direction) = entries.get("@direction") {
                definition.direction = Some(parse_direction(direction)?);
            }
        }
        if let Some(nest) = entries.get("@nest") {
            if self.is_1_0() {
                return Err(term_error(entries, "@nest needs JSON-LD 1.1"));
            }
            definition.nest = match nest.as_str() {
                Some(name) if name == "@nest" || !is_keyword(name) => Some(name.to_owned()),
                _ => return Err(invalid(ErrorCode::InvalidNestValue, nest.to_string())),
            };
        }
        if let Some(prefix) = entries.get("@prefix") {
            if self.is_1_0() || entries.term.contains([':', '/']) {
                return Err(term_error(entries, "@prefix is not allowed here"));
            }
            let Value::Bool(flag) = prefix else {
                return Err(invalid(ErrorCode::InvalidPrefixValue, prefix.to_string()));
            };
            definition.prefix = *flag;
            if *flag && definition.iri.as_deref().is_some_and(is_keyword) {
                return Err(term_error(entries, "a keyword alias cannot be a prefix"));
            }
        }
        match entries.map.keys().find(|key| !is_definition_entry(key)) {
            Some(key) => Err(term_error(entries, &format!("{key} is not an entry"))),
            None => Ok(()),
        }
    }

    fn define_dependency(&mut self, definer: &mut Definer<'_>, name: &str) -> Result<(), Error> {
        if definer.local.contains_key(name) && definer.defined.get(name) != Some(&true) {
            self.nested(|processor| processor.define(definer, name))?;
        }
        Ok(())
    }

    fn expand_defining(
        &mut self,
        definer: &mut Definer<'_>,
        value: &str,
    ) -> Result<Option<String>, Error> {
        if is_keyword(value) {
            return Ok(Some(value.to_owned()));
        }
        if resembles_keyword(value) {
            return Ok(None);
        }
        self.define_dependency(definer, value)?;
        if let Some(mapped) = definer.context.mapped(value, true) {
            return Ok(mapped.map(str::to_owned));
        }
        if let Some((prefix, suffix)) = iri::split_compact(value) {
            if prefix != "_" && !suffix.starts_with("//") {
                self.define_dependency(definer, prefix)?;
            }
            if let Some(expanded) = definer.context.expand_prefixed(value, prefix, suffix) {
                return Ok(Some(expanded.into_owned()));
            }
        }
        let expanded = definer.context.expand_plain(value, false, true);
        Ok(Some(expanded.into_owned()))
    }
}

fn entries<'e>(term: &'e str, value: &'e Value) -> Result<Entries<'e>, Error> {
    let (map, simple) = match value {
        Value::Null | Value::String(_) => {
            let mut map = Object::new();
            map.insert("@id".to_owned(), value.clone());
            (Cow::Owned(map), value.is_string())
        },
        Value::Object(map) => (Cow::Borrowed(map), false),
        _ => {
            return Err(invalid(
                ErrorCode::InvalidTermDefinition,
                format!("{term}: {value}"),
            ));
        },
    };
    Ok(Entries { term, map, simple })
}

fn term_error(entries: &Entries<'_>, detail: &str) -> Error {
    invalid(
        ErrorCode::InvalidTermDefinition,
        format!("{}: {detail}", entries.term),
    )
}

fn is_definition_entry(key: &str) -> bool {
    matches!(
        key,
        "@id"
            | "@reverse"
            | "@container"
            | "@context"
            | "@direction"
            | "@index"
            | "@language"
            | "@nest"
            | "@prefix"
            | "@protected"
            | "@type"
    )
}
