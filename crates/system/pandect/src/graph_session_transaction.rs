use super::*;

#[derive(Default)]
pub struct CommitExtra {
    pub ops: Vec<WriteOp>,
    pub expect: Vec<(String, Option<Vec<u8>>)>,
    pub decide: Option<Decide>,
}

#[cfg(not(target_arch = "wasm32"))]
pub type Decide =
    Box<dyn FnOnce(&dyn muniment::TransactionReader) -> Result<Vec<WriteOp>, String> + Send>;
#[cfg(target_arch = "wasm32")]
pub type Decide = Box<dyn FnOnce(&dyn muniment::TransactionReader) -> Result<Vec<WriteOp>, String>>;

enum Rejection {
    ReadOnly(SessionId),
    Validation(String),
}

fn refused(error: StoreError) -> Rejection {
    Rejection::Validation(error.to_string())
}

struct Recheck {
    session: SessionId,
    merged: String,
    logs: Vec<(String, Seq, &'static str)>,
    tails: Vec<WriteOp>,
    keys: Vec<(String, Option<Vec<u8>>)>,
}

impl Recheck {
    fn reads(&self) -> muniment::Reads {
        let tails = self.tails.iter().map(|tail| match tail {
            WriteOp::Put { key, .. } | WriteOp::Delete { key } => key,
        });
        let mut keys: Vec<_> = std::iter::once(&self.merged)
            .chain(tails)
            .chain(self.keys.iter().map(|(key, _)| key))
            .cloned()
            .collect();
        keys.sort();
        keys.dedup();
        muniment::Reads {
            keys,
            prefixes: Vec::new(),
            counts: self
                .logs
                .iter()
                .map(|(log, ..)| format!("{log}/"))
                .collect(),
        }
    }

    fn run(&self, reader: &dyn muniment::TransactionReader) -> Result<(), Rejection> {
        if reader.get(&self.merged).map_err(refused)?.is_some() {
            return Err(Rejection::ReadOnly(self.session));
        }
        for (log, stored, message) in &self.logs {
            let held = reader.count(&format!("{log}/")).map_err(refused)? as u64;
            if held != stored.0 {
                return Err(Rejection::Validation((*message).into()));
            }
        }
        for tail in &self.tails {
            if let WriteOp::Put { key, value } = tail {
                if reader.get(key).map_err(refused)?.as_ref() != Some(value) {
                    return Err(Rejection::Validation(
                        "Session log head changed before commit; draft retained".into(),
                    ));
                }
            }
        }
        for (key, bytes) in &self.keys {
            if &reader.get(key).map_err(refused)? != bytes {
                return Err(Rejection::Validation(format!(
                    "{key} changed before commit; draft retained"
                )));
            }
        }
        Ok(())
    }
}

fn last_stored<T: Serialize>(
    log: &Journal<T>,
    prefix: &str,
    stored: Seq,
) -> Result<Option<WriteOp>, StoreError> {
    let Some(last) = stored.0.checked_sub(1) else {
        return Ok(None);
    };
    Ok(log
        .entry_writes::<JsonCodec>(prefix, Seq(last))?
        .into_iter()
        .next())
}

impl<B: LegacyTransactionBackend, G: SessionGraph> GraphSession<B, G> {
    pub async fn flush(&mut self, at: SystemTime) -> Result<(), SessionError> {
        let pending = self.pending(at)?;
        if pending.is_empty() {
            self.stored(pending);
            return Ok(());
        }
        self.ensure_writable()?;
        self.commit(pending, CommitExtra::default()).await
    }

