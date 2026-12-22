use mere_projects::{GitBase, Mode, ObjectFormat, Repository, Scope};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const INHERITED: [&str; 7] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_PREFIX",
    "GIT_NAMESPACE",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub mode: Mode,
    pub blob: String,
}

#[derive(Default)]
pub(crate) struct Index {
    pub entries: BTreeMap<String, Entry>,
    pub unmerged: BTreeSet<String>,
    pub submodules: BTreeSet<String>,
    pub unwatched: BTreeSet<String>,
}

#[derive(Clone, Debug)]
pub struct Checkout {
    root: PathBuf,
    format: ObjectFormat,
    pub(crate) file_modes: bool,
}

impl Checkout {
    pub fn open(path: &Path) -> Result<Self, String> {
        let mut checkout = Self {
            root: path.to_owned(),
            format: ObjectFormat::Sha1,
            file_modes: true,
        };
        let top = checkout.text(&["rev-parse", "--show-toplevel"])?;
        checkout.root = Path::new(&top)
            .canonicalize()
            .map_err(|e| format!("{top}: {e}"))?;
        checkout.format = match checkout
            .text(&["rev-parse", "--show-object-format"])?
            .as_str()
        {
            "sha1" => ObjectFormat::Sha1,
            "sha256" => ObjectFormat::Sha256,
            other => return Err(format!("unknown Git object format {other}")),
        };
        let modes = [
            "config",
            "--type=bool",
            "--default=true",
            "--get",
            "core.fileMode",
        ];
        checkout.file_modes = checkout.text(&modes)? == "true";
        Ok(checkout)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn head(&self) -> Result<Option<String>, String> {
        let out = self.run(&["rev-parse", "--verify", "--quiet", "HEAD^{commit}"], None)?;
        Ok(out.status.success().then(|| line(&out.stdout)))
    }

    pub fn repository(&self) -> Result<Option<Repository>, String> {
        if self.head()?.is_none() {
            return Ok(None);
        }
        if self.text(&["rev-parse", "--is-shallow-repository"])? == "true" {
            return Err(
                "a shallow clone does not hold the commits that name its repository".into(),
            );
        }
        let roots = self.text(&["rev-list", "--max-parents=0", "HEAD"])?;
        Ok(Some(Repository {
            format: self.format,
            roots: roots.lines().map(str::to_owned).collect(),
        }))
    }

    pub fn base(&self, scope: &Scope) -> Result<Option<GitBase>, String> {
        let (Some(commit), Some(repository)) = (self.head()?, self.repository()?) else {
            return Ok(None);
        };
        let tree = match &scope.root {
            Some(root) => format!("{commit}:{root}"),
            None => format!("{commit}^{{tree}}"),
        };
        let out = self.run(&["rev-parse", "--verify", "--quiet", &tree], None)?;
        Ok(Some(GitBase {
            repository,
            commit,
            subtree: out.status.success().then(|| line(&out.stdout)),
        }))
    }

    pub fn holds_commit(&self, commit: &str) -> Result<bool, String> {
        let out = self.run(&["cat-file", "-e", &format!("{commit}^{{commit}}")], None)?;
        Ok(out.status.success())
    }

    pub(crate) fn tree(
        &self,
        commit: &str,
        under: Option<&str>,
    ) -> Result<BTreeMap<String, Entry>, String> {
        let mut entries = BTreeMap::new();
        for row in self.listed(&["ls-tree", "-r", "-z", "--full-tree", commit], under)? {
            let (meta, path) = row.split_once('\t').ok_or("unreadable ls-tree row")?;
            let mut meta = meta.split(' ');
            if let (Some(mode), _, Some(blob)) =
                (meta.next().and_then(mode), meta.next(), meta.next())
            {
                entries.insert(
                    path.to_owned(),
                    Entry {
                        mode,
                        blob: blob.to_owned(),
                    },
                );
            }
        }
        Ok(entries)
    }

    pub(crate) fn index(&self, under: Option<&str>) -> Result<Index, String> {
        let mut index = Index::default();
        for row in self.listed(&["ls-files", "-s", "-z"], under)? {
            let (meta, path) = row.split_once('\t').ok_or("unreadable index row")?;
            let meta: Vec<&str> = meta.split(' ').collect();
            let [bits, blob, stage] = meta.as_slice() else {
                return Err("unreadable index row".into());
            };
            match mode(bits) {
                _ if *stage != "0" => {
                    index.unmerged.insert(path.to_owned());
                },
                Some(mode) => {
                    index.entries.insert(
                        path.to_owned(),
                        Entry {
                            mode,
                            blob: (*blob).to_owned(),
                        },
                    );
                },
                None => {
                    index.submodules.insert(path.to_owned());
                },
            }
        }
        for row in self.listed(&["ls-files", "-v", "-z"], under)? {
            if let Some((tag, path)) = row.split_once(' ')
                && (tag == "S" || tag.chars().all(|c| c.is_ascii_lowercase()))
            {
                index.unwatched.insert(path.to_owned());
            }
        }
        Ok(index)
    }

    pub(crate) fn edited(&self, under: Option<&str>) -> Result<Vec<String>, String> {
        self.listed(
            &["diff-files", "--name-only", "-z", "--ignore-submodules"],
            under,
        )
    }

    pub(crate) fn untracked(&self, under: Option<&str>) -> Result<Vec<String>, String> {
        self.listed(&["ls-files", "-o", "--exclude-standard", "-z"], under)
    }

    pub(crate) fn ignored(&self, path: &str) -> Result<bool, String> {
        let named = [path.as_bytes(), b"\0"].concat();
        let out = self.run(&["check-ignore", "-q", "-z", "--stdin"], Some(&named))?;
        match out.status.code() {
            Some(0) => Ok(true),
            Some(1) => Ok(false),
            _ => Err(failure("check-ignore", &out)),
        }
    }

    pub(crate) fn blob(&self, id: &str) -> Result<Vec<u8>, String> {
        let out = self.run(&["cat-file", "blob", id], None)?;
        if !out.status.success() {
            return Err(failure("cat-file", &out));
        }
        Ok(out.stdout)
    }

    pub(crate) fn blob_id(&self, path: &str, mode: Mode, bytes: &[u8]) -> Result<String, String> {
        let named = format!("--path={path}");
        let how = if mode == Mode::Symlink {
            "--no-filters"
        } else {
            &named
        };
        let out = self.run(&["hash-object", "--stdin", how], Some(bytes))?;
        if !out.status.success() {
            return Err(failure("hash-object", &out));
        }
        Ok(line(&out.stdout))
    }

    pub(crate) fn merge(
        &self,
        ours: &[u8],
        base: &[u8],
        theirs: &[u8],
    ) -> Result<(Vec<u8>, bool), String> {
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let mut args = vec![
            "merge-file",
            "-p",
            "--diff3",
            "-L",
            "this checkout",
            "-L",
            "base",
            "-L",
            "private draft",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();
        for (name, bytes) in [("ours", ours), ("base", base), ("theirs", theirs)] {
            let path = dir.path().join(name);
            std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
            args.push(
                path.to_str()
                    .ok_or("the temporary folder is not UTF-8")?
                    .to_owned(),
            );
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let out = self.run(&args, None)?;
        match out.status.code() {
            Some(0) => Ok((out.stdout, true)),
            Some(1..=127) => Ok((out.stdout, false)),
            _ => Err(failure("merge-file", &out)),
        }
    }

    fn listed(&self, args: &[&str], under: Option<&str>) -> Result<Vec<String>, String> {
        let mut args = args.to_vec();
        if let Some(under) = under {
            args.extend(["--", under]);
        }
        let out = self.run(&args, None)?;
        if !out.status.success() {
            return Err(failure(args[0], &out));
        }
        Ok(out
            .stdout
            .split(|byte| *byte == 0)
            .filter(|row| !row.is_empty())
            .map(|row| String::from_utf8_lossy(row).into_owned())
            .collect())
    }

    fn text(&self, args: &[&str]) -> Result<String, String> {
        let out = self.run(args, None)?;
        if !out.status.success() {
            return Err(failure(args[0], &out));
        }
        Ok(line(&out.stdout))
    }

    fn run(&self, args: &[&str], input: Option<&[u8]>) -> Result<Output, String> {
        let mut command = Command::new("git");
        command
            .arg("-C")
            .arg(plain(&self.root))
            .args((args[0] != "check-ignore").then_some("--literal-pathspecs"))
            .args(["-c", "core.fsmonitor=false", "-c", "core.quotePath=false"])
            .args(args)
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("LC_ALL", "C")
            .stdin(if input.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for name in INHERITED {
            command.env_remove(name);
        }
        let mut child = command
            .spawn()
            .map_err(|e| format!("git did not start: {e}"))?;
        std::thread::scope(|scope| {
            if let (Some(bytes), Some(mut pipe)) = (input, child.stdin.take()) {
                scope.spawn(move || pipe.write_all(bytes));
            }
            child.wait_with_output().map_err(|e| e.to_string())
        })
    }
}

fn plain(path: &Path) -> PathBuf {
    match path.to_str().and_then(|text| text.strip_prefix(r"\\?\")) {
        Some(rest) if !rest.starts_with("UNC") => PathBuf::from(rest),
        _ => path.to_owned(),
    }
}

fn mode(bits: &str) -> Option<Mode> {
    match bits {
        "100644" | "100664" => Some(Mode::Regular),
        "100755" => Some(Mode::Executable),
        "120000" => Some(Mode::Symlink),
        _ => None,
    }
}

fn line(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim_end().to_owned()
}

fn failure(what: &str, out: &Output) -> String {
    format!("git {what} failed: {}", line(&out.stderr))
}
