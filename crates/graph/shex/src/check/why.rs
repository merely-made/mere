//! Why a node does not conform to a shape.

use mere::dataset::TermId;
use mere_shapes::circles::Check as _;
use mere_shapes::links::LEVELS;
use oxrdf::{Literal, NamedNode, Term};
use prefixmap::PrefixMap;
use shex_ast::ShapeLabelIdx;
use shex_ast::ast::NodeKind;
use shex_ast::cond_kind::CondKind;
use shex_ast::ir::exclusion::{IriExclusion, LanguageExclusion, LiteralExclusion};
use shex_ast::ir::object_value::ObjectValue;
use shex_ast::ir::value_set::ValueSet;
use shex_ast::ir::value_set_value::{
    IriOrWildcard, LangOrWildcard, StringOrWildcard, ValueSetValue,
};

use super::Worker;
use super::counts::MANY;
use super::extended::Step;
use super::shapes::{Arcs, Constraint, Form, Property};
use crate::{Reason, ShapeLabel, forbidden, literal, report};

/// The most values of a value set in a text.
const VALUES: usize = 10;

/// What a walk through the reasons has found by now.
struct Found {
    /// How many reasons it can still give.
    left: usize,
    /// Whether there are more.
    more: bool,
    /// The pairs that it is in.
    open: Vec<(usize, TermId)>,
}

impl Found {
    fn one(&mut self, reason: impl FnOnce() -> Reason) -> Vec<Reason> {
        match self.left.checked_sub(1) {
            Some(left) => {
                self.left = left;
                vec![reason()]
            },
            None => {
                self.more = true;
                Vec::new()
            },
        }
    }
}

impl<'a> Worker<'a> {
    /// The first reasons why a node does not conform to a shape, and whether there are more.
    pub(crate) fn why(&mut self, shape: usize, node: TermId, most: usize) -> (Vec<Reason>, bool) {
        self.settled(|it| {
            let mut found = Found {
                left: most,
                more: false,
                open: Vec::new(),
            };
            let reasons = it.reasons(shape, node, &mut found);
            (reasons, found.more)
        })
    }

    fn term(&self, node: TermId) -> Term {
        let term = self.check.data.read.term(node);
        term.expect("a check has the numbers of terms")
    }

    /// Only names a shape that has a label.
    fn reference(&mut self, shape: usize, node: TermId, found: &mut Found) -> Vec<Reason> {
        let ir = &self.check.schema.ir;
        match ir.shape_label_from_idx(&ShapeLabelIdx::from(shape)) {
            Some(label) => found.one(|| Reason::Shape {
                node: self.term(node),
                shape: ShapeLabel::from(label),
            }),
            None => self.reasons(shape, node, found),
        }
    }

    fn reasons(&mut self, shape: usize, node: TermId, found: &mut Found) -> Vec<Reason> {
        let pair = (shape, node);
        if found.open.contains(&pair) || found.open.len() > 2 * LEVELS {
            let name = forbidden::name(&self.check.schema.ir, shape);
            return found
                .one(|| Reason::Other(format!("{} does not conform to {name}", self.term(node))));
        }
        found.open.push(pair);
        let reasons = self.own_or_children(shape, node, found);
        found.open.pop();
        reasons
    }

    fn own_or_children(&mut self, at: usize, node: TermId, found: &mut Found) -> Vec<Reason> {
        let shape = &self.check.shapes[at];
        if shape.children.is_empty() {
            return match shape.is_abstract && !matches!(shape.form, Form::Unknown) {
                true => found.one(|| Reason::Abstract),
                false => self.own_reasons(at, node, found),
            };
        }
        let mut ways = Vec::new();
        if !shape.is_abstract {
            ways.push(self.own_reasons(at, node, found));
        }
        for child in &shape.children {
            let first = |&&part: &&usize| self.conforms(part, node) == Some(false);
            let part = child.iter().find(first).copied();
            ways.extend(part.map(|part| self.reference(part, node, found)));
        }
        either(ways)
    }

