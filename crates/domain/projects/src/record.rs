use crate::path::{Membership, RelPath, Scope};
use catchment::MereBlobRef;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use uuid::Uuid;

pub const MAX_RECORD_BYTES: usize = 4 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Revision(pub [u8; 32]);

impl fmt::Display for Revision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

impl fmt::Debug for Revision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Revision({self})")
    }
}

impl From<Revision> for String {
    fn from(revision: Revision) -> Self {
        revision.to_string()
    }
}

impl TryFrom<String> for Revision {
    type Error = String;
    fn try_from(text: String) -> Result<Self, String> {
        if !lower_hex(&text, 64) {
            return Err("a revision is 64 lowercase hex digits".into());
        }
        let mut bytes = [0; 32];
        for (i, byte) in bytes.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).map_err(|e| e.to_string())?;
        }
        Ok(Self(bytes))
    }
}

fn lower_hex(text: &str, len: usize) -> bool {
    text.len() == len && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ObjectFormat {
    Sha1,
    Sha256,
}

impl ObjectFormat {
    fn holds(self, id: &str) -> bool {
        lower_hex(id, if self == Self::Sha1 { 40 } else { 64 })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Repository {
    pub format: ObjectFormat,
    pub roots: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dependency {
    pub source: String,
    pub item: String,
    pub version: String,
    pub role: String,
    pub body: Option<MereBlobRef>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectReference {
    pub project: Uuid,
    pub name: String,
    pub repository: Option<Repository>,
    pub scope: Scope,
    pub dependencies: BTreeMap<String, Dependency>,
    pub forked_from: Option<Uuid>,
    pub follows: BTreeSet<Revision>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GitBase {
    pub repository: Repository,
    pub commit: String,
    pub subtree: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    Regular,
    Executable,
    Symlink,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileVersion {
    pub mode: Mode,
    pub blob: String,
    pub body: MereBlobRef,
}

impl FileVersion {
    pub fn same_content(&self, other: &Self) -> bool {
        self.mode == other.mode && self.blob == other.blob
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Content {
    Absent,
    File(FileVersion),
}

impl Content {
    pub fn file(&self) -> Option<&FileVersion> {
        match self {
            Self::Absent => None,
            Self::File(file) => Some(file),
        }
    }

    pub fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Absent, Self::Absent) => true,
            (Self::File(a), Self::File(b)) => a.same_content(b),
            _ => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Buffer {
    pub opened: Content,
    pub text: FileVersion,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub base: Content,
    pub staged: Content,
    pub disk: Content,
    pub buffers: BTreeMap<String, Buffer>,
    pub moved_from: Option<RelPath>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Version {
    Staged,
    Disk,
    Buffer(String),
}

impl Change {
    pub fn version(&self, version: &Version) -> Option<Content> {
        match version {
            Version::Staged => Some(self.staged.clone()),
            Version::Disk => Some(self.disk.clone()),
            Version::Buffer(editor) => self
                .buffers
                .get(editor)
                .map(|buffer| Content::File(buffer.text.clone())),
        }
    }

    pub fn working_versions(&self) -> Vec<Version> {
        let mut found: Vec<(Version, Content)> = Vec::new();
        let named =
            std::iter::once(Version::Disk).chain(self.buffers.keys().cloned().map(Version::Buffer));
        for version in named {
            let Some(content) = self.version(&version) else {
                continue;
            };
            let unedited_disk =
                version == Version::Disk && self.buffers.values().any(|b| b.opened.same(&content));
            if !unedited_disk && !found.iter().any(|(_, held)| held.same(&content)) {
                found.push((version, content));
            }
        }
        found.into_iter().map(|(version, _)| version).collect()
    }

    fn contents(&self) -> impl Iterator<Item = &Content> {
        [&self.base, &self.staged, &self.disk]
            .into_iter()
            .chain(self.buffers.values().map(|buffer| &buffer.opened))
    }

    pub fn files(&self) -> impl Iterator<Item = &FileVersion> {
        self.contents()
            .filter_map(Content::file)
            .chain(self.buffers.values().map(|buffer| &buffer.text))
    }

    fn differs(&self) -> bool {
        !self.staged.same(&self.base)
            || !self.disk.same(&self.base)
            || self
                .buffers
                .values()
                .any(|buffer| !Content::File(buffer.text.clone()).same(&self.base))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrivateDraft {
    pub draft: Uuid,
    pub project: Uuid,
    pub reference: Revision,
    pub base: Option<GitBase>,
    pub follows: BTreeSet<Revision>,
    pub captured_at_ms: u64,
    pub device: String,
    pub changes: BTreeMap<RelPath, Change>,
    pub unread: BTreeMap<String, String>,
}

pub trait Record: Serialize + for<'de> Deserialize<'de> {
    const KIND: &'static str;
    fn follows(&self) -> &BTreeSet<Revision>;
    fn validate(&self) -> Result<(), String>;

    fn canonical(&self) -> Result<String, String> {
        let text = serde_json::to_string(self).map_err(|e| e.to_string())?;
        if text.len() > MAX_RECORD_BYTES {
            return Err(format!("the record is over {MAX_RECORD_BYTES} bytes"));
        }
        Ok(text)
    }

    fn revision(&self) -> Result<Revision, String> {
        let text = self.canonical()?;
        let named = [
            b"mere.projects/".as_slice(),
            Self::KIND.as_bytes(),
            b"/v1\0",
            text.as_bytes(),
        ];
        Ok(Revision(*blake3::hash(&named.concat()).as_bytes()))
    }
}

impl Record for ProjectReference {
    const KIND: &'static str = "reference";

    fn follows(&self) -> &BTreeSet<Revision> {
        &self.follows
    }

    fn validate(&self) -> Result<(), String> {
        if self.project.is_nil() || self.name.trim().is_empty() {
            return Err("a project needs an id and a name".into());
        }
        if self.forked_from == Some(self.project) {
            return Err("a fork has its own project id".into());
        }
        self.repository.as_ref().map_or(Ok(()), check_repository)?;
        for (name, dependency) in &self.dependencies {
            let blank = [
                &dependency.source,
                &dependency.item,
                &dependency.version,
                &dependency.role,
            ]
            .iter()
            .any(|part| part.trim().is_empty());
            if name.trim().is_empty() || blank {
                return Err("a dependency names its source, item, version and role".into());
            }
        }
        self.scope.validate()
    }
}

fn check_repository(repository: &Repository) -> Result<(), String> {
    if repository.roots.is_empty()
        || !repository
            .roots
            .iter()
            .all(|id| repository.format.holds(id))
    {
        return Err("a repository is named by its root commits".into());
    }
    Ok(())
}

impl Record for PrivateDraft {
    const KIND: &'static str = "draft";

    fn follows(&self) -> &BTreeSet<Revision> {
        &self.follows
    }

    fn validate(&self) -> Result<(), String> {
        if self.draft.is_nil() || self.project.is_nil() {
            return Err("a draft needs its own id and its project's".into());
        }
        if let Some(base) = &self.base {
            check_repository(&base.repository)?;
            let format = base.repository.format;
            if !format.holds(&base.commit)
                || !base.subtree.as_ref().is_none_or(|id| format.holds(id))
            {
                return Err("a Git base names an exact commit and subtree".into());
            }
        }
        for (path, change) in &self.changes {
            self.check_change(change)
                .map_err(|e| format!("{path}: {e}"))?;
        }
        Ok(())
    }
}

impl PrivateDraft {
    fn check_change(&self, change: &Change) -> Result<(), String> {
        if !change.differs() {
            return Err("nothing here differs from the base".into());
        }
        if self.base.is_none() && change.base != Content::Absent {
            return Err("a draft with no base has no base content".into());
        }
        if change.buffers.keys().any(|editor| editor.trim().is_empty()) {
            return Err("an open buffer names its editor".into());
        }
        let ids = |file: &FileVersion| match &self.base {
            Some(base) => base.repository.format.holds(&file.blob),
            None => ObjectFormat::Sha1.holds(&file.blob) || ObjectFormat::Sha256.holds(&file.blob),
        };
        if !change.files().all(ids) {
            return Err("a file version names its Git blob id".into());
        }
        if let Some(from) = &change.moved_from {
            let source = self
                .changes
                .get(from)
                .ok_or("a move records both of its sides")?;
            if source.base == Content::Absent || source.disk != Content::Absent {
                return Err("a move's source is a deleted base file".into());
            }
        }
        Ok(())
    }

    pub(crate) fn check_scope(&self, scope: &Scope) -> Result<(), String> {
        match self
            .changes
            .keys()
            .find(|path| scope.membership(path) != Membership::Member)
        {
            Some(path) => Err(format!("{path} is outside the project's declared scope")),
            None => Ok(()),
        }
    }
}