    pub(super) async fn commit(
        &mut self,
        mut pending: Pending<G>,
        extra: CommitExtra,
    ) -> Result<(), SessionError> {
        let check = self.recheck(extra.expect)?;
        let mut ops = std::mem::take(&mut pending.ops);
        ops.extend(extra.ops);
        let decide = extra.decide;
        let reads = decide.is_none().then(|| check.reads());
        let rejection = Arc::new(Mutex::new(None));
        let rejected = rejection.clone();
        let transaction = Box::new(move |reader: &dyn muniment::TransactionReader| {
            let decided = match decide {
                Some(decide) => decide(reader).map_err(Rejection::Validation),
                None => Ok(Vec::new()),
            }
            .and_then(|extra| check.run(reader).map(|()| extra));
            match decided {
                Ok(extra) => {
                    ops.extend(extra);
                    ops
                },
                Err(error) => {
                    *rejected.lock().expect("transaction rejection") = Some(error);
                    Vec::new()
                },
            }
        });
        let backend = self.slots.backend();
        match reads {
            Some(reads) => backend.transact_reading(reads, transaction).await?,
            None => backend.transact(transaction).await?,
        }
        match rejection.lock().expect("transaction rejection").take() {
            Some(Rejection::ReadOnly(id)) => return Err(SessionError::ReadOnly(id)),
            Some(Rejection::Validation(error)) => return Err(SessionError::Validation(error)),
            None => {},
        }
        self.stored(pending);
        Ok(())
    }

    fn recheck(&self, keys: Vec<(String, Option<Vec<u8>>)>) -> Result<Recheck, SessionError> {
        let moved = "Session changed before commit; draft retained";
        let (journal, changes) = (self.keys.at(JOURNAL), self.keys.at(CHANGES));
        let mut tails = Vec::new();
        tails.extend(last_stored(self.journal.log(), &journal, self.saved)?);
        tails.extend(last_stored(&self.changes, &changes, self.changes_saved)?);
        let mut logs = vec![
            (journal, self.saved, moved),
            (changes, self.changes_saved, moved),
        ];
        for (key, view) in &self.views {
            let log = self.keys.view_log(key);
            tails.extend(last_stored(&view.log, &log, view.saved)?);
            logs.push((
                log,
                view.saved,
                "Session view changed before commit; draft retained",
            ));
        }
        Ok(Recheck {
            session: self.id(),
            merged: self.keys.at(MERGED),
            logs,
            tails,
            keys,
        })
    }
}

impl<B: LegacyTransactionBackend + Clone, G: SessionGraph> GraphSession<B, G> {
    pub async fn transact_deltas(
        &mut self,
        author: Author,
        deltas: Vec<G::Edit>,
        at: SystemTime,
    ) -> Result<Applied, SessionError> {
        self.transact_change(at, false, move |candidate| {
            candidate
                .try_edit_as(author, ChangeKind::Edit, |graph| apply_all(graph, deltas))
                .map(|(_, applied)| applied)
        })
        .await
        .map(|(applied, _)| applied)
    }

    pub async fn transact_deltas_published(
        &mut self,
        author: Author,
        deltas: Vec<G::Edit>,
        at: SystemTime,
    ) -> Result<(Applied, String), SessionError> {
        self.transact_change(at, true, move |candidate| {
            candidate
                .try_edit_as(author, ChangeKind::Edit, |graph| apply_all(graph, deltas))
                .map(|(_, applied)| applied)
        })
        .await
        .map(|(applied, generation)| (applied, generation.expect("published write")))
    }

    pub async fn transact_history(
        &mut self,
        author: Author,
        redo: bool,
        at: SystemTime,
    ) -> Result<Option<Reverted<G>>, SessionError> {
        self.transact_change(at, false, move |candidate| {
            if redo {
                candidate.redo_now(author)
            } else {
                candidate.undo_now(author)
            }
        })
        .await
        .map(|(reverted, _)| reverted)
    }

    pub async fn transact_history_published(
        &mut self,
        author: Author,
        redo: bool,
        at: SystemTime,
    ) -> Result<(Option<Reverted<G>>, String), SessionError> {
        self.transact_change(at, true, move |candidate| {
            if redo {
                candidate.redo_now(author)
            } else {
                candidate.undo_now(author)
            }
        })
        .await
        .map(|(reverted, generation)| (reverted, generation.expect("published write")))
    }

    pub async fn transact_view(
        &mut self,
        author: Author,
        key: ViewKey,
        state: ViewState,
        at: SystemTime,
    ) -> Result<(), SessionError> {
        self.transact_change(at, false, move |candidate| {
            candidate.set_view_now(author, key, state)
        })
        .await
        .map(|(result, _)| result)
    }