    fn own_reasons(&mut self, at: usize, node: TermId, found: &mut Found) -> Vec<Reason> {
        let check = self.check;
        match &check.shapes[at].form {
            Form::Any => Vec::new(),
            Form::Never => found.one(|| Reason::External),
            Form::All(parts) => {
                let mut reasons = Vec::new();
                for &part in parts {
                    if !found.more && self.conforms(part, node) == Some(false) {
                        reasons.extend(self.reasons(part, node, found));
                    }
                }
                reasons
            },
            // ShExJ can have an `OR` of nothing.
            Form::Some(parts) if parts.is_empty() => found.one(|| Reason::Or(Vec::new())),
            Form::Extended(ways) if ways.is_empty() => found.one(|| Reason::Or(Vec::new())),
            Form::Some(parts) => {
                let parts = parts.iter();
                either(parts.map(|&part| self.reasons(part, node, found)).collect())
            },
            Form::Not(part) => {
                let mut part = *part;
                while let Form::Same(named) = check.shapes[part].form {
                    part = named;
                }
                let shape = forbidden::name(&check.schema.ir, part);
                let node = self.term(node);
                found.one(|| Reason::Not { node, shape })
            },
            Form::Same(part) => self.reasons(*part, node, found),
            Form::Value(rules) => {
                let mut text = String::new();
                let broken = rules
                    .iter()
                    .filter(|it| !it.holds(check.data, node, &mut text));
                broken
                    .flat_map(|it| {
                        found.one(|| Reason::Rule {
                            node: self.term(node),
                            rule: rule(it.source),
                        })
                    })
                    .collect()
            },
            Form::Arcs(arcs) => self.of_arcs(arcs, node, found),
            Form::Extended(ways) => {
                let ways = ways.iter().map(|way| {
                    let mut reasons = Vec::new();
                    for step in way.steps() {
                        if found.more || self.holds(step, node) != Some(false) {
                            continue;
                        }
                        reasons.extend(match step {
                            Step::Part(arcs) => self.of_arcs(arcs, node, found),
                            Step::Beside(shape) => self.reasons(shape, node, found),
                        });
                    }
                    reasons
                });
                either(ways.collect())
            },
            Form::Unknown => {
                let prefixes = PrefixMap::new();
                let errors = self.ask(at, node).and_then(Result::err).unwrap_or_default();
                let text = |error: &shex_validation::ValidatorError| {
                    let text = error.show_qualified(&prefixes, &check.schema.ir, 100);
                    text.unwrap_or_else(|_| error.to_string())
                };
                let errors = errors.iter();
                errors
                    .flat_map(|error| found.one(|| Reason::Other(text(error))))
                    .collect()
            },
        }
    }

    fn of_arcs(&mut self, arcs: &'a Arcs<'a>, node: TermId, found: &mut Found) -> Vec<Reason> {
        let check = self.check;
        let mut reasons = Vec::new();
        if let Some(named) = &arcs.closed {
            let rows = check.data.rows(Some(node), None, None);
            let mut predicates: Vec<_> = rows.map(|row| row.predicate).collect();
            predicates.sort_unstable();
            predicates.dedup();
            for predicate in predicates {
                if named.binary_search(&predicate).is_ok() {
                    continue;
                }
                let Term::NamedNode(name) = self.term(predicate) else {
                    continue;
                };
                reasons.extend(found.one(|| Reason::Closed(name)));
            }
        }
        let mut numbers = Vec::new();
        for property in &arcs.properties {
            let mut values = self.buffer();
            self.values(property, node, &mut values);
            let mut number = values.len();
            for &value in &values {
                if found.more || !self.ticks.tick() {
                    break;
                }
                let mut fitting = Vec::new();
                self.fitting(arcs, property, value, &mut fitting);
                if !fitting.is_empty() {
                    continue;
                }
                if property.extra {
                    number -= 1;
                    continue;
                }
                let constraints = &arcs.constraints[property.constraints.clone()];
                let ways = constraints.iter();
                let ways = ways.map(|it| self.of_value(it, value, found)).collect();
                let of_value = either(ways);
                if !of_value.is_empty() {
                    reasons.push(Reason::Value {
                        property: name(property),
                        value: self.term(value),
                        reasons: of_value,
                    });
                }
            }
            self.give_back(values);
            let (least, most) = arcs.counts.range(&property.constraints);
            if !(least..=most).contains(&number) {
                reasons.extend(found.one(|| Reason::Count {
                    property: name(property),
                    found: number,
                    least,
                    most: (most != MANY).then_some(most),
                }));
            }
            numbers.push((name(property), number));
        }
        if reasons.is_empty() && !found.more {
            reasons = found.one(|| Reason::Numbers(numbers));
        }
        reasons
    }

