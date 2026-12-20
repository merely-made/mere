use crate::profile::core::{self, ids};

fn namespace(iri: &str) -> &str {
    iri.rsplit_once('#').map_or("", |(ns, _)| ns)
}

fn family_namespace() -> String {
    format!("{}#", namespace(core::iri(ids::FAMILY_SEMANTIC)))
}

fn predicate_namespace() -> String {
    format!("{}#", namespace(core::iri(ids::REL_CITES)))
}

fn folded(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn kebab(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            out.push('-');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

pub fn is_iri(value: &str) -> bool {
    value.contains(':')
}

pub fn family_iri(name: &str) -> String {
    format!("{}{}", family_namespace(), name.to_ascii_lowercase())
}

pub fn predicate_iri(family: &str, sub_kind: &str) -> String {
    let semantic = core::iri(ids::FAMILY_SEMANTIC);
    let family_iri = family_iri(family);
    let dotted = (family_iri != semantic).then(|| format!("{}.", family.to_ascii_lowercase()));
    let terms = core::terms();
    if let Some(family_id) = terms.id(&family_iri) {
        let wanted = folded(sub_kind);
        let found = terms.iter().find(|(_, e)| {
            e.family_id == Some(family_id)
                && e.iri.rsplit_once('#').is_some_and(|(_, local)| {
                    let local = dotted
                        .as_deref()
                        .and_then(|d| local.strip_prefix(d))
                        .unwrap_or(local);
                    folded(local) == wanted
                })
        });
        if let Some((_, entry)) = found {
            return entry.iri.clone();
        }
    }
    format!(
        "{}{}{}",
        predicate_namespace(),
        dotted.unwrap_or_default(),
        kebab(sub_kind)
    )
}

#[cfg(test)]
#[path = "legacy_tests.rs"]
mod tests;
