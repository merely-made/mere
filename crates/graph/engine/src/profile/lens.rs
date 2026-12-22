use eidetic::pack::{CanonicalError, Entail, LensBody, Pin, Presentation, to_canonical};
use serde::{Deserialize, Serialize};

use super::load::Diagnostic;
use super::owl2rl::OWL2_RL_RULE_SET;
use super::rdfs::RDFS_RULE_SET;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AdmittedAs {
    Release,
    Reviewed { signer: String },
    Local,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedPin {
    pub pin: Pin,
    pub admitted: AdmittedAs,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectionRecord {
    pub lens: Pin,
    pub pins: Vec<ResolvedPin>,
}

impl SelectionRecord {
    pub fn to_canonical(&self) -> Result<Vec<u8>, CanonicalError> {
        to_canonical(self)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct LensChoices {
    pub entail: Entail,
    pub present: Vec<Presentation>,
    pub rules: Vec<String>,
    pub shapes: Vec<String>,
}

pub(crate) fn choices(
    id: &str,
    body: &LensBody,
    diagnostics: &mut Vec<Diagnostic>,
    read_shapes: bool,
    read_rules: bool,
) -> LensChoices {
    let mut rules = body.rules.clone();
    for (on, set) in [
        (body.entail.rdfs, RDFS_RULE_SET),
        (body.entail.owl2_rl, OWL2_RL_RULE_SET),
    ] {
        if on && !rules.iter().any(|iri| iri == set) {
            rules.push(set.to_owned());
        }
    }
    for (what, pending) in [
        ("rule sets", !read_rules && !rules.is_empty()),
        ("shape sets", !read_shapes && !body.shapes.is_empty()),
    ] {
        if pending {
            diagnostics.push(Diagnostic::NotYetInterpreted {
                pack: id.to_string(),
                what: what.to_string(),
            });
        }
    }
    LensChoices {
        entail: body.entail,
        present: body.present.clone(),
        rules,
        shapes: body.shapes.clone(),
    }
}
