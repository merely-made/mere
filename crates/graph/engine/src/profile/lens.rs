// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! The lens (declared-lens §2, D1): what the root lens selects, settles and
//! presents, and the selection record a load returns. Scenes, the derived
//! layer and reopen carry the record (D4, D14); its canonical CBOR is
//! [`SelectionRecord::to_canonical`].

use eidetic::pack::{CanonicalError, Entail, LensBody, Pin, Presentation, to_canonical};
use serde::{Deserialize, Serialize};

use super::load::Diagnostic;
use super::rdfs::RDFS_RULE_SET;

/// How a resolved pack was admitted (D3, D20).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AdmittedAs {
    /// Signed by the release key.
    Release,
    /// Signed by a signer the install review accepted; the key in hex.
    Reviewed { signer: String },
    /// Local: unsigned, or signed by no accepted signer.
    Local,
}

/// One resolved pack.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedPin {
    pub pin: Pin,
    pub admitted: AdmittedAs,
}

/// What a load selected: the lens pin, then every resolved pin in order (the
/// core pack first, then dependencies before dependents, ties by id).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectionRecord {
    pub lens: Pin,
    pub pins: Vec<ResolvedPin>,
}

impl SelectionRecord {
    /// The record's canonical CBOR (D5), the bytes a golden fixture compares.
    ///
    /// # Errors
    ///
    /// Never for a record a load built; the codec's refusals otherwise.
    pub fn to_canonical(&self) -> Result<Vec<u8>, CanonicalError> {
        to_canonical(self)
    }
}

/// The root lens's choices the engine hands on.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct LensChoices {
    pub entail: Entail,
    pub present: Vec<Presentation>,
    /// Rule-set IRIs selected for interpretation by the root lens.
    pub rules: Vec<String>,
    /// Shape-set IRIs selected for validation by the root lens.
    pub shapes: Vec<String>,
}

/// The choices of `body`, the lens `id`, noting what is not interpreted yet.
pub(crate) fn choices(
    id: &str,
    body: &LensBody,
    diagnostics: &mut Vec<Diagnostic>,
    read_shapes: bool,
    read_rules: bool,
) -> LensChoices {
    let mut rules = body.rules.clone();
    if body.entail.rdfs && !rules.iter().any(|iri| iri == RDFS_RULE_SET) {
        rules.push(RDFS_RULE_SET.to_owned());
    }
    for (what, pending) in [
        ("rule sets", !read_rules && !rules.is_empty()),
        ("shape sets", !read_shapes && !body.shapes.is_empty()),
        ("OWL 2 RL entailment", body.entail.owl2_rl),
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
