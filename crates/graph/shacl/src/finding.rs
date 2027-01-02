use std::cmp::Ordering;
use std::sync::Arc;

use mere_shapes::order;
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
    /// Present only for tagged messages or nested results. The common case
    /// (one untagged message) needs no additional allocation.
    pub explanation: Option<Arc<Explanation>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Explanation {
    /// All messages, ordered by language, when any of them is tagged.
    pub messages: Vec<(Option<String>, String)>,
    /// Direct sh:detail results in report order. For sh:memberShape the
    /// list, not the focus node, supplies the order. Keep repeats.
    pub details: Vec<Finding>,
}

impl Finding {
    /// All the messages of this result. The existing display choice remains
    /// available separately in `message`.
    pub fn messages(&self) -> impl Iterator<Item = (Option<&str>, &str)> {
        let messages = self
            .explanation
            .as_ref()
            .map_or(&[][..], |e| e.messages.as_slice());
        messages
            .iter()
            .map(|(lang, text)| (lang.as_deref(), text.as_str()))
            .chain(
                self.message
                    .as_deref()
                    .filter(|_| messages.is_empty())
                    .map(|text| (None, text)),
            )
    }

    pub fn details(&self) -> &[Self] {
        self.explanation.as_ref().map_or(&[], |e| &e.details)
    }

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
            .then_with(|| self.messages().cmp(other.messages()))
            .then_with(|| {
                let a = self.details();
                let b = other.details();
                a.iter()
                    .zip(b)
                    .map(|(left, right)| left.order(right))
                    .find(|o| !o.is_eq())
                    .unwrap_or_else(|| a.len().cmp(&b.len()))
            })
    }
}

impl From<&ValidationResult> for Finding {
    fn from(result: &ValidationResult) -> Self {
        Self::capture(result, &mut || true, None).expect("uninterrupted conversion")
    }
}

impl Finding {
    pub(crate) fn capture(
        result: &ValidationResult,
        tick: &mut impl FnMut() -> bool,
        watch: Option<&mere_shapes::Watch>,
    ) -> Option<Self> {
        if !tick() {
            return None;
        }
        let messages = result.message();
        let tagged = messages.iter().any(|(lang, _)| lang.is_some());
        let explanation = if tagged || !result.details().is_empty() {
            let mut extra = Explanation::default();
            if tagged {
                for (lang, text) in messages.iter() {
                    if !tick() {
                        return None;
                    }
                    extra
                        .messages
                        .push((lang.as_ref().map(ToString::to_string), text.clone()));
                }
                extra.messages.sort_unstable();
            }
            for detail in result.details() {
                extra.details.push(Self::capture(detail, tick, watch)?);
            }
            // Set-valued paths may have enumerated their matches in any order.
            if extra.details.len()>1 && result.constraint_component() != &rudof_rdf::rdf_core::term::Object::iri(
                rudof_rdf::rdf_core::vocabs::ShaclVocab::sh_member_shape_constraint_component()) {
                if let Some(watch)=watch {
                    mere_shapes::sort(&mut extra.details, Self::order, watch);
                    if watch.look() {return None;}
                } else {
                    extra.details.sort_by(Self::order);
                }
            }
            Some(Arc::new(extra))
        } else {
            None
        };
        let message = messages
            .get(None)
            .or_else(|| {
                messages
                    .iter()
                    .min_by_key(|(lang, _)| *lang)
                    .map(|(_, text)| text)
            })
            .cloned();
        Some(Self {
            explanation,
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
        })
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
            explanation: None,
        };
        let changes: [fn(&mut Finding, Term); 10] = [
            |it, _| {
                it.explanation = Some(Arc::new(Explanation {
                    details: vec![it.clone()],
                    ..Explanation::default()
                }))
            },
            |it, _| {
                it.explanation = Some(Arc::new(Explanation {
                    messages: vec![(Some("en".into()), "text".into())],
                    ..Explanation::default()
                }))
            },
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
