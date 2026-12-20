use std::path::{Path, PathBuf};

use identity::PersonaId;
use sporran::PERSONAS_DIR;

use crate::catalog::MereId;
#[cfg(not(target_arch = "wasm32"))]
use crate::catalog::ReservoirError;

pub const RESERVOIR_DIR: &str = "reservoir";
pub const RESERVOIR_DB_FILENAME: &str = "reservoir.redb";
pub const MERES_DIR: &str = "meres";

pub fn reservoir_dir(shared_root: &Path, persona: PersonaId) -> PathBuf {
    shared_root
        .join(PERSONAS_DIR)
        .join(persona.as_uuid().to_string())
        .join(RESERVOIR_DIR)
}

pub fn mere_dir(shared_root: &Path, persona: PersonaId, mere: MereId) -> PathBuf {
    reservoir_dir(shared_root, persona)
        .join(MERES_DIR)
        .join(mere.0.to_string())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn open_reservoir_backend(
    shared_root: &Path,
    persona: PersonaId,
) -> Result<muniment::RedbBackend, ReservoirError> {
    let dir = reservoir_dir(shared_root, persona);
    std::fs::create_dir_all(&dir).map_err(|error| ReservoirError::Open {
        path: dir.clone(),
        reason: error.to_string(),
    })?;
    open_redb(dir.join(RESERVOIR_DB_FILENAME))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn open_mere_backend(
    shared_root: &Path,
    persona: PersonaId,
    mere: MereId,
) -> Result<muniment::DirectoryBackend, ReservoirError> {
    let dir = mere_dir(shared_root, persona, mere);
    muniment::DirectoryBackend::open(&dir).map_err(|error| ReservoirError::Open {
        path: dir,
        reason: error.to_string(),
    })
}

#[cfg(not(target_arch = "wasm32"))]
pub fn open_mere_archive_backend(
    shared_root: &Path,
    persona: PersonaId,
    mere: MereId,
) -> Result<muniment::RedbBackend, ReservoirError> {
    open_mere_redb(shared_root, persona, mere, "archive.redb")
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn open_mere_redb(
    shared_root: &Path,
    persona: PersonaId,
    mere: MereId,
    file: &str,
) -> Result<muniment::RedbBackend, ReservoirError> {
    let path = mere_dir(shared_root, persona, mere).join(file);
    std::fs::create_dir_all(path.parent().expect("mere directory")).map_err(|error| {
        ReservoirError::Open {
            path: path.clone(),
            reason: error.to_string(),
        }
    })?;
    open_redb(path)
}

#[cfg(not(target_arch = "wasm32"))]
fn open_redb(path: PathBuf) -> Result<muniment::RedbBackend, ReservoirError> {
    muniment::RedbBackend::open(&path).map_err(|error| ReservoirError::Open {
        path,
        reason: error.to_string(),
    })
}
