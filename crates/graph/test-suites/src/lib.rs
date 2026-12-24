//! Finds the W3C test suites that Mere's tests read.
//!
//! They are in [paredros](https://github.com/merely-made/paredros), cloned beside Mere's main
//! checkout. `W3C_SUITES_DIR` names another folder with the suites in it, and
//! `MERE_DATA_SHAPES_DIR` another copy of `data-shapes`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

const PAREDROS: &str = "https://github.com/merely-made/paredros.git";

/// Suites that paredros does not have. They are in `Code/crates`.
const ELSEWHERE: [&str; 4] = [
    "json-ld-framing",
    "microdata-rdf",
    "owl-test",
    "rdfa.github.io",
];

/// The folder of a suite. A missing one is an error, so no test passes without its files.
pub fn suite(name: &str) -> PathBuf {
    let set = |variable| env::var_os(variable).filter(|value| !value.is_empty());
    let named = set("MERE_DATA_SHAPES_DIR")
        .filter(|_| name == "data-shapes")
        .map(PathBuf::from)
        .or_else(|| Some(Path::new(&set("W3C_SUITES_DIR")?).join(name)));
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .expect("this crate sits three folders below the checkout");
    locate(name, named, checkout).unwrap_or_else(|error| panic!("{error}"))
}

/// Fails unless `folder` in the suite holds the files of the upstream commit `pin`.
pub fn assert_pinned(suite: &Path, folder: &str, pin: &str) {
    check_pin(suite, folder, pin).unwrap_or_else(|error| panic!("{error}"));
}

fn locate(name: &str, named: Option<PathBuf>, checkout: &Path) -> Result<PathBuf, String> {
    let main = main_checkout(checkout);
    let paredros = main.with_file_name("paredros");
    let (folder, fix) = if let Some(folder) = named {
        let fix = "W3C_SUITES_DIR or MERE_DATA_SHAPES_DIR names it".to_owned();
        (folder, fix)
    } else if ELSEWHERE.contains(&name) {
        let code = main.ancestors().nth(2).unwrap_or(&main);
        let fix = "paredros does not have it, see Mere's conformance ledger".to_owned();
        (code.join("crates").join(name), fix)
    } else {
        let fix = if paredros.join(".git").exists() {
            format!(
                "git -C \"{}\" sparse-checkout add {name}",
                paredros.display()
            )
        } else {
            format!("git clone {PAREDROS} \"{}\"", paredros.display())
        };
        (paredros.join(name), format!("get it with: {fix}"))
    };
    if folder.is_dir() {
        return Ok(folder);
    }
    Err(format!(
        "the {name} tests are missing: there is no folder {}\n{fix}",
        folder.display()
    ))
}

/// A worktree's `.git` file names a folder inside the main checkout's `.git`.
fn main_checkout(checkout: &Path) -> PathBuf {
    let of_worktree = || {
        let pointer = fs::read_to_string(checkout.join(".git")).ok()?;
        let git_dir = checkout.join(pointer.trim().strip_prefix("gitdir: ")?);
        let worktrees = git_dir.parent()?;
        let main = worktrees.ancestors().nth(2)?;
        (worktrees.file_name()? == "worktrees").then(|| main.components().collect())
    };
    of_worktree().unwrap_or_else(|| checkout.to_path_buf())
}

/// The history of paredros does not have the upstream commit, but its `suites.toml` names it.
fn check_pin(suite: &Path, folder: &str, pin: &str) -> Result<(), String> {
    let listed = listed_commit(suite);
    if let Some(listed) = listed.as_deref().filter(|listed| *listed != pin) {
        return Err(format!("{} is at {listed}, not {pin}", suite.display()));
    }
    let compared = if listed.is_some() { "HEAD" } else { pin };
    let same = Command::new("git")
        .current_dir(suite)
        .args(["diff", "--quiet", compared, "--", folder])
        .status()
        .map_err(|error| format!("cannot run git: {error}"))?;
    let error = || format!("{folder} in {} must match {pin}", suite.display());
    same.success().then_some(()).ok_or_else(error)
}

fn listed_commit(suite: &Path) -> Option<String> {
    let suite = fs::canonicalize(suite).ok()?;
    let list = fs::read_to_string(suite.with_file_name("suites.toml")).ok()?;
    let value = |entry: &str, key: &str| {
        let mut lines = entry.lines();
        let line = lines.find_map(|line| line.strip_prefix(key)?.strip_prefix(" = \""));
        line.map(|line| line.trim_end_matches('"').to_owned())
    };
    let name = suite.file_name()?.to_str()?;
    let mut entries = list.split("[[suite]]");
    let entry = entries.find(|entry| value(entry, "path").as_deref() == Some(name))?;
    value(entry, "commit")
}

#[cfg(test)]
mod tests;
