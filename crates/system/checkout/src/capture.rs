use crate::Bodies;
use crate::disk::{Seen, SeenFile};
use crate::git::{Checkout, Entry, Index};
use mere_projects::{
    Buffer, Change, Content, FileVersion, Membership, Mode, PrivateDraft, ProjectReference, Record,
    RelPath, Revision,
};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

pub(crate) const TEMPORARY: &str = ".mere-recovery-";

pub struct OpenBuffer {
    pub path: RelPath,
    pub editor: String,
    pub opened: Option<Vec<u8>>,
    pub text: Vec<u8>,
}

pub struct Stamp {
    pub draft: Uuid,
    pub device: String,
    pub captured_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Withheld {
    PrivateName,
    Ignored,
    OutsideScope,
    UnportableName(String),
    Submodule,
    UnresolvedMerge,
}

#[derive(Debug)]
pub struct Captured {
    pub draft: PrivateDraft,
    pub withheld: BTreeMap<String, Withheld>,
}

struct Work<'a> {
    checkout: &'a Checkout,
    reference: &'a ProjectReference,
    base: BTreeMap<String, Entry>,
    index: Index,
    staged: BTreeMap<[u8; 32], catchment::MereBlobRef>,
    bodies: &'a mut dyn Bodies,
}

impl Checkout {
    pub fn capture(
        &self,
        reference: &ProjectReference,
        stamp: Stamp,
        follows: &BTreeMap<Revision, PrivateDraft>,
        buffers: Vec<OpenBuffer>,
        bodies: &mut dyn Bodies,
    ) -> Result<Captured, String> {
        let base = self.base(&reference.scope)?;
        if let (Some(base), Some(repository)) = (&base, &reference.repository)
            && base.repository != *repository
        {
            return Err("this checkout belongs to another repository".into());
        }
        let under = reference.scope.root.as_ref().map(RelPath::as_str);
        let mut work = Work {
            checkout: self,
            reference,
            base: match &base {
                Some(base) => self.tree(&base.commit, under)?,
                None => BTreeMap::new(),
            },
            index: self.index(under)?,
            staged: BTreeMap::new(),
            bodies,
        };
        let mut withheld = BTreeMap::new();
        let mut paths = BTreeSet::new();
        for path in work.candidates(under)? {
            let Some(inside) = inside(under, &path) else {
                continue;
            };
            match RelPath::new(inside) {
                Ok(name) => match reference.scope.membership(&name) {
                    Membership::Member => {
                        paths.insert(name);
                    },
                    Membership::Private => {
                        withheld.insert(path, Withheld::PrivateName);
                    },
                    Membership::Outside => {},
                },
                Err(reason) => {
                    withheld.insert(path, Withheld::UnportableName(reason));
                },
            }
        }
        let mut open: BTreeMap<RelPath, Vec<OpenBuffer>> = BTreeMap::new();
        for buffer in buffers {
            let path = reference.scope.in_repository(&buffer.path);
            let tracked = work.index.entries.contains_key(&path) || work.base.contains_key(&path);
            let refusal = match reference.scope.membership(&buffer.path) {
                Membership::Outside => Some(Withheld::OutsideScope),
                Membership::Private => Some(Withheld::PrivateName),
                Membership::Member if !tracked && self.ignored(&path)? => Some(Withheld::Ignored),
                Membership::Member => None,
            };
            if let Some(refusal) = refusal {
                withheld.insert(path, refusal);
                continue;
            }
            paths.insert(buffer.path.clone());
            open.entry(buffer.path.clone()).or_default().push(buffer);
        }
        let (mut changes, mut unread) = (BTreeMap::new(), BTreeMap::new());
        for path in paths {
            let whole = reference.scope.in_repository(&path);
            if work.index.submodules.contains(&whole) {
                withheld.insert(whole, Withheld::Submodule);
                continue;
            }
            if work.index.unmerged.contains(&whole) {
                withheld.insert(whole.clone(), Withheld::UnresolvedMerge);
            }
            match work.change(&whole, open.remove(&path).unwrap_or_default())? {
                Ok(Some(change)) => {
                    changes.insert(path, change);
                },
                Ok(None) => {},
                Err(reason) => {
                    if let Some(kept) = earlier(follows, &base, &path) {
                        changes.insert(path.clone(), kept);
                    }
                    unread.insert(path.to_string(), reason);
                },
            }
        }
        mark_moves(&mut changes);
        let draft = PrivateDraft {
            draft: stamp.draft,
            project: reference.project,
            reference: reference.revision()?,
            base,
            follows: follows.keys().copied().collect(),
            captured_at_ms: stamp.captured_at_ms,
            device: stamp.device,
            changes,
            unread,
        };
        draft.validate()?;
        Ok(Captured { draft, withheld })
    }
}

