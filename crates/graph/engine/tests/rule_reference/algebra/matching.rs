use super::{Bindings, bind};
use mere::rules::ValidatedRule;
use oxrdf::{Term, Triple};
use spargebra::term::{NamedNodePattern, TermPattern, TriplePattern};

pub(super) fn bound(
    rule: &ValidatedRule,
    pattern: &TermPattern,
    bindings: &Bindings,
) -> Option<Term> {
    match pattern {
        TermPattern::Variable(variable) => match rule.anonymous_label(variable) {
            Some(label) => bindings.anonymous.get(label),
            None => bindings.variables.get(variable),
        }
        .cloned(),
        TermPattern::NamedNode(node) => Some(node.clone().into()),
        TermPattern::Literal(literal) => Some(literal.clone().into()),
        TermPattern::Triple(_) => None,
    }
}

pub(super) fn match_triple(
    rule: &ValidatedRule,
    pattern: &TriplePattern,
    triple: &Triple,
    bindings: &mut Bindings,
) -> bool {
    let predicate_matches = match &pattern.predicate {
        NamedNodePattern::NamedNode(expected) => expected == &triple.predicate,
        NamedNodePattern::Variable(variable) => bind(
            &mut bindings.variables,
            variable.clone(),
            triple.predicate.clone().into(),
        ),
    };
    predicate_matches
        && match_term(
            rule,
            &pattern.subject,
            &triple.subject.clone().into(),
            bindings,
        )
        && match_term(rule, &pattern.object, &triple.object, bindings)
}

pub(super) fn match_term(
    rule: &ValidatedRule,
    pattern: &TermPattern,
    term: &Term,
    bindings: &mut Bindings,
) -> bool {
    match (pattern, term) {
        (TermPattern::Variable(variable), term) => match rule.anonymous_label(variable) {
            Some(label) => bind(&mut bindings.anonymous, label.to_owned(), term.clone()),
            None => bind(&mut bindings.variables, variable.clone(), term.clone()),
        },
        (TermPattern::NamedNode(expected), Term::NamedNode(actual)) => expected == actual,
        (TermPattern::Literal(expected), Term::Literal(actual)) => expected == actual,
        (TermPattern::Triple(pattern), Term::Triple(triple)) => {
            match_triple(rule, pattern, triple, bindings)
        },
        _ => false,
    }
}
