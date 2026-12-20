use rkyv::{Archive, Deserialize, Serialize};

pub const USER_AUTHOR: &str = "user";

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Archive,
    Serialize,
    Deserialize,
    serde::Serialize,
    serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum AuthorKind {
    Person,
    Rule,
    Script,
    Engine,
}

#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    Hash,
    Archive,
    Serialize,
    Deserialize,
    serde::Serialize,
    serde::Deserialize,
)]
pub struct Author {
    pub kind: AuthorKind,
    pub id: String,
    pub version: Option<String>,
    pub via: Option<String>,
}

impl Author {
    pub fn asserter_iri(&self) -> String {
        if self.kind == AuthorKind::Person
            && !self.id.chars().any(|c| c.is_whitespace() || c.is_control())
            && url::Url::parse(&self.id).is_ok()
        {
            return self.id.clone();
        }
        let kind = match self.kind {
            AuthorKind::Person => "person",
            AuthorKind::Rule => "rule",
            AuthorKind::Script => "script",
            AuthorKind::Engine => "engine",
        };
        let encoded: String = url::form_urlencoded::byte_serialize(self.id.as_bytes()).collect();
        format!("https://mere.computer/ns/agent#{kind}/{encoded}")
    }

    pub fn person(id: impl Into<String>) -> Self {
        Self::new(AuthorKind::Person, id, None)
    }

    pub fn user() -> Self {
        Self::person(USER_AUTHOR)
    }

    pub fn rule(id: impl Into<String>, version: impl Into<String>) -> Self {
        Self::new(AuthorKind::Rule, id, Some(version.into()))
    }

    pub fn script(id: impl Into<String>, version: impl Into<String>) -> Self {
        Self::new(AuthorKind::Script, id, Some(version.into()))
    }

    pub fn engine(id: impl Into<String>, version: impl Into<String>) -> Self {
        Self::new(AuthorKind::Engine, id, Some(version.into()))
    }

    pub fn new(kind: AuthorKind, id: impl Into<String>, version: Option<String>) -> Self {
        Self {
            kind,
            id: id.into(),
            version,
            via: None,
        }
    }

    pub fn via(mut self, application: impl Into<String>) -> Self {
        self.via = Some(application.into());
        self
    }
}

impl std::fmt::Display for Author {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let kind = match self.kind {
            AuthorKind::Person => "person",
            AuthorKind::Rule => "rule",
            AuthorKind::Script => "script",
            AuthorKind::Engine => "engine",
        };
        write!(f, "{kind} {}", self.id)?;
        if let Some(version) = &self.version {
            write!(f, " {version}")?;
        }
        if let Some(via) = &self.via {
            write!(f, " via {via}")?;
        }
        Ok(())
    }
}
