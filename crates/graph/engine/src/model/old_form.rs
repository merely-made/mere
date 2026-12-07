// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Old forms this build refuses by name (graphshell long-runs D77, D82). A
//! decoder that meets one fails with [`refuse`]'s message; whoever knows the
//! file or record wraps it with [`form_in`] into "`{file}` is in an old form
//! this build does not read (`{form}`); it is left as it is".

/// The phrase a refusal carries ahead of the form in brackets.
pub const PHRASE: &str = "in an old form this build does not read (";

/// A predicate named by IRI text alone, as records before L7 stored it.
pub const PREDICATE_TEXT: &str = "a predicate named by IRI text alone";
/// Relations named by family and sub-kind, as engines before L7 stored them.
pub const FAMILY_NAMES: &str = "relations named by family and sub-kind";
/// An assertion record with no asserter (long-runs D85).
pub const NO_ASSERTER: &str = "an assertion with no asserter";

/// The message for a record in `form`.
pub fn message(form: &str) -> String {
    format!("{PHRASE}{form})")
}

/// The serde error for a record in `form`.
pub fn refuse<E: serde::de::Error>(form: &str) -> E {
    E::custom(message(form))
}

/// The form an error's text names, if it is an old-form refusal.
pub fn form_in(error: &str) -> Option<&str> {
    let (_, rest) = error.split_once(PHRASE)?;
    rest.split_once(')').map(|(form, _)| form)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_names_its_form_through_a_wrapping_error() {
        let error = format!("graph.json: {} at line 1 column 9", message(NO_ASSERTER));
        assert_eq!(form_in(&error), Some(NO_ASSERTER));
        assert_eq!(form_in("graph.json: expected a string"), None);
    }
}
