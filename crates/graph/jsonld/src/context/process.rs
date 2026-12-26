use std::sync::Arc;

use serde_json::Value;

use super::define::Definer;
use super::{Context, Direction};
use crate::RemoteDocument;
use crate::error::{Error, ErrorCode, invalid};
use crate::iri;
use crate::processor::Processor;
use crate::value::{Object, as_slice};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Step {
    pub(crate) propagate: bool,
    pub(crate) override_protected: bool,
    pub(crate) validating: bool,
}

impl Step {
    pub(crate) const EMBEDDED: Self = Self {
        propagate: true,
        override_protected: false,
        validating: false,
    };
    pub(crate) const PROPERTY: Self = Self {
        override_protected: true,
        ..Self::EMBEDDED
    };
    pub(crate) const TYPE: Self = Self {
        propagate: false,
        ..Self::EMBEDDED
    };
    pub(super) const VALIDATION: Self = Self {
        validating: true,
        ..Self::PROPERTY
    };
}

impl Processor<'_> {
    pub(crate) fn process(
        &mut self,
        active: &Arc<Context>,
        local: &Value,
        base: Option<&Arc<str>>,
        remote: &[Arc<str>],
        step: Step,
    ) -> Result<Context, Error> {
        self.check_interrupted()?;
        let propagate = local
            .get("@propagate")
            .and_then(Value::as_bool)
            .unwrap_or(step.propagate);
        let step = Step { propagate, ..step };
        let mut result = active.successor(self.fresh_id());
        if !propagate && result.previous.is_none() {
            result.previous = Some(Arc::clone(active));
        }
        for context in as_slice(local) {
            self.spend(1)?;
            match context {
                Value::Null => result = self.nullify(&result, step)?,
                Value::String(reference) => {
                    result = self.follow(result, reference, base, remote, step)?;
                },
                Value::Object(context) => self.apply(&mut result, context, base, remote, step)?,
                _ => {
                    return Err(invalid(
                        ErrorCode::InvalidLocalContext,
                        "a context is a map, a string, null or an array of those",
                    ));
                },
            }
        }
        Ok(result)
    }

    fn nullify(&mut self, result: &Context, step: Step) -> Result<Context, Error> {
        if !step.override_protected && result.has_protected_terms() {
            return Err(invalid(
                ErrorCode::InvalidContextNullification,
                "a null context would drop protected terms",
            ));
        }
        let mut fresh = Context::initial(self.fresh_id(), result.original_base.clone());
        if !step.propagate {
            fresh.previous.clone_from(&result.previous);
        }
        Ok(fresh)
    }

    fn follow(
        &mut self,
        result: Context,
        reference: &str,
        base: Option<&Arc<str>>,
        remote: &[Arc<str>],
        step: Step,
    ) -> Result<Context, Error> {
        let url = locate(reference, base)?;
        if step.validating && remote.iter().any(|seen| **seen == *url) {
            return Ok(result);
        }
        if remote.len() >= self.options.limits.remote_contexts {
            return Err(invalid(
                ErrorCode::ContextOverflow,
                format!("more than {} contexts lead to {url}", remote.len()),
            ));
        }
        let mut trail = remote.to_vec();
        trail.push(Arc::from(url.as_str()));
        let loaded = self.load(&url)?;
        let context = context_entry(&loaded, &url)?;
        let from = Arc::from(loaded.url.as_str());
        self.process(&Arc::new(result), context, Some(&from), &trail, step)
    }

    fn apply(
        &mut self,
        result: &mut Context,
        context: &Object,
        base: Option<&Arc<str>>,
        remote: &[Arc<str>],
        step: Step,
    ) -> Result<(), Error> {
        self.check_version(context)?;
        let merged;
        let context = match context.get("@import") {
            Some(import) => {
                merged = self.import(context, import, base)?;
                &merged
            },
            None => context,
        };
        if remote.is_empty()
            && let Some(value) = context.get("@base")
        {
            result.base = new_base(value, result.base.as_ref())?;
        }
        if let Some(value) = context.get("@vocab") {
            result.vocab = self.new_vocab(value, result)?;
        }
        if let Some(value) = context.get("@language") {
            result.language = match value {
                Value::Null => None,
                Value::String(language) => Some(language.clone()),
                _ => {
                    return Err(invalid(
                        ErrorCode::InvalidDefaultLanguage,
                        value.to_string(),
                    ));
                },
            };
        }
        if let Some(value) = context.get("@direction") {
            self.require_1_1("@direction")?;
            result.direction = parse_direction(value)?;
        }
        if let Some(value) = context.get("@propagate") {
            self.require_1_1("@propagate")?;
            if !value.is_boolean() {
                return Err(invalid(ErrorCode::InvalidPropagateValue, value.to_string()));
            }
        }
        let protected = match context.get("@protected") {
            None => false,
            Some(Value::Bool(flag)) => *flag,
            Some(value) => {
                return Err(invalid(ErrorCode::InvalidProtectedValue, value.to_string()));
            },
        };
        let mut definer = Definer::new(result, context, base, remote, protected, step);
        for term in context.keys() {
            if !is_context_keyword(term) {
                self.define(&mut definer, term)?;
            }
        }
        Ok(())
    }

    fn check_version(&self, context: &Object) -> Result<(), Error> {
        let Some(version) = context.get("@version") else {
            return Ok(());
        };
        if !matches!(version.as_f64(), Some(1.1 | 1.2)) {
            return Err(invalid(ErrorCode::InvalidVersionValue, version.to_string()));
        }
        if self.is_1_0() {
            return Err(invalid(
                ErrorCode::ProcessingModeConflict,
                "a context sets @version while json-ld-1.0 was asked for",
            ));
        }
        Ok(())
    }

    fn require_1_1(&self, entry: &str) -> Result<(), Error> {
        if self.is_1_0() {
            return Err(invalid(ErrorCode::InvalidContextEntry, entry));
        }
        Ok(())
    }

    fn import(
        &mut self,
        context: &Object,
        import: &Value,
        base: Option<&Arc<str>>,
    ) -> Result<Object, Error> {
        self.require_1_1("@import")?;
        let Value::String(reference) = import else {
            return Err(invalid(ErrorCode::InvalidImportValue, import.to_string()));
        };
        let url = locate(reference, base)?;
        let loaded = self.load(&url)?;
        let Value::Object(imported) = context_entry(&loaded, &url)? else {
            return Err(invalid(
                ErrorCode::InvalidRemoteContext,
                format!("{url} holds no single context definition to import"),
            ));
        };
        if imported.contains_key("@import") {
            return Err(invalid(
                ErrorCode::InvalidContextEntry,
                format!("{url} imports a context itself"),
            ));
        }
        let mut merged = imported.clone();
        for (key, value) in context {
            merged.insert(key.clone(), value.clone());
        }
        Ok(merged)
    }

    fn new_vocab(&self, value: &Value, result: &Context) -> Result<Option<String>, Error> {
        let refused = || invalid(ErrorCode::InvalidVocabMapping, value.to_string());
        match value {
            Value::Null => Ok(None),
            Value::String(text) => {
                let absolute = |text: &str| iri::is_iri(text) || iri::is_blank(text);
                if self.is_1_0() && !absolute(text) {
                    return Err(refused());
                }
                result
                    .expand_iri(text, true, true)
                    .filter(|vocab| absolute(vocab))
                    .map(|vocab| Some(vocab.into_owned()))
                    .ok_or_else(refused)
            },
            _ => Err(refused()),
        }
    }
}

