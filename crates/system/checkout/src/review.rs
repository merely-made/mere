use crate::Bodies;
use crate::disk::Seen;
use crate::git::Checkout;
use mere_projects::{
    Change, Content, FileVersion, Mode, PrivateDraft, ProjectReference, Record, RelPath, Revision,
    Version,
};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BaseState {
    Same,
    Moved { head: Option<String> },
    Missing { commit: String },
    Unbased,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    Ready,
    AlreadyHere,
    Diverged,
    Choose(Vec<Version>),
    BodyUnavailable,
    Blocked(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub version: Option<Version>,
    pub wanted: Option<Content>,
    pub now: Seen,
    pub standing: Standing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Review {
    pub draft: Revision,
    pub base: BaseState,
    pub steps: BTreeMap<RelPath, Step>,
    pub unread: BTreeMap<String, String>,
    pub dependencies: BTreeMap<String, bool>,
    pub(crate) choices: BTreeMap<RelPath, Version>,
}

impl Checkout {
    pub fn review(
        &self,
        reference: &ProjectReference,
        draft: &PrivateDraft,
        choices: &BTreeMap<RelPath, Version>,
        bodies: &mut dyn Bodies,
    ) -> Result<Review, String> {
        if draft.project != reference.project || draft.reference != reference.revision()? {
            return Err("this draft belongs to another project or scope".into());
        }
        draft.validate()?;
        let here = self.repository()?;
        let base = match &draft.base {
            None => BaseState::Unbased,
            Some(base) if here.as_ref() != Some(&base.repository) => {
                return Err("this checkout belongs to another repository".into());
            },
            Some(base) => match self.head()? {
                Some(head) if head == base.commit => BaseState::Same,
                _ if !self.holds_commit(&base.commit)? => BaseState::Missing {
                    commit: base.commit.clone(),
                },
                head => BaseState::Moved { head },
            },
        };
        if let Some(stray) = choices
            .keys()
            .find(|path| !draft.changes.contains_key(path))
        {
            return Err(format!("the draft does not change {stray}"));
        }
        let mut steps = BTreeMap::new();
        for (path, change) in &draft.changes {
            let whole = reference.scope.in_repository(path);
            steps.insert(
                path.clone(),
                self.step(&whole, change, choices.get(path), bodies)?,
            );
        }
        let mut dependencies = BTreeMap::new();
        for (name, dependency) in &reference.dependencies {
            let held = match &dependency.body {
                Some(body) => bodies.read(body)?.is_some(),
                None => false,
            };
            dependencies.insert(name.clone(), held);
        }
        Ok(Review {
            draft: draft.revision()?,
            base,
            steps,
            unread: draft.unread.clone(),
            dependencies,
            choices: choices.clone(),
        })
    }

    fn step(
        &self,
        path: &str,
        change: &Change,
        chosen: Option<&Version>,
        bodies: &mut dyn Bodies,
    ) -> Result<Step, String> {
        let recorded = change.files().next().map(|file| file.mode);
        let now = self.see(path, recorded)?;
        let working = change.working_versions();
        let version = match (chosen, working.as_slice()) {
            (Some(version), _) => version.clone(),
            (None, [only]) => only.clone(),
            (None, _) => {
                return Ok(Step {
                    version: None,
                    wanted: None,
                    now,
                    standing: Standing::Choose(working),
                });
            },
        };
        let wanted = change
            .version(&version)
            .ok_or_else(|| format!("the draft holds no such version of {path}"))?;
        let standing = if now.holds(&wanted) {
            Standing::AlreadyHere
        } else if let Some(reason) = self.obstruction(path)?.or_else(|| escapes(path, &wanted)) {
            Standing::Blocked(reason)
        } else if !available(&wanted, bodies)? {
            Standing::BodyUnavailable
        } else if now.holds(&change.base) {
            Standing::Ready
        } else {
            Standing::Diverged
        };
        Ok(Step {
            version: Some(version),
            wanted: Some(wanted),
            now,
            standing,
        })
    }

    pub fn reconcile(
        &self,
        review: &Review,
        draft: &PrivateDraft,
        path: &RelPath,
        bodies: &mut dyn Bodies,
    ) -> Result<(Vec<u8>, bool), String> {
        let step = review
            .steps
            .get(path)
            .ok_or("the review holds no such path")?;
        let change = draft
            .changes
            .get(path)
            .ok_or("the draft holds no such path")?;
        let (Seen::File(ours), Some(Content::File(theirs))) = (&step.now, &step.wanted) else {
            return Err("only two edited files can be merged".into());
        };
        let theirs = body(theirs, bodies)?;
        let base = match &change.base {
            Content::File(base) => body(base, bodies)?,
            Content::Absent => Vec::new(),
        };
        if [&ours.bytes, &base, &theirs]
            .iter()
            .any(|bytes| bytes.contains(&0))
        {
            return Err("binary files cannot be merged; keep one version".into());
        }
        let like = |bytes: Vec<u8>| endings_like(&ours.bytes, bytes);
        self.merge(&ours.bytes, &like(base), &like(theirs))
    }
}

fn available(wanted: &Content, bodies: &mut dyn Bodies) -> Result<bool, String> {
    match wanted {
        Content::Absent => Ok(true),
        Content::File(file) => Ok(bodies.read(&file.body)?.is_some()),
    }
}

pub(crate) fn body(file: &FileVersion, bodies: &mut dyn Bodies) -> Result<Vec<u8>, String> {
    let bytes = bodies
        .read(&file.body)?
        .ok_or("a file body is unavailable here")?;
    if blake3::hash(&bytes).as_bytes() != &file.body.content {
        return Err("a file body differs from its reference".into());
    }
    Ok(bytes)
}

fn escapes(path: &str, wanted: &Content) -> Option<String> {
    let file = wanted.file().filter(|file| file.mode == Mode::Symlink)?;
    (cfg!(windows) || file.body.bytes > 4096)
        .then(|| format!("{path} is a link, which this checkout cannot restore"))
}

fn endings_like(reference: &[u8], bytes: Vec<u8>) -> Vec<u8> {
    let crlf = |bytes: &[u8]| bytes.windows(2).any(|pair| pair == b"\r\n");
    let mut unix = Vec::with_capacity(bytes.len());
    for (i, byte) in bytes.iter().enumerate() {
        if *byte != b'\r' || bytes.get(i + 1) != Some(&b'\n') {
            unix.push(*byte);
        }
    }
    if !crlf(reference) {
        return unix;
    }
    unix.split_inclusive(|byte| *byte == b'\n')
        .flat_map(|row| match row.split_last() {
            Some((b'\n', rest)) => [rest, b"\r\n"].concat(),
            _ => row.to_vec(),
        })
        .collect()
}
