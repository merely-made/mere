use crate::git::Checkout;
use mere_projects::{Content, Mode};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Seen {
    Absent,
    File(SeenFile),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeenFile {
    pub mode: Mode,
    pub blob: String,
    pub bytes: Vec<u8>,
}

impl Seen {
    pub fn holds(&self, content: &Content) -> bool {
        match (self, content) {
            (Self::Absent, Content::Absent) => true,
            (Self::File(seen), Content::File(file)) => {
                seen.blob == file.blob && seen.mode == file.mode
            },
            _ => false,
        }
    }
}

pub(crate) fn read(path: &Path) -> Result<Option<(bool, bool, Vec<u8>)>, String> {
    let meta = match path.symlink_metadata() {
        Ok(meta) => meta,
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            return Ok(None);
        },
        Err(e) => return Err(e.to_string()),
    };
    if meta.is_symlink() {
        let target = std::fs::read_link(path).map_err(|e| e.to_string())?;
        let target = target.to_str().ok_or("a link target is not UTF-8")?;
        return Ok(Some((true, false, target.replace('\\', "/").into_bytes())));
    }
    if meta.is_dir() {
        return Ok(None);
    }
    if !meta.is_file() {
        return Err("not a regular file".into());
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    Ok(Some((false, executable(&meta), bytes)))
}

pub(crate) fn mode(kept: bool, link: bool, executable: bool, recorded: Option<Mode>) -> Mode {
    match recorded {
        _ if link => Mode::Symlink,
        Some(recorded) if !kept => recorded,
        _ if executable => Mode::Executable,
        _ => Mode::Regular,
    }
}

#[cfg(unix)]
fn executable(meta: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn executable(_: &std::fs::Metadata) -> bool {
    false
}

impl Checkout {
    pub(crate) fn see(&self, path: &str, recorded: Option<Mode>) -> Result<Seen, String> {
        let Some(place) = self.place(path)? else {
            return Ok(Seen::Absent);
        };
        let Some((link, executable, bytes)) = read(&place)? else {
            return Ok(Seen::Absent);
        };
        let mode = mode(self.file_modes, link, executable, recorded);
        Ok(Seen::File(SeenFile {
            blob: self.blob_id(path, mode, &bytes)?,
            mode,
            bytes,
        }))
    }

    pub(crate) fn place(&self, path: &str) -> Result<Option<PathBuf>, String> {
        let mut place = self.root().to_owned();
        let mut parts = path.split('/').peekable();
        while let Some(part) = parts.next() {
            place.push(part);
            if parts.peek().is_none() {
                break;
            }
            match place.symlink_metadata() {
                Ok(meta) if meta.is_symlink() => return Ok(None),
                _ => {},
            }
        }
        Ok(Some(place))
    }

    pub(crate) fn obstruction(&self, path: &str) -> Result<Option<String>, String> {
        let mut folder = self.root().to_owned();
        let mut parts = path.split('/').peekable();
        while let Some(part) = parts.next() {
            let last = parts.peek().is_none();
            if let Ok(entries) = folder.read_dir() {
                for entry in entries {
                    let name = entry.map_err(|e| e.to_string())?.file_name();
                    let name = name.to_string_lossy();
                    if name != part && name.to_lowercase() == part.to_lowercase() {
                        return Ok(Some(format!(
                            "{name} is already here under another spelling"
                        )));
                    }
                }
            }
            folder.push(part);
            match folder.symlink_metadata() {
                Ok(meta) if !last && meta.is_symlink() => {
                    return Ok(Some(format!("{part} is a link out of this path")));
                },
                Ok(meta) if !last && !meta.is_dir() => {
                    return Ok(Some(format!("{part} is a file, not a folder")));
                },
                Ok(meta) if last && meta.is_dir() && !meta.is_symlink() => {
                    return Ok(Some(format!("{part} is a folder")));
                },
                Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
                Err(e) => return Ok(Some(e.to_string())),
                Ok(_) => {},
            }
        }
        Ok(None)
    }
}
