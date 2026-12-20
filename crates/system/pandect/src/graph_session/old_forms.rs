use serde::de::DeserializeOwned;

use super::SessionError;

pub(super) fn old_form(key: &str, form: &str) -> SessionError {
    SessionError::Corrupt(format!(
        "{key} is in an old form this build does not read ({form}); it is left as it is"
    ))
}

pub(super) fn unreadable(key: &str, error: impl std::fmt::Display) -> SessionError {
    let error = error.to_string();
    match mere::model::old_form::form_in(&error) {
        Some(form) => old_form(key, form),
        None => SessionError::Corrupt(format!("{key}: {error}")),
    }
}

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
