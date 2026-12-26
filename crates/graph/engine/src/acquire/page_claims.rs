use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use oxrdf::{BlankNode, GraphName, Literal, NamedNode, NamedOrBlankNode, Quad, Term};

pub mod kept;
pub use kept::{KEPT_PAGE_CLAIMS_FACET, KeptPageClaims};

use crate::ContextCache;
use crate::dataset::View;
use crate::formats::canon::{CanonOptions, canonicalize_quads};
use crate::formats::parse::{JsonLdOptions, parse_jsonld};

pub const MAX_JSON_LD_BLOCK_BYTES: usize = 64 * 1024;
/// What a term that a context defines takes from [`Limits::work`].
const TERM: usize = 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageClaims {
    pub blocks: Vec<PageClaimBlock>,
    pub diagnostics: Vec<PageClaimDiagnostic>,
}

impl PageClaims {
    pub fn extend(&mut self, more: Self) {
        self.blocks.extend(more.blocks);
        self.diagnostics.extend(more.diagnostics);
    }
}

/// How much a page may state in one syntax. A page that states more gets an error, and none of its
/// statements in that syntax.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub statements: usize,
    /// The bytes of the terms in the statements.
    pub text: usize,
    /// The bytes to go through besides, for example to resolve addresses. A small page can ask for
    /// much of that without stating anything. A term that a JSON-LD context defines counts as 1 KB.
    pub work: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            statements: 200_000,
            text: 64 * 1024 * 1024,
            work: 256 * 1024 * 1024,
        }
    }
}

impl Limits {
    pub(super) fn exceeded(&self) -> String {
        format!(
            "The page states more than {} statements or {} bytes, or takes too long to read.",
            self.statements, self.text
        )
    }
}

/// The bytes of a statement's terms.
pub(super) fn text_of(quad: &Quad) -> usize {
    let subject = match &quad.subject {
        NamedOrBlankNode::NamedNode(node) => node.as_str(),
        NamedOrBlankNode::BlankNode(node) => node.as_str(),
    };
    subject.len() + quad.predicate.as_str().len() + text_of_term(&quad.object)
}

pub(super) fn text_of_term(term: &Term) -> usize {
    match term {
        Term::NamedNode(node) => node.as_str().len(),
        Term::BlankNode(node) => node.as_str().len(),
        Term::Literal(literal) => {
            let language = literal.language().unwrap_or_default();
            literal.value().len() + literal.datatype().as_str().len() + language.len()
        },
        Term::Triple(triple) => text_of(&triple.as_ref().clone().in_graph(GraphName::DefaultGraph)),
    }
}

/// The statements of one script, or of the attributes of one element.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageClaimBlock {
    /// The place of the element in its page.
    pub order: u64,
    pub syntax: Syntax,
    pub quads: Vec<Quad>,
}

/// How a page writes a statement.
#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    serde::Serialize,
    serde::Deserialize,
)]
#[serde(rename_all = "kebab-case")]
pub enum Syntax {
    #[default]
    JsonLd,
    Rdfa,
    Microdata,
}

impl std::fmt::Display for Syntax {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::JsonLd => "JSON-LD",
            Self::Rdfa => "RDFa",
            Self::Microdata => "Microdata",
        })
    }
}

impl Syntax {
    // Stored claims leave the default out, as they did before there was another syntax.
    #[allow(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde passes a reference"
    )]
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PageClaimDiagnostic {
    pub order: u64,
    pub message: String,
    #[serde(default, skip_serializing_if = "Syntax::is_default")]
    pub syntax: Syntax,
    #[serde(default, skip_serializing_if = "ClaimIssue::is_error")]
    pub issue: ClaimIssue,
}

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "kebab-case")]
pub enum ClaimIssue {
    #[default]
    Error,
    /// RDFa uses a word that has no meaning there.
    UnresolvedTerm,
    /// RDFa uses a prefix that is not declared.
    UnresolvedPrefix,
    /// RDFa gives a prefix another meaning.
    PrefixRedefinition,
}

impl ClaimIssue {
    #[allow(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde passes a reference"
    )]
    fn is_error(&self) -> bool {
        *self == Self::Error
    }
}

impl PageClaimDiagnostic {
    fn in_script(order: u64, message: String) -> Self {
        Self {
            order,
            message,
            syntax: Syntax::JsonLd,
            issue: ClaimIssue::Error,
        }
    }
}

/// Reads the JSON-LD scripts of a page, within the default [`Limits`].
pub fn interpret<'a>(
    contexts: &ContextCache,
    base_iri: &str,
    blocks: impl IntoIterator<Item = (u64, &'a str)>,
) -> PageClaims {
    interpret_within(contexts, base_iri, blocks, Limits::default())
}