    /// Why a value does not fit a triple constraint.
    fn of_value(
        &mut self,
        constraint: &'a Constraint<'a>,
        value: TermId,
        found: &mut Found,
    ) -> Vec<Reason> {
        let data = self.check.data;
        let mut reasons = Vec::new();
        let mut text = String::new();
        for it in &constraint.rules {
            if !it.holds(data, value, &mut text) {
                reasons.extend(found.one(|| Reason::Rule {
                    node: self.term(value),
                    rule: rule(it.source),
                }));
            }
        }
        for &shape in &constraint.references {
            if !found.more && self.conforms(shape, value) == Some(false) {
                reasons.extend(self.reference(shape, value, found));
            }
        }
        reasons
    }
}

/// None of these ways holds.
fn either(mut ways: Vec<Vec<Reason>>) -> Vec<Reason> {
    // Those that are left out are more than can be given.
    ways.retain(|reasons| !reasons.is_empty());
    match ways.len() {
        0 | 1 => ways.pop().unwrap_or_default(),
        _ => vec![Reason::Or(ways)],
    }
}

fn name(property: &Property<'_>) -> report::Property {
    report::Property {
        predicate: NamedNode::new_unchecked(property.name.iri().as_str().to_owned()),
        inverse: !property.name.is_direct(),
    }
}

/// A rule as it is written in ShExC.
fn rule(source: &CondKind) -> String {
    let number = |name: &str, number: &dyn std::fmt::Display| format!("{name} {number}");
    match source {
        CondKind::Any => ".".to_owned(),
        CondKind::Reifiers(blocks) => blocks
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(" "),
        CondKind::NodeKind(kind) => match kind {
            NodeKind::Iri => "IRI",
            NodeKind::BNode => "BNODE",
            NodeKind::NonLiteral => "NONLITERAL",
            NodeKind::Literal => "LITERAL",
        }
        .to_owned(),
        CondKind::Datatype { iri, .. } => format!("<{}>", iri.as_str()),
        CondKind::Length(it) => number("LENGTH", it),
        CondKind::MinLength(it) => number("MINLENGTH", it),
        CondKind::MaxLength(it) => number("MAXLENGTH", it),
        CondKind::Pattern { regex, flags, .. } => {
            format!("/{regex}/{}", flags.as_deref().unwrap_or_default())
        },
        CondKind::MinInclusive(it) => number("MININCLUSIVE", it),
        CondKind::MinExclusive(it) => number("MINEXCLUSIVE", it),
        CondKind::MaxInclusive(it) => number("MAXINCLUSIVE", it),
        CondKind::MaxExclusive(it) => number("MAXEXCLUSIVE", it),
        CondKind::TotalDigits(it) => number("TOTALDIGITS", it),
        CondKind::FractionDigits(it) => number("FRACTIONDIGITS", it),
        CondKind::ValueSet { vs, .. } => value_set(vs),
        CondKind::SemAct { name, .. } => format!("%<{}>{{ }}", name.as_str()),
    }
}

