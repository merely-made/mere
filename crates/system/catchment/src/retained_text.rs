use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use identity::PersonaId;
use muniment::{Backend, JsonSlots};
use serde::{Deserialize, Serialize};

use crate::catalog::MereId;
#[cfg(not(target_arch = "wasm32"))]
use crate::catalog::ReservoirError;
use crate::custody::Custodied;
pub use crate::custody::StoreCustody as RetainedCustody;
use crate::paths::mere_dir;

pub const RETAINED_DB_FILENAME: &str = "retained.redb";
pub const KEEP_SETTING_SLOT: &str = "retained-text/keep-page-text/v1";
pub const KEEP_SETTING_SCHEMA: &str = "pandect.retained-text.keep/v1";
pub const MAX_KEPT_BYTES: usize = 256 * 1024;
pub const DEFAULT_KEPT_BYTES: usize = 128 * 1024;

pub fn retained_path(shared_root: &Path, persona: PersonaId, mere: MereId) -> PathBuf {
    mere_dir(shared_root, persona, mere).join(RETAINED_DB_FILENAME)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn open_mere_retained_backend(
    shared_root: &Path,
    persona: PersonaId,
    mere: MereId,
) -> Result<muniment::RedbBackend, ReservoirError> {
    crate::paths::open_mere_redb(shared_root, persona, mere, RETAINED_DB_FILENAME)
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeepPageText {
    pub enabled: bool,
    #[serde(default)]
    pub max_bytes: usize,
    #[serde(default)]
    pub excluded_origins: BTreeSet<String>,
}

#[derive(Serialize, Deserialize)]
struct StoredKeep {
    schema: String,
    #[serde(flatten)]
    setting: KeepPageText,
}

pub struct PlainCustody;

impl RetainedCustody for PlainCustody {
    fn writable(&self) -> Result<(), String> {
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Keeping {
    Off,
    On,
    Paused(String),
}

#[derive(Clone)]
pub struct RetainedText<B> {
    backend: Custodied<B>,
}

impl<B: Backend + Clone> RetainedText<B>
where
    Custodied<B>: Backend,
{
    pub fn new(backend: B, custody: Arc<dyn RetainedCustody>) -> Self {
        Self {
            backend: Custodied::new(backend, custody),
        }
    }

    pub fn backend(&self) -> &Custodied<B> {
        &self.backend
    }

    pub async fn setting(&self) -> Result<KeepPageText, String> {
        let stored: Option<StoredKeep> = JsonSlots::new(self.backend.clone())
            .load(KEEP_SETTING_SLOT)
            .await
            .map_err(|error| error.to_string())?;
        match stored {
            None => Ok(KeepPageText::default()),
            Some(stored) if stored.schema == KEEP_SETTING_SCHEMA => Ok(stored.setting),
            Some(_) => Err("the Keep page text setting has an unknown schema".into()),
        }
    }

    pub async fn set_setting(&self, setting: KeepPageText) -> Result<(), String> {
        self.backend.check_access()?;
        JsonSlots::new(self.backend.clone())
            .save(
                KEEP_SETTING_SLOT,
                &StoredKeep {
                    schema: KEEP_SETTING_SCHEMA.into(),
                    setting,
                },
            )
            .await
            .map_err(|error| error.to_string())
    }

    pub async fn keeping(&self) -> Result<Keeping, String> {
        if let Err(reason) = self.backend.check_access() {
            return Ok(Keeping::Paused(reason));
        }
        Ok(if self.setting().await?.enabled {
            Keeping::On
        } else {
            Keeping::Off
        })
    }

    pub async fn permit_write(&self) -> Result<KeepPageText, Keeping> {
        self.backend.check_access().map_err(Keeping::Paused)?;
        let setting = self.setting().await.map_err(Keeping::Paused)?;
        if !setting.enabled {
            return Err(Keeping::Off);
        }
        Ok(setting)
    }
}
