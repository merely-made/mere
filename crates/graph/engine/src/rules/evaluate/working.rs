use oxrdf::{NamedNode, Term};
use spareval::QueryEvaluator;

use super::super::WORKING;
use crate::values::{Datatypes, Reading};

pub(super) fn with_names(evaluator: QueryEvaluator) -> QueryEvaluator {
    let function = NamedNode::new_unchecked(format!("{WORKING}name"));
    evaluator.with_custom_function(function, name)
}

/// Tests that read a literal's written form, which `spareval` normalizes away.
pub(super) fn test(function: &NamedNode, terms: &[Term]) -> Option<bool> {
    match (function.as_str().strip_prefix(WORKING)?, terms) {
        ("ill-typed", [term]) => Some(ill_typed(term)),
        ("datatype", [term, Term::NamedNode(datatype)]) => Some(
            matches!(term, Term::Literal(literal) if literal.datatype() == datatype.as_ref())
                && !ill_typed(term),
        ),
        _ => None,
    }
}

fn name(args: &[Term]) -> Option<Term> {
    let [Term::Literal(kind), node] = args else {
        return None;
    };
    if !kind
        .value()
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric())
    {
        return None;
    }
    let (tag, text) = match node {
        Term::NamedNode(node) => ("iri", node.as_str()),
        Term::BlankNode(node) => ("blank", node.as_str()),
        _ => return None,
    };
    let text = super::hex(text.as_bytes());
    Some(NamedNode::new_unchecked(format!("{WORKING}{}:{tag}:{text}", kind.value())).into())
}

fn ill_typed(term: &Term) -> bool {
    let known = Datatypes::OWL2_RL;
    matches!(term, Term::Literal(literal) if known.read(literal) == Reading::IllTyped)
}
