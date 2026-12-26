use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use serde_json::Value;

use crate::context::{Context, Scope, Step};
use crate::error::{Error, ErrorCode, invalid};
use crate::value::{digest, fits};
use crate::{ContextError, ContextSource, Options, ProcessingMode, RemoteDocument};

const REMEMBERED_CONTEXTS: usize = 512;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Local {
    Scope(u64),
    Embedded(u64),
}

struct Remembered {
    local: Option<Value>,
    base: Option<Arc<str>>,
    result: Arc<Context>,
}

pub(crate) struct Processor<'a> {
    pub(crate) options: &'a Options,
    source: &'a dyn ContextSource,
    loaded: HashMap<String, RemoteDocument>,
    remembered: HashMap<(u64, Local, Step), Remembered>,
    last_id: u64,
    depth: usize,
    /// What is left of [`Limits::context_terms`](crate::Limits) for the current context.
    terms_left: usize,
}

impl<'a> Processor<'a> {
    pub(crate) fn new(options: &'a Options, source: &'a dyn ContextSource) -> Self {
        Self {
            options,
            source,
            loaded: HashMap::new(),
            remembered: HashMap::new(),
            last_id: 0,
            depth: 0,
            terms_left: options.limits.context_terms,
        }
    }

    pub(crate) fn fresh_id(&mut self) -> u64 {
        self.last_id += 1;
        self.last_id
    }

    pub(crate) fn is_1_0(&self) -> bool {
        self.options.processing_mode == ProcessingMode::JsonLd1_0
    }

    pub(crate) fn check_interrupted(&self) -> Result<(), Error> {
        match &self.options.interrupt {
            Some(flag) if flag.load(Ordering::Relaxed) => Err(Error::Cancelled),
            _ => Ok(()),
        }
    }

    pub(crate) fn nested<T>(
        &mut self,
        step: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, Error> {
        self.check_interrupted()?;
        if self.depth >= self.options.limits.depth {
            return Err(Error::TooDeep(self.options.limits.depth));
        }
        self.depth += 1;
        let result = step(self);
        self.depth -= 1;
        result
    }

    pub(crate) fn spend(&mut self, terms: usize) -> Result<(), Error> {
        let Some(left) = self.terms_left.checked_sub(terms) else {
            let limit = self.options.limits.context_terms;
            return Err(invalid(
                ErrorCode::ContextOverflow,
                format!("a context defines more than {limit} terms"),
            ));
        };
        self.terms_left = left;
        Ok(())
    }

    pub(crate) fn load(&mut self, url: &str) -> Result<RemoteDocument, Error> {
        if let Some(document) = self.loaded.get(url) {
            return Ok(document.clone());
        }
        let document = self.source.context(url).map_err(|error| match error {
            ContextError::NotSupplied => Error::ContextNeeded(url.to_owned()),
            ContextError::Unreadable(detail) => invalid(
                ErrorCode::LoadingRemoteContextFailed,
                format!("{url}: {detail}"),
            ),
        })?;
        self.loaded.insert(url.to_owned(), document.clone());
        Ok(document)
    }

    pub(crate) fn enter(
        &mut self,
        active: &Arc<Context>,
        local: &Value,
        base: Option<&Arc<str>>,
    ) -> Result<Arc<Context>, Error> {
        let depth = self.options.limits.depth;
        if !fits(local, depth) {
            return Err(Error::TooDeep(depth));
        }
        let step = Step::EMBEDDED;
        let key = (active.id, Local::Embedded(digest(local)), step);
        if let Some(held) = self.remembered.get(&key)
            && held.base.as_ref() == base
            && held.local.as_ref() == Some(local)
        {
            return Ok(Arc::clone(&held.result));
        }
        self.terms_left = self.options.limits.context_terms;
        let result = Arc::new(self.process(active, local, base, &[], step)?);
        self.remember(key, Some(local.clone()), base.cloned(), &result);
        Ok(result)
    }

    pub(crate) fn enter_scope(
        &mut self,
        active: &Arc<Context>,
        scope: &Scope,
        step: Step,
    ) -> Result<Arc<Context>, Error> {
        let key = (active.id, Local::Scope(scope.id), step);
        if let Some(held) = self.remembered.get(&key) {
            return Ok(Arc::clone(&held.result));
        }
        self.terms_left = self.options.limits.context_terms;
        let context = self.process(active, &scope.context, scope.base.as_ref(), &[], step)?;
        let result = Arc::new(context);
        self.remember(key, None, None, &result);
        Ok(result)
    }

    fn remember(
        &mut self,
        key: (u64, Local, Step),
        local: Option<Value>,
        base: Option<Arc<str>>,
        result: &Arc<Context>,
    ) {
        if self.remembered.len() >= REMEMBERED_CONTEXTS {
            self.remembered.clear();
        }
        let result = Arc::clone(result);
        self.remembered.insert(
            key,
            Remembered {
                local,
                base,
                result,
            },
        );
    }
}
