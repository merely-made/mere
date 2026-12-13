// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! One-hop selection over the held index. Document endpoints and eligible
//! peer predicates are supplied by the domain, not inferred from paths.
use super::*;
use oxrdf::Triple;

#[derive(Clone, Debug)]
pub struct Selection {
    pub endpoints: HashSet<NamedOrBlankNode>,
    pub identity_predicates: HashSet<NamedNode>,
}

impl Selection {
    /// The caller applies disclosure policy separately. A row-level denial
    /// refuses the selection, never emits a statement without its metadata.
    pub fn capture(
        &self,
        index: &IndexedDataset,
        scope: Scope,
        admit: impl Fn(&Quad) -> bool,
    ) -> Result<Context, String> {
        if self.endpoints.is_empty() {
            return Err("missing document endpoints".into());
        }
        let mut rows = HashSet::new();
        let mut peers = HashSet::new();
        for id in &self.endpoints {
            let subject = index.quads_matching(View::Live, Some(id), None, None, None);
            let object =
                index.quads_matching(View::Live, None, None, Some(&Term::from(id.clone())), None);
            for row in subject.chain(object) {
                if statement(&row.subject)?.is_some() {
                    continue;
                }
                peers.insert(row.subject.clone());
                match &row.object {
                    Term::NamedNode(n) => {
                        peers.insert(n.clone().into());
                    },
                    Term::BlankNode(n) => {
                        peers.insert(n.clone().into());
                    },
                    _ => {},
                }
                rows.insert(row);
            }
        }
        for peer in peers.difference(&self.endpoints) {
            for p in &self.identity_predicates {
                rows.extend(index.quads_matching(View::Live, Some(peer), Some(p), None, None));
            }
        }
        let reifies = NamedNode::new_unchecked(RDF_REIFIES);
        let mut records = HashSet::new();
        for row in &rows {
            let triple = Term::from(Triple::new(
                row.subject.clone(),
                row.predicate.clone(),
                row.object.clone(),
            ));
            for meta in index.quads_matching(
                View::Live,
                None,
                Some(&reifies),
                Some(&triple),
                Some(&row.graph_name),
            ) {
                records.insert((meta.subject, meta.graph_name));
            }
        }
        if scope.history {
            let g = GraphName::NamedNode(NamedNode::new_unchecked(ASSERTION_HISTORY_GRAPH_IRI));
            for row in index.quads_matching(View::History, None, Some(&reifies), None, Some(&g)) {
                if let Term::Triple(t) = row.object
                    && (self.endpoints.contains(&t.subject)
                        || match &t.object {
                            Term::NamedNode(n) => self.endpoints.contains(&n.clone().into()),
                            Term::BlankNode(n) => self.endpoints.contains(&n.clone().into()),
                            _ => false,
                        })
                {
                    records.insert((row.subject, g.clone()));
                }
            }
        }
        for (id, g) in records {
            for q in index.quads_matching(View::History, Some(&id), None, None, Some(&g)) {
                if q.predicate.as_str() == crate::PROV_WAS_INVALIDATED_BY
                    && let Term::NamedNode(activity) = &q.object
                {
                    rows.extend(index.quads_matching(
                        View::History,
                        Some(&activity.clone().into()),
                        None,
                        None,
                        Some(&g),
                    ));
                }
                rows.insert(q);
            }
        }
        if !rows.iter().all(admit) {
            return Err("unauthorized context member".into());
        }
        Context::new(scope, [], rows)
    }
}
