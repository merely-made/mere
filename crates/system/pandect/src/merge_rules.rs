use mere::model::legacy::{LEGACY_CONTENT_ORIGINS, LegacyContentOrigin};
use mere::model::predicate_declarations::{
    PREDICATE_DECLARATIONS_FACET, merge_predicate_declarations,
};
use mere::model::resource_rules::{merge_classification_variants, merge_resource_properties};
use mere::model::{
    ClassificationVariant, NodeProperty, PersistedResourceRecord, RESOURCE_CLASSIFICATIONS,
    RESOURCE_PROPERTIES,
};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub enum FacetMerge {
    Merged(Value),
    Conflict,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleError(pub String);

impl std::fmt::Display for RuleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RuleError {}

fn rule_error(error: impl std::fmt::Display) -> RuleError {
    RuleError(error.to_string())
}

pub fn resource_facet_has_rule(facet: &str) -> bool {
    facet == PREDICATE_DECLARATIONS_FACET
        || facet == RESOURCE_CLASSIFICATIONS
        || facet == RESOURCE_PROPERTIES
        || facet == LEGACY_CONTENT_ORIGINS
}

pub fn merge_resource_facet(
    canonical_iri: &str,
    facet: &str,
    old: &Value,
    new: &Value,
) -> Result<FacetMerge, RuleError> {
    let merged = if facet == PREDICATE_DECLARATIONS_FACET {
        serde_json::to_value(
            merge_predicate_declarations(canonical_iri, old, new).map_err(rule_error)?,
        )
    } else if facet == RESOURCE_CLASSIFICATIONS {
        let old: Vec<ClassificationVariant> =
            serde_json::from_value(old.clone()).map_err(rule_error)?;
        let new: Vec<ClassificationVariant> =
            serde_json::from_value(new.clone()).map_err(rule_error)?;
        serde_json::to_value(merge_classification_variants(&old, &new).map_err(rule_error)?)
    } else if facet == RESOURCE_PROPERTIES {
        let old: Vec<NodeProperty> = serde_json::from_value(old.clone()).map_err(rule_error)?;
        let new: Vec<NodeProperty> = serde_json::from_value(new.clone()).map_err(rule_error)?;
        serde_json::to_value(merge_resource_properties(&old, &new).map_err(rule_error)?)
    } else if facet == LEGACY_CONTENT_ORIGINS {
        let mut notes: Vec<LegacyContentOrigin> =
            serde_json::from_value(old.clone()).map_err(rule_error)?;
        let incoming: Vec<LegacyContentOrigin> =
            serde_json::from_value(new.clone()).map_err(rule_error)?;
        for note in incoming {
            if !notes.contains(&note) {
                notes.push(note);
            }
        }
        notes.sort_by_cached_key(|note| serde_json::to_string(note).expect("origin encodes"));
        serde_json::to_value(&notes)
    } else if old != new {
        return Ok(FacetMerge::Conflict);
    } else {
        return Ok(FacetMerge::Merged(old.clone()));
    };
    merged.map(FacetMerge::Merged).map_err(rule_error)
}

pub fn layer_resource_record(
    target: &mut PersistedResourceRecord,
    incoming: &PersistedResourceRecord,
) -> Result<(), RuleError> {
    for facet in &incoming.facets {
        let Some(existing) = target
            .facets
            .iter_mut()
            .find(|existing| existing.facet == facet.facet)
        else {
            target.facets.push(facet.clone());
            continue;
        };
        let old: Value = serde_json::from_str(&existing.value_json).map_err(rule_error)?;
        let new: Value = serde_json::from_str(&facet.value_json).map_err(rule_error)?;
        match merge_resource_facet(&target.canonical_iri, &facet.facet, &old, &new)? {
            FacetMerge::Merged(_) if !resource_facet_has_rule(&facet.facet) => {},
            FacetMerge::Merged(value) => {
                existing.value_json = serde_json::to_string(&value).map_err(rule_error)?;
            },
            FacetMerge::Conflict => {
                return Err(RuleError(format!(
                    "resource {} has conflicting facet {:?}; precise variant merge is required",
                    periplus::resource_id_from_canonical_iri(&target.canonical_iri),
                    facet.facet
                )));
            },
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_facet_without_a_rule_merges_only_when_both_sides_agree() {
        let iri = "https://shared.test/page";
        let a = serde_json::json!({"status": "accepted"});
        let b = serde_json::json!({"status": "rejected"});
        assert_eq!(
            merge_resource_facet(iri, "test.review", &a, &b).unwrap(),
            FacetMerge::Conflict
        );
        assert_eq!(
            merge_resource_facet(iri, "test.review", &a, &a).unwrap(),
            FacetMerge::Merged(a.clone())
        );
        assert!(!resource_facet_has_rule("test.review"));
        assert!(resource_facet_has_rule(RESOURCE_PROPERTIES));
    }
}
