use super::profile;
use super::*;
use catchment::sealed::ValueCodec;
use eidetic::{
    BlobManifest, NoFetcher, PayloadSealer, PrivacyClass, TypedPayload,
    bundle::{Bundle, BundleLimits, verify_bundle_closure},
    custody::{
        CustodyScope,
        holds::{self, RetentionClaim},
        save_scoped_payload,
    },
};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Request {
    pub id: Uuid,
    pub author: String,
    pub authority: String,
    pub claimant: CustodyScope,
    pub parents: BTreeSet<String>,
    pub at_ms: u64,
    pub trigger: Trigger,
    pub label: String,
}

impl Request {
    pub fn key(&self) -> Hash {
        Hash::of(self.id.as_bytes())
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Retained {
    pub request: Request,
    pub binding: Binding,
    pub root: ManifestId,
}
impl Retained {
    pub fn event(&self) -> Result<Hash, String> {
        Ok(Hash::of(
            &eidetic::pack::to_canonical(&("mere.retained/v1", self)).map_err(err)?,
        ))
    }
}

pub trait Admission {
    fn admit_once(&mut self, event: &Retained) -> Result<(), String>;
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum State {
    AwaitWrite {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        expected: Option<Hash>,
        result: Hash,
    },
    Ready,
    Staged(ManifestId),
    Admitted(ManifestId),
    Complete(ManifestId),
    Cancelled,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
struct Intent {
    request: Request,
    binding: Binding,
    inputs: BTreeMap<String, Part>,
    dependencies: BTreeMap<String, ManifestId>,
    state: State,
    fingerprint: Hash,
}

pub struct Owner<'a> {
    pub store: &'a mut dyn eidetic::retention::CustodyStore,
    pub sealer: catchment::SharedSealer,
    pub scope: CustodyScope,
    pub privacy: PrivacyClass,
    pub quota: u64,
    pub authorize: &'a dyn Fn(&BlobManifest) -> eidetic::Result<()>,
}

fn key(scope: CustodyScope, id: Uuid) -> Result<String, String> {
    let namespace = Hash::of(&eidetic::pack::to_canonical(&scope).map_err(err)?).to_hex();
    Ok(format!("document/v1/{namespace}/{id}"))
}

impl Owner<'_> {
    async fn read(&self, id: Uuid) -> Result<Option<Intent>, String> {
        let path = key(self.scope, id)?;
        let Some(value) = self.store.get(&path).await.map_err(err)? else {
            return Ok(None);
        };
        let bytes = ValueCodec::chunked(self.sealer.clone())
            .unseal(&path, &value)
            .map_err(err)?;
        let intent: Intent = eidetic::pack::from_canonical(&bytes).map_err(err)?;
        if intent.request.id != id {
            return Err("mismatched pending record".into());
        }
        Ok(Some(intent))
    }
    async fn persist(&mut self, intent: &Intent) -> Result<(), String> {
        let path = key(self.scope, intent.request.id)?;
        let bytes = eidetic::pack::to_canonical(intent).map_err(err)?;
        let sealed = ValueCodec::chunked(self.sealer.clone())
            .seal(&path, &bytes)
            .map_err(err)?;
        self.store.put(&path, &sealed).await.map_err(err)
    }
    async fn required(&self, id: Uuid) -> Result<Intent, String> {
        self.read(id)
            .await?
            .ok_or_else(|| "missing capture intent".into())
    }
    pub async fn status(&self, id: Uuid) -> Result<State, String> {
        Ok(self.required(id).await?.state)
    }
    pub async fn requests(&self) -> Result<Vec<Uuid>, String> {
        let path = key(self.scope, Uuid::nil())?;
        let prefix = &path[..path.len() - 36];
        self.store
            .list(prefix)
            .await
            .map_err(err)?
            .iter()
            .map(|k| {
                k.strip_prefix(prefix)
                    .ok_or("invalid request key")?
                    .parse()
                    .map_err(err)
            })
            .collect()
    }
    pub async fn prepare(
        &mut self,
        request: Request,
        capture: &Capture,
        write: Option<(Option<Hash>, Hash)>,
        check: impl FnOnce(&Request, &Binding) -> bool,
    ) -> Result<State, String> {
        if request.id.is_nil()
            || request.author.is_empty()
            || request.authority.is_empty()
            || request.trigger == Trigger::Save && write.is_none()
            || request.trigger != Trigger::Save && write.is_some()
            || !check(&request, &capture.binding)
        {
            return Err("refused capture".into());
        }
        let inputs = capture.members()?;
        if let Some((expected, result)) = write {
            let entry = |s: &Source| Hash::of(&s.parts[&s.entry].bytes);
            let working = entry(&capture.working);
            let saved = match &capture.baseline {
                Baseline::SameAsWorking => Some(working),
                Baseline::Distinct(s) => Some(entry(s)),
                Baseline::NeverSaved => None,
            };
            if expected != saved || result != working {
                return Err("native save digests do not describe the accepted revision".into());
            }
        }
        let fingerprint = Hash::of(
            &eidetic::pack::to_canonical(&(
                &request,
                &inputs,
                &capture.dependencies,
                write
                    .map(|(old, new)| (old.into_iter().collect::<Vec<_>>(), new))
                    .into_iter()
                    .collect::<Vec<_>>(),
            ))
            .map_err(err)?,
        );
        if let Some(prior) = self.read(request.id).await? {
            return if prior.fingerprint == fingerprint {
                Ok(prior.state)
            } else {
                Err("capture id reused".into())
            };
        }
        let state = match write {
            Some((expected, result)) => State::AwaitWrite { expected, result },
            None => State::Ready,
        };
        let intent = Intent {
            request,
            binding: capture.binding.clone(),
            inputs,
            dependencies: capture.dependencies.clone(),
            state: state.clone(),
            fingerprint,
        };
        self.persist(&intent).await?;
        Ok(state)
    }
    pub async fn reserve_save(&mut self, id: Uuid) -> Result<ManifestId, String> {
        let intent = self.required(id).await?;
        if !matches!(intent.state, State::AwaitWrite { .. }) {
            return Err("reservation requires a pending file save".into());
        }
        self.stage(&intent).await
    }
    pub async fn written(&mut self, id: Uuid, accepted: bool) -> Result<State, String> {
        let mut intent = self.required(id).await?;
        if matches!(intent.state, State::AwaitWrite { .. }) {
            intent.state = if accepted {
                State::Ready
            } else {
                intent.inputs.clear();
                State::Cancelled
            };
            self.persist(&intent).await?;
        }
        if intent.state == State::Cancelled {
            holds::abandon_stage(self.store, self.scope, intent.request.key())
                .await
                .map_err(err)?;
        }
        Ok(intent.state)
    }
    pub async fn reconcile(&mut self, id: Uuid, observed: Option<Hash>) -> Result<State, String> {
        match self.status(id).await? {
            State::AwaitWrite { expected, result }
                if expected != Some(result) && observed == Some(result) =>
            {
                self.written(id, true).await
            },
            State::AwaitWrite { expected, result }
                if expected != Some(result) && observed == expected =>
            {
                self.written(id, false).await
            },
            State::AwaitWrite { .. } => Err("ambiguous native write; review required".into()),
            state => Ok(state),
        }
    }
    pub async fn historical(&mut self, root: ManifestId) -> Result<restore::Historical, String> {
        Ok(restore::Historical::verified(root, self.open(root).await?))
    }
    pub async fn open(&mut self, root: ManifestId) -> Result<Capture, String> {
        let sealer = self.sealer.as_ref() as &dyn PayloadSealer;
        let closure = verify_bundle_closure(
            self.store,
            &mut NoFetcher,
            Some(sealer),
            root,
            BundleLimits::default(),
            self.authorize,
        )
        .await
        .map_err(err)?;
        let mut parts = BTreeMap::new();
        for m in closure.members {
            if m.manifest.custody_scope().map_err(err)? != Some(self.scope)
                || m.manifest.privacy != self.privacy
            {
                return Err("checkpoint custody mismatch".into());
            }
            parts.insert(
                m.manifest.id.store_key(),
                Part {
                    schema: m.manifest.schema,
                    bytes: m.bytes,
                },
            );
        }
        profile::open(parts.get(&root.store_key()).ok_or("missing root")?, &parts)
    }
    /// The verified members of a complete version, for carrying to another device.
    pub async fn members(
        &mut self,
        root: ManifestId,
    ) -> Result<(BTreeMap<String, Part>, BTreeMap<String, ManifestId>), String> {
        let capture = self.open(root).await?;
        Ok((capture.members()?, capture.dependencies))
    }

    /// Takes in a version kept on another device of the same claimant.
    /// Its contents must reproduce the exact root its owner signed.
    pub async fn adopt(
        &mut self,
        event: &Retained,
        inputs: BTreeMap<String, Part>,
        dependencies: BTreeMap<String, ManifestId>,
        gate: &mut impl Admission,
    ) -> Result<(), String> {
        let id = event.request.id;
        if event.request.claimant != self.scope {
            return Err("a kept version belongs to another claimant".into());
        }
        if self.read(id).await?.is_none() {
            let mut intent = Intent {
                request: event.request.clone(),
                binding: event.binding.clone(),
                fingerprint: event.event()?,
                inputs,
                dependencies,
                state: State::Ready,
            };
            // An abandoned stage would refuse the genuine version later, so check first.
            if self.write_members(&intent).await? != event.root {
                return Err("a kept version does not match its signed root".into());
            }
            intent.state = State::Staged(self.stage(&intent).await?);
            self.persist(&intent).await?;
        }
        if self.complete(id, gate).await? != *event {
            return Err("capture id reused".into());
        }
        Ok(())
    }
    async fn write_members(&mut self, i: &Intent) -> Result<ManifestId, String> {
        let sealer = Some(self.sealer.as_ref() as &dyn PayloadSealer);
        let mut ids = BTreeMap::new();
        for (name, part) in &i.inputs {
            let id = save_scoped_payload(
                self.store,
                sealer,
                self.scope,
                part.schema,
                &part.bytes,
                self.privacy,
            )
            .await
            .map_err(err)?;
            ids.insert(name.clone(), id);
        }
        let b = profile::bundle(i.binding.document, ids, &i.dependencies);
        save_scoped_payload(
            self.store,
            sealer,
            self.scope,
            Bundle::schema_ref(),
            &b.serialize_to_bytes().map_err(err)?,
            self.privacy,
        )
        .await
        .map_err(err)
    }
    async fn stage(&mut self, i: &Intent) -> Result<ManifestId, String> {
        let root = self.write_members(i).await?;
        let sealer = Some(self.sealer.as_ref() as &dyn PayloadSealer);
        holds::stage_bundle(
            self.store,
            sealer,
            self.scope,
            i.request.key(),
            root,
            BundleLimits::default(),
            self.quota,
            self.authorize,
        )
        .await
        .map_err(err)?;
        Ok(root)
    }
    pub async fn complete(
        &mut self,
        id: Uuid,
        gate: &mut impl Admission,
    ) -> Result<Retained, String> {
        let mut i = self.required(id).await?;
        if i.state == State::Ready {
            let root = self.stage(&i).await?;
            i.state = State::Staged(root);
            self.persist(&i).await?;
        }
        let root = match i.state {
            State::Staged(root) | State::Admitted(root) | State::Complete(root) => root,
            _ => return Err("native save unresolved or cancelled".into()),
        };
        let event = Retained {
            request: i.request.clone(),
            binding: i.binding.clone(),
            root,
        };
        if matches!(i.state, State::Staged(_)) {
            let opened = self.open(root).await?;
            if opened.binding != i.binding
                || opened.members()? != i.inputs
                || opened.dependencies != i.dependencies
            {
                return Err("checkpoint does not match accepted inputs".into());
            }
            gate.admit_once(&event)?;
            i.state = State::Admitted(root);
            self.persist(&i).await?;
        }
        if matches!(i.state, State::Admitted(_)) {
            let claim = RetentionClaim {
                event: event.event()?,
                claimant: i.request.claimant,
                root,
            };
            holds::acknowledge_stage(self.store, self.scope, i.request.key(), claim)
                .await
                .map_err(err)?;
            i.state = State::Complete(root);
            i.inputs.clear();
            self.persist(&i).await?;
        }
        Ok(event)
    }
}
