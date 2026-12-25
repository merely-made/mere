use super::transaction::{CommitExtra, Decide};
use super::*;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OperationReceipt {
    pub session: String,
    pub request: Vec<u8>,
    pub result: Vec<u8>,
    pub generation: String,
}

impl<B: LegacyTransactionBackend + Clone, G: SessionGraph> GraphSession<B, G> {
    pub fn operation_revision(&self) -> Result<String, SessionError> {
        if self.has_unstored() {
            return Err(SessionError::Validation(
                "Save pending session changes before observing a revision".into(),
            ));
        }
        self.check_publishable()?;
        let generation = self.publication_revision()?;
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"mere.graph-operation-revision/v1");
        hasher.update(generation.as_bytes());
        for (name, ops) in [
            (
                "journal",
                self.journal
                    .log()
                    .entry_writes::<JsonCodec>(&self.keys.at(JOURNAL), Seq(0))?,
            ),
            (
                "changes",
                self.changes
                    .entry_writes::<JsonCodec>(&self.keys.at(CHANGES), Seq(0))?,
            ),
        ] {
            hasher.update(name.as_bytes());
            for op in ops {
                if let WriteOp::Put { value, .. } = op {
                    hasher.update(&(value.len() as u64).to_le_bytes());
                    hasher.update(&value);
                }
            }
        }
        Ok(hasher.finalize().to_hex().to_string())
    }

    fn operation_key(&self, operation: [u8; 32]) -> String {
        format!("graph-operations/{}.json", hex::encode(operation))
    }

    pub async fn operation_receipt(
        &self,
        operation: [u8; 32],
    ) -> Result<Option<OperationReceipt>, SessionError> {
        self.slots
            .backend()
            .get(&self.operation_key(operation))
            .await?
            .map(|bytes| {
                serde_json::from_slice(&bytes).map_err(|e| SessionError::Corrupt(e.to_string()))
            })
            .transpose()
    }

    pub async fn reconcile_operation(
        &mut self,
        operation: [u8; 32],
    ) -> Result<Option<(OperationReceipt, String)>, SessionError> {
        self.ensure_writable()?;
        if self.has_unstored() {
            return Err(SessionError::Validation(
                "Save pending session changes before reconciliation".into(),
            ));
        }
        self.check_publishable()?;
        let Some(receipt) = self.operation_receipt(operation).await? else {
            return Ok(None);
        };
        if receipt.session != self.id().as_uuid().to_string() {
            return Err(SessionError::Validation(
                "Operation belongs to a different session".into(),
            ));
        }
        let launch = self.graph.current_session();
        let mut candidate =
            Self::open_inner(self.slots.backend().clone(), self.id(), self.hooks).await?;
        candidate.ensure_writable()?;
        candidate.prepare_publication()?;
        if let Some(validator) = &self.validator {
            validator(None, &candidate.graph).map_err(SessionError::Validation)?;
        }
        let generation = candidate.published_generation().await?;
        candidate.graph.set_current_session(launch);
        candidate.checkpoint_interval = self.checkpoint_interval;
        candidate.validator = self.validator.clone();
        candidate.admission_validator = self.admission_validator.clone();
        candidate.revision = self.revision.wrapping_add(1);
        *self = candidate;
        Ok(Some((receipt, generation)))
    }

    pub async fn transact_operation_published(
        &mut self,
        operation: [u8; 32],
        request: Vec<u8>,
        result: Vec<u8>,
        author: Author,
        deltas: Vec<G::Edit>,
        at: SystemTime,
    ) -> Result<OperationReceipt, SessionError> {
        self.transact_operation_published_checked(
            operation,
            request,
            result,
            author,
            deltas,
            at,
            |_| Ok(()),
        )
        .await
    }

    pub async fn transact_operation_published_checked(
        &mut self,
        operation: [u8; 32],
        request: Vec<u8>,
        result: Vec<u8>,
        author: Author,
        deltas: Vec<G::Edit>,
        at: SystemTime,
        validate: impl FnOnce(&G) -> Result<(), String>,
    ) -> Result<OperationReceipt, SessionError> {
        let session = self.id().as_uuid().to_string();
        let same = |held: &OperationReceipt| {
            held.request == request && held.result == result && held.session == session
        };
        let elsewhere = || {
            SessionError::Validation("Operation identity already belongs to another request".into())
        };
        if let Some(held) = self.operation_receipt(operation).await? {
            return if same(&held) {
                Ok(held)
            } else {
                Err(elsewhere())
            };
        }
        let key = self.operation_key(operation);
        let receipt_of = |generation: &str| OperationReceipt {
            session: session.clone(),
            request: request.clone(),
            result: result.clone(),
            generation: generation.to_owned(),
        };
        let found: Arc<Mutex<Option<OperationReceipt>>> = Arc::default();
        let record = |generation: Option<&str>| {
            let receipt = receipt_of(generation.expect("operation publishes"));
            let (key, seen) = (key.clone(), found.clone());
            let decide: Decide = Box::new(move |reader: &dyn muniment::TransactionReader| {
                let Some(bytes) = reader.get(&key).map_err(|e| e.to_string())? else {
                    let value = serde_json::to_vec(&receipt).expect("receipt serializes");
                    return Ok(vec![WriteOp::Put { key, value }]);
                };
                let held = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                *seen.lock().expect("operation record") = Some(held);
                Err("Operation identity already recorded".into())
            });
            CommitExtra {
                decide: Some(decide),
                ..CommitExtra::default()
            }
        };
        let committed = self
            .transact_change_with(at, true, record, move |candidate| {
                let (checked, applied) =
                    candidate.try_edit_as(author, ChangeKind::Edit, |graph| {
                        apply_all(graph, deltas)?;
                        Ok(validate(graph))
                    })?;
                checked.map_err(SessionError::Validation)?;
                Ok(applied)
            })
            .await;
        match committed {
            Ok((_, generation)) => Ok(receipt_of(&generation.expect("operation publishes"))),
            Err(SessionError::Validation(error)) => {
                match found.lock().expect("operation record").take() {
                    Some(held) if same(&held) => Ok(held),
                    Some(_) => Err(elsewhere()),
                    None => Err(SessionError::Validation(error)),
                }
            },
            Err(error) => Err(error),
        }
    }
}