impl Work<'_> {
    fn candidates(&self, under: Option<&str>) -> Result<BTreeSet<String>, String> {
        let mut paths: BTreeSet<String> = self.checkout.edited(under)?.into_iter().collect();
        paths.extend(self.checkout.untracked(under)?.into_iter().filter(|path| {
            !path
                .rsplit('/')
                .next()
                .unwrap_or(path)
                .starts_with(TEMPORARY)
        }));
        paths.extend(self.index.unmerged.iter().cloned());
        paths.extend(self.index.unwatched.iter().cloned());
        let names = self.base.keys().chain(self.index.entries.keys());
        paths.extend(
            names
                .filter(|path| self.base.get(*path) != self.index.entries.get(*path))
                .cloned(),
        );
        Ok(paths)
    }

    fn change(
        &mut self,
        path: &str,
        buffers: Vec<OpenBuffer>,
    ) -> Result<Result<Option<Change>, String>, String> {
        let base = self.base.get(path).cloned();
        let staged = match self.index.unmerged.contains(path) {
            true => base.clone(),
            false => self.index.entries.get(path).cloned(),
        };
        let recorded = staged.as_ref().or(base.as_ref()).map(|entry| entry.mode);
        let seen = match self.checkout.see(path, recorded) {
            Ok(Seen::Absent) if self.index.unwatched.contains(path) => match &staged {
                Some(_) => None,
                None => Some(Seen::Absent),
            },
            Ok(seen) => Some(seen),
            Err(reason) => return Ok(Err(reason)),
        };
        let disk_differs = seen.as_ref().is_some_and(|seen| !sees(seen, base.as_ref()));
        if !disk_differs && staged == base && buffers.is_empty() {
            return Ok(Ok(None));
        }
        let base = match self.stored(base) {
            Ok(content) => content,
            Err(reason) => return Ok(Err(reason)),
        };
        let staged = match self.stored(staged) {
            Ok(content) => content,
            Err(reason) => return Ok(Err(reason)),
        };
        let disk = match seen {
            None => staged.clone(),
            Some(Seen::Absent) => Content::Absent,
            Some(Seen::File(file)) => Content::File(self.staged_file(file)?),
        };
        let mode = recorded.unwrap_or(Mode::Regular);
        let mut held = BTreeMap::new();
        for buffer in buffers {
            let opened = match buffer.opened {
                Some(bytes) => Content::File(self.version(path, mode, bytes)?),
                None => Content::Absent,
            };
            let text = self.version(path, mode, buffer.text)?;
            if !Content::File(text.clone()).same(&disk)
                && held
                    .insert(buffer.editor, Buffer { opened, text })
                    .is_some()
            {
                return Err(format!("{path} is open twice in one editor"));
            }
        }
        let change = Change {
            base,
            staged,
            disk,
            buffers: held,
            moved_from: None,
        };
        let idle = change.buffers.is_empty()
            && change.disk.same(&change.base)
            && change.staged.same(&change.base);
        Ok(Ok((!idle).then_some(change)))
    }

    fn version(&mut self, path: &str, mode: Mode, bytes: Vec<u8>) -> Result<FileVersion, String> {
        let blob = self.checkout.blob_id(path, mode, &bytes)?;
        self.staged_file(SeenFile { mode, blob, bytes })
    }

    fn stored(&mut self, entry: Option<Entry>) -> Result<Content, String> {
        let Some(Entry { mode, blob }) = entry else {
            return Ok(Content::Absent);
        };
        let bytes = self.checkout.blob(&blob)?;
        self.staged_file(SeenFile { mode, blob, bytes })
            .map(Content::File)
    }

    fn staged_file(&mut self, file: SeenFile) -> Result<FileVersion, String> {
        let digest = *blake3::hash(&file.bytes).as_bytes();
        let body = match self.staged.get(&digest) {
            Some(body) => body.clone(),
            None => {
                let body = self.bodies.stage(&file.bytes)?;
                if body.content != digest || body.bytes != file.bytes.len() as u64 {
                    return Err(format!(
                        "{} was stored under another digest",
                        self.reference.name
                    ));
                }
                self.staged.insert(digest, body.clone());
                body
            },
        };
        Ok(FileVersion {
            mode: file.mode,
            blob: file.blob,
            body,
        })
    }
}

fn sees(seen: &Seen, entry: Option<&Entry>) -> bool {
    match (seen, entry) {
        (Seen::Absent, None) => true,
        (Seen::File(file), Some(entry)) => file.mode == entry.mode && file.blob == entry.blob,
        _ => false,
    }
}

fn inside<'a>(under: Option<&str>, path: &'a str) -> Option<&'a str> {
    match under {
        None => Some(path),
        Some(under) => path.strip_prefix(under)?.strip_prefix('/'),
    }
}

fn earlier(
    follows: &BTreeMap<Revision, PrivateDraft>,
    base: &Option<mere_projects::GitBase>,
    path: &RelPath,
) -> Option<Change> {
    let mut held = follows
        .values()
        .filter(|draft| draft.base == *base)
        .filter_map(|draft| draft.changes.get(path));
    match (held.next(), held.next()) {
        (Some(change), None) => Some(Change {
            moved_from: None,
            ..change.clone()
        }),
        _ => None,
    }
}

fn mark_moves(changes: &mut BTreeMap<RelPath, Change>) {
    let mut left: BTreeMap<String, Vec<RelPath>> = BTreeMap::new();
    let mut arrived: BTreeMap<String, Vec<RelPath>> = BTreeMap::new();
    for (path, change) in changes.iter() {
        match (&change.base, &change.disk) {
            (Content::File(base), Content::Absent) => {
                left.entry(base.blob.clone())
                    .or_default()
                    .push(path.clone());
            },
            (Content::Absent, Content::File(disk)) => {
                arrived
                    .entry(disk.blob.clone())
                    .or_default()
                    .push(path.clone());
            },
            _ => {},
        }
    }
    for (blob, to) in arrived {
        if let ([to], Some([from])) = (to.as_slice(), left.get(&blob).map(Vec::as_slice))
            && let Some(change) = changes.get_mut(to)
        {
            change.moved_from = Some(from.clone());
        }
    }
}
