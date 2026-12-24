use super::*;

struct Folders(PathBuf);

impl Folders {
    fn new(name: &str) -> Self {
        let root = env::temp_dir().join(format!("mere-test-suites-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let folders = Self(root);
        let git_dir = folders.add("repos/mere/.git/worktrees/lane");
        let pointer = folders.add("worktrees/lane").join(".git");
        fs::write(pointer, format!("gitdir: {}\n", git_dir.display())).unwrap();
        folders
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.0.join(relative).components().collect()
    }

    fn add(&self, relative: &str) -> PathBuf {
        let folder = self.path(relative);
        fs::create_dir_all(&folder).unwrap();
        folder
    }
}

impl Drop for Folders {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn git(folder: &Path, arguments: &[&str]) -> String {
    let identity = ["-c", "user.name=test", "-c", "user.email=test@localhost"];
    let output = Command::new("git")
        .current_dir(folder)
        .args(identity)
        .args(arguments)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

#[test]
fn the_main_checkout_and_a_worktree_share_one_copy() {
    let folders = Folders::new("shared");
    let suite = folders.add("repos/paredros/rdf-tests");
    let owl = folders.add("crates/owl-test");
    for checkout in ["repos/mere", "worktrees/lane"].map(|checkout| folders.path(checkout)) {
        assert_eq!(locate("rdf-tests", None, &checkout), Ok(suite.clone()));
        assert_eq!(locate("owl-test", None, &checkout), Ok(owl.clone()));
    }
}

#[test]
fn a_missing_suite_is_an_error_with_the_command_that_gets_it() {
    let folders = Folders::new("missing");
    folders.add("crates/rdf-tests");
    let missing = || locate("rdf-tests", None, &folders.path("worktrees/lane")).unwrap_err();
    assert!(
        missing().contains(&format!("git clone {PAREDROS}")),
        "{}",
        missing()
    );
    folders.add("repos/paredros/.git");
    assert!(
        missing().contains("sparse-checkout add rdf-tests"),
        "{}",
        missing()
    );
}

#[test]
fn a_named_folder_wins_and_must_exist() {
    let folders = Folders::new("named");
    folders.add("repos/paredros/rdf-tests");
    let named = folders.add("elsewhere/rdf-tests");
    let checkout = folders.path("repos/mere");
    assert_eq!(
        locate("rdf-tests", Some(named.clone()), &checkout),
        Ok(named)
    );
    let absent = folders.path("elsewhere/rdf-canon");
    let error = locate("rdf-canon", Some(absent), &checkout).unwrap_err();
    assert!(error.contains("W3C_SUITES_DIR"), "{error}");
}

#[test]
fn a_suite_matches_its_commit_in_a_clone_and_in_paredros() {
    let folders = Folders::new("pinned");
    let suite = folders.add("repos/paredros/rdf-tests");
    let paredros = folders.path("repos/paredros");
    let test = folders.add("repos/paredros/rdf-tests/rdf").join("test.nt");
    fs::write(&test, "one\n").unwrap();
    git(&paredros, &["init", "-q"]);
    git(&paredros, &["add", "."]);
    git(&paredros, &["commit", "-q", "-m", "suite"]);
    let commit = git(&paredros, &["rev-parse", "HEAD"]);
    assert_eq!(
        check_pin(&suite, "rdf", &commit),
        Ok(()),
        "a clone of the suite"
    );

    let upstream = "3cbb83bd6d325bcddb1e2496037adb770a9cd769";
    let list = format!(
        "[[suite]]\npath = \"rdf-canon\"\ncommit = \"5ffaaa13\"\n\n\
         [[suite]]\npath = \"rdf-tests\"\ncommit = \"{upstream}\"\n"
    );
    fs::write(paredros.join("suites.toml"), list).unwrap();
    assert_eq!(check_pin(&suite, "rdf", upstream), Ok(()), "paredros");
    let error = check_pin(&suite, "rdf", &commit).unwrap_err();
    assert!(error.contains(upstream), "{error}");

    fs::write(&test, "two\n").unwrap();
    let error = check_pin(&suite, "rdf", upstream).unwrap_err();
    assert!(error.contains("must match"), "{error}");
}