    pub async fn transact_change<R>(
        &mut self,
        at: SystemTime,
        publish: bool,
        change: impl FnOnce(&mut Self) -> Result<R, SessionError>,
    ) -> Result<(R, Option<String>), SessionError> {
        self.transact_change_with(at, publish, |_| CommitExtra::default(), change)
            .await
    }

    pub async fn transact_change_with<R>(
        &mut self,
        at: SystemTime,
        publish: bool,
        extra: impl FnOnce(Option<&str>) -> CommitExtra,
        change: impl FnOnce(&mut Self) -> Result<R, SessionError>,
    ) -> Result<(R, Option<String>), SessionError> {
        self.ensure_writable()?;
        let mut candidate = self.detached_candidate();
        let result = change(&mut candidate)?;
        let generation = self
            .commit_candidate_with(candidate, at, publish, extra)
            .await?;
        Ok((result, generation))
    }

    pub async fn commit_candidate(
        &mut self,
        candidate: Self,
        at: SystemTime,
        publish: bool,
        extra: CommitExtra,
    ) -> Result<Option<String>, SessionError> {
        self.commit_candidate_with(candidate, at, publish, |_| extra)
            .await
    }

    pub async fn commit_candidate_with(
        &mut self,
        mut candidate: Self,
        at: SystemTime,
        publish: bool,
        extra: impl FnOnce(Option<&str>) -> CommitExtra,
    ) -> Result<Option<String>, SessionError> {
        self.ensure_writable()?;
        if candidate.id() != self.id()
            || (candidate.saved, candidate.changes_saved) != (self.saved, self.changes_saved)
        {
            return Err(SessionError::Validation(
                "Candidate was not cut from this session's stored state".into(),
            ));
        }
        let pending = candidate.pending(at)?;
        let staged = if publish {
            let publication = candidate.prepare_publication()?;
            Some((publication.generation, publication.writes))
        } else {
            None
        };
        let generation = staged.as_ref().map(|(generation, _)| generation.clone());
        let mut extra = extra(generation.as_deref());
        if let Some((_, publication)) = staged {
            let ops = std::mem::take(&mut extra.ops);
            let decide = extra.decide.take();
            extra.decide = Some(Box::new(move |reader: &dyn muniment::TransactionReader| {
                let mut writes = publication(reader);
                writes.extend(ops);
                if let Some(decide) = decide {
                    writes.extend(decide(reader)?);
                }
                Ok(writes)
            }));
        }
        self.replay_point = None;
        if let Err(error) = candidate.commit(pending, extra).await {
            self.replay_point = candidate.replay_point.take();
            return Err(error);
        }
        self.keep(candidate);
        Ok(generation)
    }
}

impl<B: LegacyTransactionBackend + Clone, G: SessionGraph> GraphSession<B, G> {
    pub(crate) fn keep(&mut self, candidate: Self) {
        *self = candidate;
        self.journal.settle();
        self.changes.settle();
        for view in self.views.values_mut() {
            view.log.settle();
        }
    }

    pub fn detached_candidate(&self) -> Self {
        let pending = Arc::default();
        let mut graph = self.graph.clone();
        record_into(&mut graph, &pending);
        Self {
            slots: JsonSlots::new(self.slots.backend().clone()),
            validator: self.validator.clone(),
            admission_validator: self.admission_validator.clone(),
            keys: Keys(self.keys.0.clone()),
            manifest: self.manifest.clone(),
            baseline: self.baseline.clone(),
            placement: self.placement.clone(),
            hooks: self.hooks,
            graph,
            pending,
            journal: self.journal.clone(),
            digests: Mutex::new(
                self.digests
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone(),
            ),
            changes: self.changes.clone(),
            views: self.views.clone(),
            saved: self.saved,
            changes_saved: self.changes_saved,
            checkpointed: self.checkpointed,
            checkpoint_v1: self.checkpoint_v1,
            replay_point: self.replay_point.clone(),
            checkpoint_interval: self.checkpoint_interval,
            revision: self.revision,
            head_stored: self.head_stored,
            write_baseline: self.write_baseline,
            saved_pending_links: self.saved_pending_links.clone(),
            saved_pending_links_revision: self.saved_pending_links_revision,
            retained_pending_links_revision: self.retained_pending_links_revision,
            merge_marks: self.merge_marks.clone(),
            observing: self.observing,
        }
    }
}