pub fn interpret_within<'a>(
    contexts: &ContextCache,
    base_iri: &str,
    blocks: impl IntoIterator<Item = (u64, &'a str)>,
    limits: Limits,
) -> PageClaims {
    let refused = |order| PageClaims {
        blocks: Vec::new(),
        diagnostics: vec![PageClaimDiagnostic::in_script(order, limits.exceeded())],
    };
    let mut left = limits;
    let terms = Arc::new(AtomicUsize::new(limits.work / TERM));
    let contexts = contexts.within(&terms);
    let mut result = PageClaims::default();
    let mut seen = HashSet::new();
    let mut shared = HashSet::new();
    for (order, block) in blocks {
        let quads = parse_block(&contexts, base_iri, block);
        if terms.load(Relaxed) == 0 {
            return refused(order);
        }
        match quads {
            Ok(quads) => {
                let text = quads.iter().map(text_of).sum();
                let (Some(statements), Some(text)) = (
                    left.statements.checked_sub(quads.len()),
                    left.text.checked_sub(text),
                ) else {
                    return refused(order);
                };
                left = Limits {
                    statements,
                    text,
                    ..left
                };
                let local: HashSet<_> = quads.iter().flat_map(blank_nodes).collect();
                for node in local {
                    if !seen.insert(node.clone()) {
                        shared.insert(node.clone());
                    }
                }
                result.blocks.push(PageClaimBlock {
                    order,
                    syntax: Syntax::JsonLd,
                    quads,
                });
            },
            Err(message) => result
                .diagnostics
                .push(PageClaimDiagnostic::in_script(order, message)),
        }
    }

    result
        .blocks
        .retain_mut(|block| match label_block(block, &shared) {
            Ok(()) => true,
            Err(message) => {
                let issue = PageClaimDiagnostic::in_script(block.order, message);
                result.diagnostics.push(issue);
                false
            },
        });
    result.diagnostics.sort_by_key(|issue| issue.order);
    result
}

fn blank_nodes(quad: &Quad) -> impl Iterator<Item = &BlankNode> {
    let subject = match &quad.subject {
        NamedOrBlankNode::BlankNode(node) => Some(node),
        _ => None,
    };
    let object = match &quad.object {
        Term::BlankNode(node) => Some(node),
        _ => None,
    };
    let graph = match &quad.graph_name {
        GraphName::BlankNode(node) => Some(node),
        _ => None,
    };
    [subject, object, graph].into_iter().flatten()
}

fn parse_block(contexts: &ContextCache, base_iri: &str, block: &str) -> Result<Vec<Quad>, String> {
    if block.len() > MAX_JSON_LD_BLOCK_BYTES {
        return Err(format!(
            "JSON-LD block exceeds the {MAX_JSON_LD_BLOCK_BYTES}-byte limit."
        ));
    }
    let dataset = parse_jsonld(
        block.as_bytes(),
        contexts.clone(),
        Some(base_iri),
        JsonLdOptions::default(),
    )
    .map_err(|error| error.to_string())?;
    Ok(dataset.quads(View::Live).collect())
}

fn label_block(block: &mut PageClaimBlock, shared: &HashSet<BlankNode>) -> Result<(), String> {
    let quads = &mut block.quads;
    let nodes: HashSet<_> = quads.iter().flat_map(blank_nodes).collect();
    if !nodes.is_empty() {
        let shared_here: Vec<_> = nodes.into_iter().filter(|n| shared.contains(*n)).collect();
        let canonical = if shared_here.is_empty() {
            canonicalize_quads(quads, &CanonOptions::default())
        } else {
            let predicates: HashSet<_> = quads.iter().map(|q| q.predicate.as_str()).collect();
            let marker = (0u32..)
                .map(|i| format!("urn:mere:page-label:{i}"))
                .find(|p| !predicates.contains(p.as_str()))
                .expect("bounded input");
            let marker = NamedNode::new_unchecked(marker);
            let mut input = quads.clone();
            input.extend(shared_here.into_iter().map(|n| {
                Quad::new(
                    n.clone(),
                    marker.clone(),
                    Literal::new_simple_literal(n.as_str()),
                    GraphName::DefaultGraph,
                )
            }));
            canonicalize_quads(&input, &CanonOptions::default())
        }
        .map_err(|error| error.to_string())?;
        let scoped = |node: &BlankNode| {
            if shared.contains(node) {
                BlankNode::new_unchecked(format!("page_shared_{}", node.as_str()))
            } else {
                let label = &canonical.issued[node.as_str()];
                BlankNode::new_unchecked(format!("page_block_{}_{label}", block.order))
            }
        };
        for quad in quads.iter_mut() {
            if let NamedOrBlankNode::BlankNode(node) = &quad.subject {
                quad.subject = scoped(node).into();
            }
            if let Term::BlankNode(node) = &quad.object {
                quad.object = scoped(node).into();
            }
            if let GraphName::BlankNode(node) = &quad.graph_name {
                quad.graph_name = scoped(node).into();
            }
        }
    }
    quads.sort_by_cached_key(ToString::to_string);
    Ok(())
}

