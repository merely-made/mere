use std::cmp::Ordering;

use oxrdf::{NamedNode, Term};
use rudof_iri::IriS;
use shacl::validator::report::ValidationResult;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PropertyPath {
    Predicate(NamedNode),
    Complex(String),
}

impl PropertyPath {
    pub fn predicate(&self) -> Option<&NamedNode> {
        match self {
            Self::Predicate(predicate) => Some(predicate),
            Self::Complex(_) => None,
        }
    }
}

impl std::fmt::Display for PropertyPath {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Predicate(predicate) => formatter.write_str(predicate.as_str()),
            Self::Complex(expression) => formatter.write_str(expression),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub focus_node: Term,
    pub path: Option<PropertyPath>,
    pub message: Option<String>,
    pub severity: String,
    pub constraint_component: Term,
    pub value: Option<Term>,
    pub source_shape: Option<Term>,
    pub source_constraint: Option<Term>,
}

impl Finding {
    /// The order of a report, which begins with the focus node.
    pub(crate) fn order(&self, other: &Self) -> Ordering {
        let optional = |a: &Option<Term>, b: &Option<Term>| match (a, b) {
            (Some(a), Some(b)) => order(a, b),
            _ => a.is_some().cmp(&b.is_some()),
        };
        order(&self.focus_node, &other.focus_node)
            .then_with(|| self.path.cmp(&other.path))
            .then_with(|| self.severity.cmp(&other.severity))
            .then_with(|| order(&self.constraint_component, &other.constraint_component))
            .then_with(|| optional(&self.value, &other.value))
            .then_with(|| optional(&self.source_shape, &other.source_shape))
            .then_with(|| optional(&self.source_constraint, &other.source_constraint))
            .then_with(|| self.message.cmp(&other.message))
    }
}

/// By kind, and then by text.
fn order(a: &Term, b: &Term) -> Ordering {
    let kind = |term: &Term| match term {
        Term::NamedNode(_) => 0,
        Term::BlankNode(_) => 1,
        Term::Literal(_) => 2,
        Term::Triple(_) => 3,
    };
    let by_text = || a.to_string().cmp(&b.to_string());
    match (a, b) {
        (Term::NamedNode(a), Term::NamedNode(b)) => a.cmp(b),
        (Term::BlankNode(a), Term::BlankNode(b)) => a.as_str().cmp(b.as_str()),
        (Term::Literal(a), Term::Literal(b)) => a.value().cmp(b.value()).then_with(by_text),
        (Term::Triple(_), Term::Triple(_)) => by_text(),
        _ => kind(a).cmp(&kind(b)),
    }
}

impl From<&ValidationResult> for Finding {
    fn from(result: &ValidationResult) -> Self {
        let messages = result.message();
        let message = messages
            .get(None)
            .or_else(|| {
                messages
                    .iter()
                    .min_by_key(|(lang, _)| *lang)
                    .map(|(_, text)| text)
            })
            .cloned();
        Self {
            focus_node: result.focus_node().clone().into(),
            path: result.path().map(|path| match path.pred() {
                Some(predicate) => PropertyPath::Predicate(predicate.named_node().clone()),
                None => PropertyPath::Complex(path.to_string()),
            }),
            message,
            severity: IriS::from(result.severity()).as_str().to_owned(),
            constraint_component: result.constraint_component().clone().into(),
            value: result.value().cloned().map(Term::from),
            source_shape: result.source().cloned().map(Term::from),
            source_constraint: result.source_constraint().cloned().map(Term::from),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each part counts, one that is there more than none, and the first ones more than the last ones.
    #[test]
    fn every_part_has_its_place_in_the_order() {
        let term = |name| Term::from(NamedNode::new_unchecked(name));
        let least = Finding {
            focus_node: term("e:a"),
            path: None,
            message: None,
            severity: "a".to_owned(),
            constraint_component: term("e:a"),
            value: None,
            source_shape: None,
            source_constraint: None,
        };
        let changes: [fn(&mut Finding, Term); 8] = [
            |it, _| it.message = Some(String::new()),
            |it, term| it.source_constraint = Some(term),
            |it, term| it.source_shape = Some(term),
            |it, term| it.value = Some(term),
            |it, term| it.constraint_component = term,
            |it, _| it.severity = "b".to_owned(),
            |it, _| it.path = Some(PropertyPath::Complex(String::new())),
            |it, term| it.focus_node = term,
        ];
        let mut in_order = vec![least.clone()];
        for change in changes {
            let mut more = least.clone();
            change(&mut more, term("e:b"));
            in_order.push(more);
        }
        for (at, a) in in_order.iter().enumerate() {
            for (other, b) in in_order.iter().enumerate() {
                assert_eq!(a.order(b), at.cmp(&other), "{a:?} {b:?}");
            }
        }
    }
}
