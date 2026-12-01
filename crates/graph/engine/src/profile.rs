// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! The profile stage, "load a semantic profile" (declared-lens plan §4): the
//! pack loader over `eidetic::pack`, the embedded core pack, and the standard
//! vocabulary alignment. Placement reads the core pack's stratum axis
//! (`model::predicate_registry`), with a mere's declarations layered after it.

/// The core pack, embedded, and its generated id constants.
pub mod core;
/// Term interning, axis rows and the core defaults.
pub mod intern;
/// The root lens's choices and the selection record.
pub mod lens;
/// The entry point: [`load::load`].
pub mod load;
/// A mere's predicate declarations as a local pack (D24).
pub mod local;
/// Strict decoding and declare-and-verify.
pub mod pack;
/// The first-party RDFS rule set selected by a lens.
pub mod rdfs;
/// Requirements to pins.
pub mod resolve;
/// Standard-vocabulary alignment for Mere's recognized relations: the 3-category
/// (exact / approximate / Mere-only) mapping projected as `owl:equivalentProperty`
/// / `rdfs:subPropertyOf` quads.
pub mod vocab;

#[cfg(feature = "query")]
pub use load::{
    ActiveRuleSet, RuleShapeSelection, load_local_rule_shape_lens, load_local_rule_shape_selection,
    load_rule_shape_selection,
};

#[cfg(test)]
pub(crate) mod tests;