#[cfg(test)]
mod tests {
    use oxrdf::NamedNode;

    use super::*;

    #[test]
    fn explicit_labels_span_scripts_while_failures_keep_their_locator() {
        let block = r##"{"@id":"#place","http://example.test/contains":{"@id":"_:node","http://example.test/name":"river"}}"##;
        let notes = "https://example.test/field-notes";
        let blocks = [
            (0, block),
            (1, "{"),
            (
                2,
                r#"{"@context":"https://offline.example/context","name":"x"}"#,
            ),
            (3, block),
        ];
        let contexts = ContextCache::new();
        let claims = interpret(&contexts, notes, blocks);
        assert_eq!(claims, interpret(&contexts, notes, blocks));
        assert_eq!(
            claims
                .diagnostics
                .iter()
                .map(|row| row.order)
                .collect::<Vec<_>>(),
            [1, 2]
        );
        assert_eq!(
            claims
                .blocks
                .iter()
                .map(|row| row.order)
                .collect::<Vec<_>>(),
            [0, 3]
        );
        let focus = NamedOrBlankNode::from(NamedNode::new_unchecked(format!("{notes}#place")));
        let targets: Vec<_> = claims
            .blocks
            .iter()
            .map(|block| {
                block
                    .quads
                    .iter()
                    .find(|quad| quad.subject == focus)
                    .unwrap()
                    .object
                    .clone()
            })
            .collect();
        assert!(targets.iter().all(Term::is_blank_node));
        assert_eq!(targets[0], targets[1]);
    }

    #[cfg(feature = "bundled-contexts")]
    #[test]
    fn contexts_can_only_ask_for_so_much() {
        let read = |context: &str, count: usize| {
            let block = format!(r#"{{"@context":{context},"@id":"http://e/s","name":"a"}}"#);
            let limits = Limits {
                work: 8_000 * TERM,
                ..Limits::default()
            };
            let blocks = (0..).zip(vec![block.as_str(); count]);
            interpret_within(&ContextCache::full(), "http://e/", blocks, limits)
        };
        // Its 2,900 terms are defined once, for all pages
        let page = read(r#""https://schema.org""#, 500);
        assert_eq!((page.blocks.len(), page.diagnostics.len()), (500, 0));
        // And here each time, because of what stands before
        let context = r#"[{"a":"http://e/a"},"https://schema.org"]"#;
        assert_eq!(read(context, 2).blocks.len(), 2);
        let page = read(context, 3);
        assert_eq!(page.blocks, []);
        let refused = PageClaimDiagnostic::in_script(2, Limits::default().exceeded());
        assert_eq!(page.diagnostics, [refused]);
    }

    #[test]
    fn shared_graph_names_and_references_join_but_anonymous_nodes_stay_local() {
        let a = r#"{"@id":"_:river","@graph":[{"@id":"urn:survey:map",
            "urn:survey:water":{"@id":"_:river"},"urn:survey:sample":{"urn:survey:score":7}}]}"#;
        let b = r#"{"@id":"_:river","urn:survey:sample":{"urn:survey:score":7}}"#;
        let read = || {
            interpret(
                &ContextCache::new(),
                "https://example.test/",
                [(3, a), (9, b)],
            )
        };
        let page = read();
        assert!(page.diagnostics.is_empty());
        assert_eq!(page, read());
        let [first, second] = page.blocks.as_slice() else {
            panic!("expected two source blocks")
        };
        let water = first
            .quads
            .iter()
            .find(|q| q.predicate.as_str() == "urn:survey:water")
            .unwrap();
        let Term::BlankNode(river) = &water.object else {
            panic!("expected a blank node")
        };
        assert_eq!(water.graph_name, GraphName::from(river.clone()));
        let sample = |block: &PageClaimBlock| {
            block
                .quads
                .iter()
                .find(|q| q.predicate.as_str() == "urn:survey:sample")
                .unwrap()
                .clone()
        };
        assert_eq!(
            sample(second).subject,
            NamedOrBlankNode::from(river.clone())
        );
        assert_ne!(sample(first).object, sample(second).object);

        let capture = |id| KeptPageClaims::new(NamedNode::new_unchecked(id), &page);
        let x = capture("urn:capture:x");
        let y = capture("urn:capture:y");
        assert_ne!(
            sample(&x.claims.blocks[1]).subject,
            sample(&y.claims.blocks[1]).subject
        );
    }
}
