use super::Bindings;
use oxrdf::{NamedNode, Term};
use spareval::QueryEvaluator;
use spargebra::algebra::Expression;
use spargebra::vocab::sparql as op;

use super::super::WORKING;
use crate::values::{Datatypes, Reading};

pub(super) fn with_names(evaluator: QueryEvaluator) -> QueryEvaluator {
    let function = NamedNode::new_unchecked(format!("{WORKING}name"));
    evaluator.with_custom_function(function, |args| {
        name(&args.iter().cloned().map(Term::from).collect::<Vec<_>>()).map(Into::into)
    })
}

/// Tests that read a literal's written form, which `spareval` normalizes away.
pub(super) fn test(function: &NamedNode, terms: &[Term]) -> Option<bool> {
    match (function.as_str().strip_prefix(WORKING)?, terms) {
        ("ill-typed", [term]) => Some(ill_typed(term)),
        ("datatype", [term, Term::NamedNode(datatype)]) => Some(
            matches!(term, Term::Literal(literal) if literal.datatype() == datatype)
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

pub(super) fn direct(expression: &Expression, bindings: &Bindings) -> Option<bool> {
    let value = |expression: &Expression| match expression {
        Expression::Variable(variable) => bindings.variables.get(variable).cloned(),
        Expression::NamedNode(name) => Some(name.clone().into()),
        _ => None,
    };
    match expression {
        Expression::FunctionCall(name, args) if *name == op::LOGICAL_NOT => {
            let [inner] = args.as_slice() else {
                return None;
            };
            direct(inner, bindings).map(|holds| !holds)
        },
        Expression::FunctionCall(name, args) if *name == op::SAME_TERM => {
            let [left, right] = args.as_slice() else {
                return None;
            };
            Some(value(left)? == value(right)?)
        },
        Expression::FunctionCall(kind, arguments)
            if [op::IS_IRI, op::IS_BLANK, op::IS_LITERAL].contains(kind) =>
        {
            let [Expression::Variable(variable)] = arguments.as_slice() else {
                return None;
            };
            let term = bindings.variables.get(variable)?;
            Some(match kind {
                k if *k == op::IS_IRI => matches!(term, Term::NamedNode(_)),
                k if *k == op::IS_BLANK => matches!(term, Term::BlankNode(_)),
                _ => matches!(term, Term::Literal(_)),
            })
        },
        Expression::FunctionCall(name, arguments) => {
            let arguments: Vec<_> = arguments.iter().map(value).collect::<Option<_>>()?;
            test(name, &arguments)
        },
        _ => None,
    }
}
