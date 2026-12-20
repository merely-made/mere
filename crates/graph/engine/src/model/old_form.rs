pub const PHRASE: &str = "in an old form this build does not read (";

pub const PREDICATE_TEXT: &str = "a predicate named by IRI text alone";
pub const FAMILY_NAMES: &str = "relations named by family and sub-kind";
pub const NO_ASSERTER: &str = "an assertion with no asserter";

pub fn message(form: &str) -> String {
    format!("{PHRASE}{form})")
}

pub fn refuse<E: serde::de::Error>(form: &str) -> E {
    E::custom(message(form))
}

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
