use crate::Bodies;
use crate::capture::TEMPORARY;
use crate::disk::{self, Seen};
use crate::git::Checkout;
use crate::review::{Review, Standing, body};
use mere_projects::{Content, Mode, PrivateDraft, ProjectReference, RelPath, Revision};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use uuid::Uuid;

const PLAN: &str = "recovery.json";
const FINISHED: &str = "finished";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    Take,
    Reconciled(Vec<u8>),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Kept {
    digest: [u8; 32],
    mode: Mode,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlannedWrite {
    path: String,
    before: Option<Kept>,
    after: Option<Kept>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    id: Uuid,
    checkout: PathBuf,
    project: Uuid,
    draft: Revision,
    writes: Vec<PlannedWrite>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub completed: Vec<String>,
    pub changed_since: Vec<String>,
}

#[derive(Debug)]
pub struct Recovery {
    dir: PathBuf,
    plan: Plan,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Point {
    Prepared,
    Intended,
    Replaced,
    Marked,
}

impl Checkout {
    pub fn prepare(
        &self,
        reference: &ProjectReference,
        draft: &PrivateDraft,
        review: &Review,
        decisions: BTreeMap<RelPath, Decision>,
        state: &Path,
        bodies: &mut dyn Bodies,
    ) -> Result<Recovery, String> {
        if let Some(open) = Recovery::unfinished(state, self)?.first() {
            return Err(format!(
                "recovery {} of this checkout is unfinished",
                open.plan.id
            ));
        }
        if self.review(reference, draft, &review.choices, bodies)? != *review {
            return Err("the checkout changed after this review".into());
        }
        if decisions.is_empty() {
            return Err("no path was chosen".into());
        }
        let id = Uuid::new_v4();
        let dir = state.join(id.to_string());
        let mut writes = Vec::new();
        let mut contents = Vec::new();
        for (path, decision) in decisions {
            let step = review
                .steps
                .get(&path)
                .ok_or_else(|| format!("the draft does not change {path}"))?;
            let after = match (decision, &step.standing, &step.wanted) {
                (_, Standing::AlreadyHere, _) => continue,
                (Decision::Take, Standing::Ready, Some(Content::Absent)) => None,
                (Decision::Take, Standing::Ready, Some(Content::File(file))) => {
                    Some((file.mode, body(file, bodies)?))
                },
                (Decision::Reconciled(bytes), Standing::Ready | Standing::Diverged, wanted) => {
                    let mode = match (&step.now, wanted) {
                        (Seen::File(now), _) => now.mode,
                        (_, Some(Content::File(file))) => file.mode,
                        _ => Mode::Regular,
                    };
                    Some((mode, bytes))
                },
                (_, Standing::Diverged, _) => {
                    return Err(format!(
                        "{path} was edited here; reconcile the two versions"
                    ));
                },
                (_, standing, _) => {
                    return Err(format!("{path} cannot be recovered: {standing:?}"));
                },
            };
            let before = match &step.now {
                Seen::Absent => None,
                Seen::File(file) => Some((file.mode, file.bytes.clone())),
            };
            writes.push(PlannedWrite {
                path: reference.scope.in_repository(&path),
                before: before.as_ref().map(kept),
                after: after.as_ref().map(kept),
            });
            contents.extend(
                [before, after]
                    .into_iter()
                    .flatten()
                    .map(|(_, bytes)| bytes),
            );
        }
        writes.sort_by_key(|write| write.after.is_none());
        let plan = Plan {
            id,
            checkout: self.root().to_owned(),
            project: draft.project,
            draft: review.draft,
            writes,
        };
        fs::create_dir_all(dir.join("bodies")).map_err(err)?;
        for bytes in contents {
            let digest = *blake3::hash(&bytes).as_bytes();
            save(&dir.join("bodies").join(hex(&digest)), &bytes)?;
        }
        let text = serde_json::to_vec_pretty(&plan).map_err(err)?;
        save(&dir.join("recovery.json.new"), &text)?;
        fs::rename(dir.join("recovery.json.new"), dir.join(PLAN)).map_err(err)?;
        Ok(Recovery { dir, plan })
    }
}

impl Recovery {
    pub fn unfinished(state: &Path, checkout: &Checkout) -> Result<Vec<Self>, String> {
        let mut found = Vec::new();
        let Ok(entries) = state.read_dir() else {
            return Ok(found);
        };
        for entry in entries {
            let dir = entry.map_err(err)?.path();
            if !dir.join(PLAN).is_file() || dir.join(FINISHED).exists() {
                continue;
            }
            let recovery = Self::open(&dir)?;
            if recovery.plan.checkout == checkout.root() {
                found.push(recovery);
            }
        }
        Ok(found)
    }

    pub fn open(dir: &Path) -> Result<Self, String> {
        let text = fs::read(dir.join(PLAN)).map_err(err)?;
        let plan: Plan = serde_json::from_slice(&text).map_err(err)?;
        for write in &plan.writes {
            RelPath::new(write.path.as_str())?;
        }
        Ok(Self {
            dir: dir.to_owned(),
            plan,
        })
    }

    pub fn id(&self) -> Uuid {
        self.plan.id
    }

    pub fn draft(&self) -> Revision {
        self.plan.draft
    }

    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.plan.writes.iter().map(|write| write.path.as_str())
    }

    pub fn previous(&self, path: &str) -> Result<Option<Vec<u8>>, String> {
        let write = self
            .plan
            .writes
            .iter()
            .find(|write| write.path == path)
            .ok_or("this recovery did not touch that path")?;
        write
            .before
            .as_ref()
            .map(|kept| self.body(kept))
            .transpose()
    }

    pub fn run(&self, checkout: &Checkout) -> Result<Outcome, String> {
        self.run_until(checkout, &mut |_, _| true)
    }

    pub(crate) fn run_until(
        &self,
        checkout: &Checkout,
        go_on: &mut dyn FnMut(Point, usize) -> bool,
    ) -> Result<Outcome, String> {
        if checkout.root() != self.plan.checkout {
            return Err("this recovery belongs to another checkout".into());
        }
        let mut outcome = Outcome::default();
        for (n, write) in self.plan.writes.iter().enumerate() {
            let done = self.marker("done", n).exists();
            if done {
                discard(&self.spare(checkout, n, write))?;
            }
            if done || self.apply(checkout, n, write, go_on)? {
                outcome.completed.push(write.path.clone());
            } else {
                outcome.changed_since.push(write.path.clone());
            }
        }
        if outcome.changed_since.is_empty() {
            save(&self.dir.join(FINISHED), b"")?;
        }
        Ok(outcome)
    }

    pub fn leave_the_rest(&self) -> Result<(), String> {
        save(&self.dir.join(FINISHED), b"")
    }

    fn apply(
        &self,
        checkout: &Checkout,
        n: usize,
        write: &PlannedWrite,
        go_on: &mut dyn FnMut(Point, usize) -> bool,
    ) -> Result<bool, String> {
        let mut step = |point| {
            if go_on(point, n) {
                Ok(())
            } else {
                Err(format!("interrupted at {point:?} {n}"))
            }
        };
        let place = checkout.root().join(&write.path);
        let folder = place.parent().ok_or("a path has no folder")?;
        let spare = self.spare(checkout, n, write);
        let intended = self.marker("intended", n);
        let replaced = intended.exists() && spare.exists() == write.after.is_none();
        if !replaced {
            discard(&intended)?;
            discard(&spare)?;
            if checkout.obstruction(&write.path)?.is_some() {
                return Ok(false);
            }
            let now = present(checkout, write)?;
            if now != write.after {
                if now != write.before {
                    return Ok(false);
                }
                if let Some(after) = &write.after {
                    fs::create_dir_all(folder).map_err(err)?;
                    materialise(&spare, after.mode, &self.body(after)?)?;
                }
                step(Point::Prepared)?;
                save(&intended, b"")?;
                step(Point::Intended)?;
                if present(checkout, write)? != write.before {
                    discard(&intended)?;
                    discard(&spare)?;
                    return Ok(false);
                }
                let (from, to) = match &write.after {
                    Some(_) => (&spare, &place),
                    None => (&place, &spare),
                };
                fs::rename(from, to).map_err(err)?;
                step(Point::Replaced)?;
            }
        }
        save(&self.marker("done", n), b"")?;
        step(Point::Marked)?;
        discard(&spare)?;
        Ok(true)
    }

    fn spare(&self, checkout: &Checkout, n: usize, write: &PlannedWrite) -> PathBuf {
        let name = format!("{TEMPORARY}{}-{n}", self.plan.id);
        checkout.root().join(&write.path).with_file_name(name)
    }

    fn marker(&self, what: &str, n: usize) -> PathBuf {
        self.dir.join(format!("{what}-{n}"))
    }

    fn body(&self, kept: &Kept) -> Result<Vec<u8>, String> {
        let bytes = fs::read(self.dir.join("bodies").join(hex(&kept.digest))).map_err(err)?;
        if blake3::hash(&bytes).as_bytes() != &kept.digest {
            return Err("a saved recovery body is damaged".into());
        }
        Ok(bytes)
    }
}

fn kept((mode, bytes): &(Mode, Vec<u8>)) -> Kept {
    Kept {
        digest: *blake3::hash(bytes).as_bytes(),
        mode: *mode,
    }
}

fn present(checkout: &Checkout, write: &PlannedWrite) -> Result<Option<Kept>, String> {
    let recorded = write
        .before
        .as_ref()
        .or(write.after.as_ref())
        .map(|kept| kept.mode);
    let Some((link, executable, bytes)) = disk::read(&checkout.root().join(&write.path))? else {
        return Ok(None);
    };
    let mode = disk::mode(checkout.file_modes, link, executable, recorded);
    Ok(Some(kept(&(mode, bytes))))
}

fn materialise(path: &Path, mode: Mode, bytes: &[u8]) -> Result<(), String> {
    if mode == Mode::Symlink {
        return link(path, bytes);
    }
    let mut file = File::create_new(path).map_err(err)?;
    file.write_all(bytes).map_err(err)?;
    if mode == Mode::Executable {
        allow_running(&file)?;
    }
    file.sync_all().map_err(err)
}

#[cfg(unix)]
fn link(path: &Path, target: &[u8]) -> Result<(), String> {
    use std::os::unix::ffi::OsStrExt;
    std::os::unix::fs::symlink(std::ffi::OsStr::from_bytes(target), path).map_err(err)
}

#[cfg(not(unix))]
fn link(_: &Path, _: &[u8]) -> Result<(), String> {
    Err("this checkout cannot restore a link".into())
}

#[cfg(unix)]
fn allow_running(file: &File) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let mut permissions = file.metadata().map_err(err)?.permissions();
    permissions.set_mode(permissions.mode() | (permissions.mode() & 0o444) >> 2);
    file.set_permissions(permissions).map_err(err)
}

#[cfg(not(unix))]
fn allow_running(_: &File) -> Result<(), String> {
    Ok(())
}

fn discard(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(err(e)),
        _ => Ok(()),
    }
}

fn save(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut file = File::create(path).map_err(err)?;
    file.write_all(bytes).map_err(err)?;
    file.sync_all().map_err(err)
}

fn hex(digest: &[u8; 32]) -> String {
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