pub(super) fn parse_direction(value: &Value) -> Result<Option<Direction>, Error> {
    match value {
        Value::Null => Ok(None),
        value => value
            .as_str()
            .and_then(Direction::parse)
            .map(Some)
            .ok_or_else(|| invalid(ErrorCode::InvalidBaseDirection, value.to_string())),
    }
}

fn new_base(value: &Value, current: Option<&Arc<str>>) -> Result<Option<Arc<str>>, Error> {
    match (value, current) {
        (Value::Null, _) => Ok(None),
        (Value::String(text), _) if iri::is_iri(text) => Ok(Some(Arc::from(text.as_str()))),
        (Value::String(text), Some(base)) => Ok(Some(Arc::from(iri::resolve(base, text)))),
        _ => Err(invalid(ErrorCode::InvalidBaseIri, value.to_string())),
    }
}

fn locate(reference: &str, base: Option<&Arc<str>>) -> Result<String, Error> {
    match base {
        Some(base) => Ok(iri::resolve(base, reference)),
        None if iri::is_iri(reference) => Ok(reference.to_owned()),
        None => Err(invalid(
            ErrorCode::LoadingDocumentFailed,
            format!("the context reference {reference} is relative and the document has no base"),
        )),
    }
}

fn context_entry<'d>(loaded: &'d RemoteDocument, url: &str) -> Result<&'d Value, Error> {
    loaded.document.get("@context").ok_or_else(|| {
        invalid(
            ErrorCode::InvalidRemoteContext,
            format!("{url} has no @context at its top level"),
        )
    })
}

fn is_context_keyword(key: &str) -> bool {
    matches!(
        key,
        "@base"
            | "@direction"
            | "@import"
            | "@language"
            | "@propagate"
            | "@protected"
            | "@version"
            | "@vocab"
    )
}
