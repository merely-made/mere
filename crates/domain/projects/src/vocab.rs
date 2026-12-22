pub const PACK: &str = include_str!("../packs/projects.toml");
pub const NAMESPACE: &str = "https://mere.computer/ns/projects#";

pub const PROJECT_REFERENCE: &str = "https://mere.computer/ns/projects#ProjectReference";
pub const PRIVATE_DRAFT: &str = "https://mere.computer/ns/projects#PrivateDraft";
pub const RECORD: &str = "https://mere.computer/ns/projects#record";
pub const FOLLOWS: &str = "https://mere.computer/ns/projects#follows";
pub const DRAFT_OF: &str = "https://mere.computer/ns/projects#draftOf";

pub const TERMS: [&str; 5] = [PROJECT_REFERENCE, PRIVATE_DRAFT, RECORD, FOLLOWS, DRAFT_OF];

pub(crate) const RDF_JSON: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#JSON";
