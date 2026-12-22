use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fmt;

const RESERVED: [&str; 4] = ["con", "prn", "aux", "nul"];

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct RelPath(String);

impl RelPath {
    pub fn new(path: impl Into<String>) -> Result<Self, String> {
        let path = path.into();
        if path.len() > 4096 || !path.split('/').all(portable) {
            return Err(format!("not a portable relative path: {path:?}"));
        }
        Ok(Self(path))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn within(&self, prefix: &RelPath) -> bool {
        self.0
            .strip_prefix(&prefix.0)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    }

    pub fn name(&self) -> &str {
        self.0.rsplit('/').next().unwrap_or(&self.0)
    }

    pub fn folded(&self) -> String {
        self.0.to_lowercase()
    }
}

fn portable(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or(part).to_ascii_lowercase();
    let device = RESERVED.contains(&stem.as_str())
        || (stem.len() == 4
            && (stem.starts_with("com") || stem.starts_with("lpt"))
            && stem.ends_with(|c: char| ('1'..='9').contains(&c)));
    !matches!(part, "" | "." | "..")
        && !part.eq_ignore_ascii_case(".git")
        && !part.to_ascii_lowercase().starts_with("git~")
        && !part.ends_with(['.', ' '])
        && !part.contains(['\\', ':', '*', '?', '"', '<', '>', '|'])
        && !part.chars().any(char::is_control)
        && !device
}

impl TryFrom<String> for RelPath {
    type Error = String;
    fn try_from(path: String) -> Result<Self, String> {
        Self::new(path)
    }
}

impl From<RelPath> for String {
    fn from(path: RelPath) -> Self {
        path.0
    }
}

impl fmt::Display for RelPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Members {
    WholeRoot,
    Listed(BTreeSet<RelPath>),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scope {
    pub root: Option<RelPath>,
    pub members: Members,
    pub exclude: BTreeSet<RelPath>,
    pub private_names: BTreeSet<String>,
}

impl Scope {
    pub fn new(root: Option<RelPath>, members: Members) -> Self {
        Self {
            root,
            members,
            exclude: BTreeSet::new(),
            private_names: [
                ".env",
                ".env.*",
                "*.pem",
                "*.key",
                "*.pfx",
                "id_rsa",
                "id_ed25519",
            ]
            .map(str::to_owned)
            .into(),
        }
    }

    pub fn membership(&self, path: &RelPath) -> Membership {
        let listed = match &self.members {
            Members::WholeRoot => true,
            Members::Listed(members) => members.iter().any(|member| path.within(member)),
        };
        if !listed || self.exclude.iter().any(|prefix| path.within(prefix)) {
            return Membership::Outside;
        }
        let named = matches!(&self.members, Members::Listed(members) if members.contains(path));
        let private = path.as_str().split('/').any(|part| {
            self.private_names
                .iter()
                .any(|name| matches_name(name, part))
        });
        if private && !named {
            Membership::Private
        } else {
            Membership::Member
        }
    }

    pub fn in_repository(&self, path: &RelPath) -> String {
        match &self.root {
            Some(root) => format!("{root}/{path}"),
            None => path.to_string(),
        }
    }

    pub(crate) fn validate(&self) -> Result<(), String> {
        if matches!(&self.members, Members::Listed(members) if members.is_empty()) {
            return Err("a project scope lists no files".into());
        }
        if self
            .private_names
            .iter()
            .any(|name| name.is_empty() || name.contains('/') || name.matches('*').count() > 1)
        {
            return Err("a private name is one path part with at most one *".into());
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Membership {
    Member,
    Private,
    Outside,
}

fn matches_name(pattern: &str, name: &str) -> bool {
    let (pattern, name) = (pattern.to_lowercase(), name.to_lowercase());
    match pattern.split_once('*') {
        None => pattern == name,
        Some((head, tail)) => {
            name.len() >= head.len() + tail.len() && name.starts_with(head) && name.ends_with(tail)
        },
    }
}