fn value_set(set: &ValueSet) -> String {
    let mut text = "[".to_owned();
    for value in set.values().iter().take(VALUES) {
        text.push(' ');
        text.push_str(&of_set(value));
    }
    match set.values().len().checked_sub(VALUES) {
        Some(more @ 1..) => text.push_str(&format!(" and {more} more ]")),
        _ => text.push_str(" ]"),
    }
    text
}

fn language_stem(
    stem: &LangOrWildcard,
    direction: Option<rudof_rdf::rdf_core::term::literal::BaseDirection>,
) -> String {
    let dir = direction.map(|d| format!("--{d}")).unwrap_or_default();
    match stem {
        LangOrWildcard::Lang(stem) => format!("@{stem}{dir}~"),
        LangOrWildcard::AnyLang => {
            if dir.is_empty() {
                "@~".to_owned()
            } else {
                format!("@{dir}")
            }
        },
        LangOrWildcard::Wildcard { .. } => ".".to_owned(),
    }
}

fn of_set(value: &ValueSetValue) -> String {
    let string = |text: &str| Literal::from(text.to_owned()).to_string();
    let (mut text, exclusions): (_, Vec<_>) = match value {
        ValueSetValue::ObjectValue(ObjectValue::IriRef(iri)) => {
            (format!("<{}>", iri.as_str()), Vec::new())
        },
        ValueSetValue::ObjectValue(ObjectValue::ObjectLiteral(value)) => {
            (literal(value.clone()).to_string(), Vec::new())
        },
        ValueSetValue::IriStem { stem } => (format!("<{}>~", stem.as_str()), Vec::new()),
        ValueSetValue::LiteralStem { stem } => (format!("{}~", string(stem)), Vec::new()),
        ValueSetValue::ObjectValue(ObjectValue::TripleTerm(term)) => {
            (Term::from((**term).clone()).to_string(), Vec::new())
        },
        ValueSetValue::Language { .. } => (value.to_string(), Vec::new()),
        ValueSetValue::LanguageStem {
            stem,
            base_direction,
        } => (language_stem(stem, *base_direction), Vec::new()),
        ValueSetValue::IriStemRange { stem, exclusions } => {
            let text = match stem {
                IriOrWildcard::Iri(stem) => format!("<{}>~", stem.as_str()),
                IriOrWildcard::Wildcard { .. } => ".".to_owned(),
            };
            let exclusions = exclusions.iter().flatten().map(|it| match it {
                IriExclusion::Iri(it) => format!("<{}>", it.as_str()),
                IriExclusion::IriStem(it) => format!("<{}>~", it.as_str()),
            });
            (text, exclusions.collect())
        },
        ValueSetValue::LiteralStemRange { stem, exclusions } => {
            let text = match stem {
                StringOrWildcard::String(stem) => format!("{}~", string(stem)),
                StringOrWildcard::Wildcard { .. } => ".".to_owned(),
            };
            let exclusions = exclusions.iter().flatten().map(|it| match it {
                LiteralExclusion::Literal(it) => string(it),
                LiteralExclusion::LiteralStem(it) => format!("{}~", string(it)),
            });
            (text, exclusions.collect())
        },
        ValueSetValue::LanguageStemRange {
            stem,
            base_direction,
            exclusions,
        } => {
            let text = language_stem(stem, *base_direction);
            let exclusions = exclusions.iter().flatten().map(|it| match it {
                LanguageExclusion::Language { .. } => it.to_string(),
                LanguageExclusion::LanguageStem {
                    stem,
                    base_direction,
                } => language_stem(stem, *base_direction),
            });
            (text, exclusions.collect())
        },
    };
    for exclusion in exclusions.iter().take(VALUES) {
        text.push_str(" - ");
        text.push_str(exclusion);
    }
    if let Some(more @ 1..) = exclusions.len().checked_sub(VALUES) {
        text.push_str(&format!(" and without {more} more"));
    }
    text
}
