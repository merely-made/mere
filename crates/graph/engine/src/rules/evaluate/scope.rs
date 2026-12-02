// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use oxrdf::GraphName;

use super::ValidatedRuleSet;
use crate::dataset::DerivedKey;

/// Explicit input graphs for one materialization. Conclusions are written
/// to the target graph. Premises keep their asserted graph names.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RuleGraphScope {
    pub target: GraphName,
    pub schema: Vec<GraphName>,
}

impl RuleGraphScope {
    /// Identify the rules and graph selection at this journal cursor.
    #[must_use]
    pub fn key(&self, rules: &ValidatedRuleSet, cursor: muniment::journal::Seq) -> DerivedKey {
        let source_digest = rules.digest().0;
        if self.target == GraphName::DefaultGraph
            && self.schema.iter().all(|name| name == &self.target)
        {
            return DerivedKey {
                rule_digest: source_digest,
                cursor,
            };
        }
        let target = self.target.to_string();
        let mut schema: Vec<_> = self
            .schema
            .iter()
            .filter(|graph| **graph != self.target)
            .map(ToString::to_string)
            .collect();
        schema.sort_unstable();
        schema.dedup();
        let mut bytes = b"mere:rule-graph-scope:v1\0".to_vec();
        bytes.extend_from_slice(&source_digest.to_multihash_bytes());
        for name in std::iter::once(&target).chain(&schema) {
            bytes.extend_from_slice(&(name.len() as u64).to_be_bytes());
            bytes.extend_from_slice(name.as_bytes());
        }
        DerivedKey {
            rule_digest: eidetic::schema::Hash::of(&bytes),
            cursor,
        }
    }
}
