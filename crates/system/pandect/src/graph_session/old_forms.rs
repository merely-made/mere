// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Refusals of stored files and journal entries in an old form (graphshell
//! long-runs D77, D82): each names the file or entry and the form, and
//! leaves it as it is.

use serde::de::DeserializeOwned;

use super::SessionError;

/// The refusal of `key`, stored in `form`.
pub(super) fn old_form(key: &str, form: &str) -> SessionError {
    SessionError::Corrupt(format!(
        "{key} is in an old form this build does not read ({form}); it is left as it is"
    ))
}

/// `key` did not decode: refused by name when the decoder met an old form.
pub(super) fn unreadable(key: &str, error: impl std::fmt::Display) -> SessionError {
    let error = error.to_string();
    match mere::model::old_form::form_in(&error) {
        Some(form) => old_form(key, form),
        None => SessionError::Corrupt(format!("{key}: {error}")),
    }
}

/// A journal at `prefix` did not load. The store's error does not say which
/// entry, so on an old form each entry is decoded again to name the first
/// that holds one.
pub(super) fn journal_unreadable<T: DeserializeOwned>(
    prefix: &str,
    entries: &[(String, Vec<u8>)],
    error: muniment::StoreError,
) -> SessionError {
    let text = error.to_string();
    let Some(form) = mere::model::old_form::form_in(&text) else {
        return error.into();
    };
    for (key, bytes) in entries {
        let entry = serde_json::from_slice::<serde_json::Value>(bytes)
            .ok()
            .and_then(|mut stored| stored.get_mut("entry").map(serde_json::Value::take));
        if let Some(entry) = entry
            && let Err(error) = serde_json::from_value::<T>(entry)
            && let Some(form) = mere::model::old_form::form_in(&error.to_string())
        {
            return old_form(key, form);
        }
    }
    old_form(prefix, form)
}
