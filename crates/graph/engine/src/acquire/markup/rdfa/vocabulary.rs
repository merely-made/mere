//! [Vocabulary expansion](https://www.w3.org/TR/rdfa-core/#s_vocab_expansion).

use std::collections::{HashMap, HashSet};

use oxrdf::vocab::{rdf, rdfs};
use oxrdf::{NamedNode, NamedOrBlankNode, Quad, Term};

use crate::acquire::page_claims::{Limits, PageClaimBlock, PageClaims, Syntax, text_of};

const EQUIVALENT_CLASS: NamedNode =
    NamedNode::new_const_unchecked("http://www.w3.org/2002/07/owl#equivalentClass");
const EQUIVALENT_PROPERTY: NamedNode =
    NamedNode::new_const_unchecked("http://www.w3.org/2002/07/owl#equivalentProperty");

/// What the page's RDFa also states because `vocabulary` puts other properties and types above its
/// own. The host gets the vocabularies, which the page names with `rdfa:usesVocabulary`.
///
/// Each statement has the `order` of the one it follows from. `None` stands for more than the
/// limits allow.
pub fn vocabulary_expansion(
    claims: &PageClaims,
    vocabulary: impl IntoIterator<Item = Quad>,
    limits: Limits,
) -> Option<Vec<PageClaimBlock>> {
    let blocks = claims.blocks.iter();
    let blocks: Vec<_> = blocks.filter(|b| b.syntax == Syntax::Rdfa).collect();
    let mut hierarchy = Hierarchy::default();
    for quad in vocabulary {
        hierarchy.learn(&quad);
    }
    let mut known = HashSet::new();
    for quad in blocks.iter().flat_map(|block| &block.quads) {
        hierarchy.learn(quad);
        known.insert(quad.clone());
    }
    let mut left = limits;
    let mut expanded = Vec::new();
    for block in blocks {
        let mut quads = Vec::new();
        for quad in &block.quads {
            for wider in hierarchy.above(quad, &mut left)? {
                if known.insert(wider.clone()) {
                    quads.push(wider);
                }
            }
        }
        if !quads.is_empty() {
            quads.sort_by_cached_key(ToString::to_string);
            expanded.push(PageClaimBlock {
                quads,
                ..PageClaimBlock::clone(block)
            });
        }
    }
    Some(expanded)
}

/// What is directly above a property or a type. Types without a name are left out, since their
/// labels have another meaning in the page.
#[derive(Default)]
struct Hierarchy {
    properties: HashMap<NamedNode, Vec<NamedNode>>,
    types: HashMap<NamedNode, Vec<NamedNode>>,
}

impl Hierarchy {
    fn learn(&mut self, quad: &Quad) {
        let (above, equal) = match &quad.predicate {
            p if *p == rdfs::SUB_PROPERTY_OF => (&mut self.properties, false),
            p if *p == EQUIVALENT_PROPERTY => (&mut self.properties, true),
            p if *p == rdfs::SUB_CLASS_OF => (&mut self.types, false),
            p if *p == EQUIVALENT_CLASS => (&mut self.types, true),
            _ => return,
        };
        if let (NamedOrBlankNode::NamedNode(lower), Term::NamedNode(upper)) =
            (&quad.subject, &quad.object)
        {
            above.entry(lower.clone()).or_default().push(upper.clone());
            if equal {
                above.entry(upper.clone()).or_default().push(lower.clone());
            }
        }
    }

    fn above(&self, quad: &Quad, left: &mut Limits) -> Option<Vec<Quad>> {
        let mut found = Vec::new();
        let mut seen = HashSet::from([quad.clone()]);
        let mut pending = vec![quad.clone()];
        while let Some(quad) = pending.pop() {
            let properties = self.properties.get(&quad.predicate).into_iter().flatten();
            let wider = properties.map(|property| Quad {
                predicate: property.clone(),
                ..quad.clone()
            });
            let types = match &quad.object {
                Term::NamedNode(kind) if quad.predicate == rdf::TYPE => self.types.get(kind),
                _ => None,
            };
            let types = types.into_iter().flatten().map(|kind| Quad {
                object: kind.clone().into(),
                ..quad.clone()
            });
            for next in wider.chain(types) {
                let text = text_of(&next);
                left.work = left.work.checked_sub(text)?;
                if seen.insert(next.clone()) {
                    left.statements = left.statements.checked_sub(1)?;
                    left.text = left.text.checked_sub(text)?;
                    found.push(next.clone());
                    pending.push(next);
                }
            }
        }
        Some(found)
    }
}
