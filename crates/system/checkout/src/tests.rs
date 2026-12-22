use super::*;
use catchment::MereId;
use mere_projects::{
    Change, Content, Dependency, Members, PrivateDraft, ProjectReference, Record, RelPath,
    Revision, Scope, Version,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use uuid::Uuid;

#[path = "interruption_tests.rs"]
mod interruption;

#[derive(Default)]
struct Shelf(BTreeMap<[u8; 32], Vec<u8>>);

impl Bodies for Shelf {
    fn stage(&mut self, bytes: &[u8]) -> Result<MereBlobRef, String> {
        let content = *blake3::hash(bytes).as_bytes();
        self.0.insert(content, bytes.to_vec());
        Ok(MereBlobRef {
            mere: MereId(Uuid::from_u128(1)),
            origin_device: [1; 32],
            content,
            bytes: bytes.len() as u64,
            transport: content,
            sealed_bytes: bytes.len() as u64 + 40,
        })
    }
    fn read(&mut self, body: &MereBlobRef) -> Result<Option<Vec<u8>>, String> {
        Ok(self.0.get(&body.content).cloned())
    }
}

struct Desk {
    _dir: tempfile::TempDir,
    laptop: PathBuf,
    phone: PathBuf,
    state: PathBuf,
}

fn git(at: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(at)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(["-c", "core.hooksPath=/dev/null"])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

fn put(at: &Path, path: &str, bytes: impl AsRef<[u8]>) {
    let path = at.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

fn get(at: &Path, path: &str) -> Option<Vec<u8>> {
    fs::read(at.join(path)).ok()
}

fn desk() -> Desk {
    desk_with("false")
}

fn desk_with(autocrlf: &str) -> Desk {
    let dir = tempfile::tempdir().unwrap();
    let laptop = dir.path().join("laptop");
    fs::create_dir(&laptop).unwrap();
    git(&laptop, &["init", "-q", "-b", "main"]);
    git(&laptop, &["config", "core.autocrlf", autocrlf]);
    put(&laptop, ".gitignore", "dist/\n");
    put(&laptop, "apps/notes/src/main.rs", "one\ntwo\nthree\n");
    put(&laptop, "apps/notes/src/old.rs", "a file that moves\n");
    put(&laptop, "apps/notes/src/gone.rs", "a file that goes\n");
    put(&laptop, "apps/notes/art/tile.bin", [0, 1, 2, 13, 10, 0]);
    put(&laptop, "apps/other/src/main.rs", "a neighbour\n");
    git(&laptop, &["add", "-A"]);
    git(&laptop, &["commit", "-q", "-m", "first"]);
    let phone = dir.path().join("phone");
    let clone = [
        "-c",
        "core.autocrlf=false",
        "clone",
        "-q",
        laptop.to_str().unwrap(),
        phone.to_str().unwrap(),
    ];
    git(dir.path(), &clone);
    git(&phone, &["config", "core.autocrlf", "false"]);
    let state = dir.path().join("state");
    Desk {
        _dir: dir,
        laptop,
        phone,
        state,
    }
}

fn path(text: &str) -> RelPath {
    RelPath::new(text).unwrap()
}

fn project(desk: &Desk) -> ProjectReference {
    ProjectReference {
        project: Uuid::from_u128(7),
        name: "Notes".into(),
        repository: Checkout::open(&desk.laptop).unwrap().repository().unwrap(),
        scope: Scope::new(Some(path("apps/notes")), Members::WholeRoot),
        dependencies: BTreeMap::new(),
        forked_from: None,
        follows: BTreeSet::new(),
    }
}

fn stamp() -> Stamp {
    Stamp {
        draft: Uuid::from_u128(8),
        device: "laptop".into(),
        captured_at_ms: 1,
    }
}

fn capture(
    at: &Path,
    project: &ProjectReference,
    open: Vec<OpenBuffer>,
    shelf: &mut Shelf,
) -> Captured {
    Checkout::open(at)
        .unwrap()
        .capture(project, stamp(), &BTreeMap::new(), open, shelf)
        .unwrap()
}

fn buffer(name: &str, editor: &str, opened: &str, text: &str) -> OpenBuffer {
    OpenBuffer {
        path: path(name),
        editor: editor.into(),
        opened: Some(opened.into()),
        text: text.into(),
    }
}

fn edits(at: &Path) {
    put(at, "apps/notes/src/main.rs", "one\nTWO\nthree\n");
    put(at, "apps/notes/src/new.rs", "a new source\n");
    put(at, "apps/notes/art/tile.bin", [0, 9, 13, 10, 0]);
    fs::rename(
        at.join("apps/notes/src/old.rs"),
        at.join("apps/notes/src/renamed.rs"),
    )
    .unwrap();
    fs::remove_file(at.join("apps/notes/src/gone.rs")).unwrap();
}

fn everything(review: &Review) -> BTreeMap<RelPath, Decision> {
    review
        .steps
        .keys()
        .map(|path| (path.clone(), Decision::Take))
        .collect()
}

fn git_state(at: &Path) -> (String, Vec<u8>) {
    (
        git(at, &["for-each-ref"]) + &git(at, &["rev-parse", "HEAD"]),
        get(at, ".git/index").unwrap(),
    )
}

const NONE: BTreeMap<RelPath, Version> = BTreeMap::new();

#[test]
fn capture_keeps_authored_changes_and_leaves_the_rest() {
    let desk = desk();
    edits(&desk.laptop);
    put(&desk.laptop, "apps/notes/dist/app.js", "generated");
    put(&desk.laptop, "apps/notes/.env", "SECRET=1");
    put(
        &desk.laptop,
        "apps/other/src/main.rs",
        "a neighbour's draft\n",
    );
    let before = git_state(&desk.laptop);
    let mut shelf = Shelf::default();
    let open = vec![buffer("dist/app.js", "vim", "generated", "typed")];
    let captured = capture(&desk.laptop, &project(&desk), open, &mut shelf);
    let names: Vec<&str> = captured.draft.changes.keys().map(RelPath::as_str).collect();
    assert_eq!(
        names,
        [
            "art/tile.bin",
            "src/gone.rs",
            "src/main.rs",
            "src/new.rs",
            "src/old.rs",
            "src/renamed.rs"
        ]
    );
    assert_eq!(
        captured.draft.changes[&path("src/renamed.rs")].moved_from,
        Some(path("src/old.rs"))
    );
    assert_eq!(captured.withheld["apps/notes/.env"], Withheld::PrivateName);
    assert_eq!(
        captured.withheld["apps/notes/dist/app.js"],
        Withheld::Ignored
    );
    assert!(!shelf.0.values().any(|bytes| bytes == b"SECRET=1"));
    assert_eq!(git_state(&desk.laptop), before);
}

#[test]
fn staged_saved_and_unsaved_versions_all_survive() {
    let desk = desk();
    let file = "apps/notes/src/main.rs";
    put(&desk.laptop, file, "staged\n");
    git(&desk.laptop, &["add", file]);
    put(&desk.laptop, file, "saved\n");
    let mut shelf = Shelf::default();
    let open = vec![
        buffer(
            "src/main.rs",
            "knot",
            "one\ntwo\nthree\n",
            "typed in Knot\n",
        ),
        buffer("src/main.rs", "vim", "saved\n", "typed in Vim\n"),
    ];
    let captured = capture(&desk.laptop, &project(&desk), open, &mut shelf);
    let change: &Change = &captured.draft.changes[&path("src/main.rs")];
    let mut text = |version: Version| {
        let Some(Content::File(file)) = change.version(&version) else {
            panic!("{version:?}")
        };
        String::from_utf8(shelf.read(&file.body).unwrap().unwrap()).unwrap()
    };
    assert_eq!(text(Version::Staged), "staged\n");
    assert_eq!(text(Version::Disk), "saved\n");
    assert_eq!(text(Version::Buffer("knot".into())), "typed in Knot\n");
    assert_eq!(text(Version::Buffer("vim".into())), "typed in Vim\n");

    let phone = Checkout::open(&desk.phone).unwrap();
    let review = phone
        .review(&project(&desk), &captured.draft, &NONE, &mut shelf)
        .unwrap();
    assert!(
        matches!(&review.steps[&path("src/main.rs")].standing, Standing::Choose(found) if found.len() == 2)
    );
    let choice = BTreeMap::from([(path("src/main.rs"), Version::Staged)]);
    let review = phone
        .review(&project(&desk), &captured.draft, &choice, &mut shelf)
        .unwrap();
    assert_eq!(review.steps[&path("src/main.rs")].standing, Standing::Ready);
}

#[test]
fn line_ending_conversion_is_not_an_edit_and_bytes_are_exact() {
    let desk = desk_with("true");
    let file = "apps/notes/src/main.rs";
    put(&desk.laptop, file, "one\r\ntwo\r\nthree\r\n");
    let mut shelf = Shelf::default();
    assert!(
        capture(&desk.laptop, &project(&desk), vec![], &mut shelf)
            .draft
            .changes
            .is_empty()
    );
    put(&desk.laptop, file, "one\r\n2\r\nthree\r\n");
    let draft = capture(&desk.laptop, &project(&desk), vec![], &mut shelf).draft;
    let Content::File(held) = &draft.changes[&path("src/main.rs")].disk else {
        panic!()
    };
    assert_eq!(
        shelf.read(&held.body).unwrap().unwrap(),
        b"one\r\n2\r\nthree\r\n"
    );
}

#[test]
fn a_draft_recovers_into_another_checkout_without_touching_git() {
    let desk = desk();
    let project = project(&desk);
    edits(&desk.laptop);
    let mut shelf = Shelf::default();
    let draft = capture(&desk.laptop, &project, vec![], &mut shelf).draft;
    let phone = Checkout::open(&desk.phone).unwrap();
    let before = git_state(&desk.phone);
    let review = phone.review(&project, &draft, &NONE, &mut shelf).unwrap();
    assert_eq!(review.base, BaseState::Same);
    assert!(
        review
            .steps
            .values()
            .all(|step| step.standing == Standing::Ready),
        "{review:?}"
    );
    assert_eq!(get(&desk.phone, "apps/notes/src/new.rs"), None);

    let recovery = phone
        .prepare(
            &project,
            &draft,
            &review,
            everything(&review),
            &desk.state,
            &mut shelf,
        )
        .unwrap();
    let outcome = recovery.run(&phone).unwrap();
    assert_eq!(
        (outcome.completed.len(), outcome.changed_since.len()),
        (6, 0)
    );
    for file in ["main.rs", "new.rs", "old.rs", "renamed.rs", "gone.rs"] {
        let file = format!("apps/notes/src/{file}");
        assert_eq!(get(&desk.phone, &file), get(&desk.laptop, &file), "{file}");
    }
    assert_eq!(
        get(&desk.phone, "apps/notes/art/tile.bin").unwrap(),
        [0, 9, 13, 10, 0]
    );
    assert_eq!(git_state(&desk.phone), before);
    assert_eq!(
        recovery
            .previous("apps/notes/src/gone.rs")
            .unwrap()
            .unwrap(),
        b"a file that goes\n"
    );
    let again = phone.review(&project, &draft, &NONE, &mut shelf).unwrap();
    assert!(
        again
            .steps
            .values()
            .all(|step| step.standing == Standing::AlreadyHere)
    );
}

#[test]
fn a_dirty_target_is_reconciled_and_never_replaced() {
    let desk = desk();
    let project = project(&desk);
    put(&desk.laptop, "apps/notes/src/main.rs", "ONE\ntwo\nthree\n");
    let mut shelf = Shelf::default();
    let draft = capture(&desk.laptop, &project, vec![], &mut shelf).draft;
    let file = path("src/main.rs");
    let phone = Checkout::open(&desk.phone).unwrap();
    let stale = phone.review(&project, &draft, &NONE, &mut shelf).unwrap();
    put(&desk.phone, "apps/notes/src/main.rs", "one\ntwo\nTHREE\n");
    let refusal = phone
        .prepare(
            &project,
            &draft,
            &stale,
            everything(&stale),
            &desk.state,
            &mut shelf,
        )
        .unwrap_err();
    assert!(refusal.contains("changed after this review"), "{refusal}");

    let review = phone.review(&project, &draft, &NONE, &mut shelf).unwrap();
    assert_eq!(review.steps[&file].standing, Standing::Diverged);
    let refusal = phone
        .prepare(
            &project,
            &draft,
            &review,
            everything(&review),
            &desk.state,
            &mut shelf,
        )
        .unwrap_err();
    assert!(refusal.contains("reconcile"), "{refusal}");
    let (merged, clean) = phone.reconcile(&review, &draft, &file, &mut shelf).unwrap();
    assert_eq!(
        (merged.as_slice(), clean),
        (b"ONE\ntwo\nTHREE\n".as_slice(), true)
    );
    let agreed = BTreeMap::from([(file, Decision::Reconciled(merged))]);
    let recovery = phone
        .prepare(&project, &draft, &review, agreed, &desk.state, &mut shelf)
        .unwrap();
    recovery.run(&phone).unwrap();
    assert_eq!(
        get(&desk.phone, "apps/notes/src/main.rs").unwrap(),
        b"ONE\ntwo\nTHREE\n"
    );
    assert_eq!(
        recovery
            .previous("apps/notes/src/main.rs")
            .unwrap()
            .unwrap(),
        b"one\ntwo\nTHREE\n"
    );
}

#[test]
fn moved_and_missing_bases_other_projects_and_missing_bodies_are_visible() {
    let desk = desk();
    let project = project(&desk);
    put(&desk.phone, "apps/notes/src/gone.rs", "changed upstream\n");
    git(&desk.phone, &["commit", "-qam", "ahead"]);
    edits(&desk.laptop);
    let mut shelf = Shelf::default();
    let draft = capture(&desk.laptop, &project, vec![], &mut shelf).draft;
    let phone = Checkout::open(&desk.phone).unwrap();
    let review = phone.review(&project, &draft, &NONE, &mut shelf).unwrap();
    assert!(matches!(review.base, BaseState::Moved { head: Some(_) }));
    assert_eq!(
        review.steps[&path("src/gone.rs")].standing,
        Standing::Diverged
    );

    git(
        &desk.laptop,
        &["commit", "-q", "--allow-empty", "-m", "unpushed"],
    );
    let later = capture(&desk.laptop, &project, vec![], &mut shelf).draft;
    let commit = later.base.as_ref().unwrap().commit.clone();
    let review = phone.review(&project, &later, &NONE, &mut shelf).unwrap();
    assert_eq!(review.base, BaseState::Missing { commit });

    let Content::File(new) = &draft.changes[&path("src/new.rs")].disk else {
        panic!()
    };
    shelf.0.remove(&new.body.content);
    let review = phone.review(&project, &draft, &NONE, &mut shelf).unwrap();
    assert_eq!(
        review.steps[&path("src/new.rs")].standing,
        Standing::BodyUnavailable
    );
    let only = BTreeMap::from([(path("src/new.rs"), Decision::Take)]);
    assert!(
        phone
            .prepare(&project, &draft, &review, only, &desk.state, &mut shelf)
            .is_err()
    );

    let mut neighbour = project.clone();
    neighbour.project = Uuid::from_u128(70);
    neighbour.scope.root = Some(path("apps/other"));
    assert!(
        phone
            .review(&neighbour, &draft, &NONE, &mut shelf)
            .unwrap_err()
            .contains("another project")
    );

    let stranger = desk_with("false");
    git(
        &stranger.laptop,
        &["commit", "-q", "--amend", "-m", "another history"],
    );
    let elsewhere = Checkout::open(&stranger.laptop).unwrap();
    assert!(
        elsewhere
            .review(&project, &draft, &NONE, &mut shelf)
            .unwrap_err()
            .contains("another repository")
    );
}

#[test]
fn a_path_through_a_link_or_another_spelling_is_blocked() {
    let desk = desk();
    let project = project(&desk);
    put(&desk.laptop, "apps/notes/docs/Guide.md", "a guide\n");
    let mut shelf = Shelf::default();
    let draft = capture(&desk.laptop, &project, vec![], &mut shelf).draft;
    let phone = Checkout::open(&desk.phone).unwrap();
    let standing = |shelf: &mut Shelf| {
        phone.review(&project, &draft, &NONE, shelf).unwrap().steps[&path("docs/Guide.md")]
            .standing
            .clone()
    };
    put(&desk.phone, "apps/notes/docs/guide.md", "another guide\n");
    assert!(!matches!(standing(&mut shelf), Standing::Ready));
    fs::remove_dir_all(desk.phone.join("apps/notes/docs")).unwrap();
    put(&desk.phone, "apps/notes/docs", "a file");
    assert!(matches!(standing(&mut shelf), Standing::Blocked(_)));
    fs::remove_file(desk.phone.join("apps/notes/docs")).unwrap();
    let outside = desk.state.join("outside");
    fs::create_dir_all(&outside).unwrap();
    if link_folder(&outside, &desk.phone.join("apps/notes/docs")) {
        assert!(matches!(standing(&mut shelf), Standing::Blocked(_)));
    }
}

#[cfg(unix)]
fn link_folder(to: &Path, at: &Path) -> bool {
    std::os::unix::fs::symlink(to, at).is_ok()
}

#[cfg(windows)]
fn link_folder(to: &Path, at: &Path) -> bool {
    Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(at)
        .arg(to)
        .output()
        .unwrap()
        .status
        .success()
}

#[test]
fn an_unborn_project_and_a_pinned_dependency_are_reported() {
    let desk = desk();
    let fresh = desk.state.join("fresh");
    fs::create_dir_all(&fresh).unwrap();
    git(&fresh, &["init", "-q"]);
    put(&fresh, "main.rs", "first\n");
    let mut shelf = Shelf::default();
    let take = shelf.stage(b"an older take").unwrap();
    let pinned = |body: MereBlobRef| Dependency {
        source: "music".into(),
        item: "take-3".into(),
        version: "2".into(),
        role: "theme".into(),
        body: Some(body),
    };
    let mut lost = take.clone();
    lost.content = [9; 32];
    let mut project = project(&desk);
    project.repository = None;
    project.scope = Scope::new(None, Members::WholeRoot);
    project.dependencies =
        BTreeMap::from([("held".into(), pinned(take)), ("lost".into(), pinned(lost))]);
    let draft = capture(&fresh, &project, vec![], &mut shelf).draft;
    assert_eq!((draft.base.clone(), draft.changes.len()), (None, 1));
    let review = Checkout::open(&fresh)
        .unwrap()
        .review(&project, &draft, &NONE, &mut shelf)
        .unwrap();
    assert_eq!(review.base, BaseState::Unbased);
    assert_eq!(
        review.dependencies,
        BTreeMap::from([("held".into(), true), ("lost".into(), false)])
    );
}

#[test]
fn an_unreadable_file_keeps_its_earlier_change_and_is_no_deletion() {
    let desk = desk();
    let project = project(&desk);
    put(&desk.laptop, "apps/notes/src/main.rs", "kept\n");
    let mut shelf = Shelf::default();
    let first = capture(&desk.laptop, &project, vec![], &mut shelf).draft;
    let held = lock(&desk.laptop.join("apps/notes/src/main.rs"));
    if held.is_none() {
        return;
    }
    let follows: BTreeMap<Revision, PrivateDraft> =
        BTreeMap::from([(first.revision().unwrap(), first.clone())]);
    let laptop = Checkout::open(&desk.laptop).unwrap();
    let second = laptop
        .capture(&project, stamp(), &follows, vec![], &mut shelf)
        .unwrap()
        .draft;
    assert!(second.unread.contains_key("src/main.rs"));
    assert_eq!(second.changes, first.changes);
}

#[cfg(windows)]
fn lock(path: &Path) -> Option<fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(path)
        .ok()
}

#[cfg(unix)]
fn lock(path: &Path) -> Option<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0)).unwrap();
    fs::read(path).is_err().then_some(())
}
