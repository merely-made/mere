//! The rules of ShEx for single nodes.

use std::cmp::Ordering;

use mere::dataset::{TermId, TermParts};
use mere_shapes::{Checked, Data, Datatype, Value, concrete};
use oxrdf::{Literal, Term};
use rudof_rdf::rdf_core::term::literal::NumericLiteral;
use rudof_rdf::rdf_core::utils::RDFRegex;
use shex_ast::ast::NodeKind;
use shex_ast::cond_kind::CondKind;
use shex_ast::ir::exclusion::{IriExclusion, LanguageExclusion, LiteralExclusion};
use shex_ast::ir::object_value::ObjectValue;
use shex_ast::ir::value_set::ValueSet;
use shex_ast::ir::value_set_value::{
    IriOrWildcard, LangOrWildcard, StringOrWildcard, ValueSetValue,
};

use crate::{CompiledSchema, literal};

/// A rule for a single node.
#[derive(Debug)]
pub(super) struct Rule<'a> {
    test: Test<'a>,
    /// What the schema says.
    pub(super) source: &'a CondKind,
}

#[derive(Debug)]
enum Test<'a> {
    Kind(&'a NodeKind),
    Datatype(Datatype),
    /// The least and the most characters.
    Length(usize, usize),
    Pattern(&'a RDFRegex),
    Range {
        limit: Value,
        accepts: fn(Ordering) -> bool,
    },
    TotalDigits(usize),
    FractionDigits(usize),
    OneOf(Values<'a>),
}

impl<'a> Rule<'a> {
    /// `None` if every node keeps it. Actions are looked at elsewhere.
    pub(super) fn new(
        source: &'a CondKind,
        schema: &'a CompiledSchema,
        data: &Data,
    ) -> Option<Self> {
        let range = |limit: &NumericLiteral, accepts| Test::Range {
            limit: Value::new((&Literal::from(limit.clone())).into()),
            accepts,
        };
        let test = match source {
            CondKind::Any | CondKind::SemAct { .. } => return None,
            CondKind::Reifiers(_) => unreachable!("reifiers are checked by the graph engine"),
            CondKind::NodeKind(kind) => Test::Kind(kind),
            CondKind::Datatype { iri, .. } => Test::Datatype(Datatype::new(iri, Checked::Times)),
            CondKind::Length(length) => Test::Length(*length, *length),
            CondKind::MinLength(least) => Test::Length(*least, usize::MAX),
            CondKind::MaxLength(most) => Test::Length(0, *most),
            CondKind::Pattern { regex, flags, .. } => {
                Test::Pattern(&schema.patterns[&(regex.clone(), flags.clone())])
            },
            CondKind::MinInclusive(least) => range(least, Ordering::is_ge),
            CondKind::MinExclusive(least) => range(least, Ordering::is_gt),
            CondKind::MaxInclusive(most) => range(most, Ordering::is_le),
            CondKind::MaxExclusive(most) => range(most, Ordering::is_lt),
            CondKind::TotalDigits(most) => Test::TotalDigits(*most),
            CondKind::FractionDigits(most) => Test::FractionDigits(*most),
            CondKind::ValueSet { vs, .. } => Test::OneOf(Values::new(vs, data)),
        };
        Some(Self { test, source })
    }

    /// Whether a node keeps the rule. `text` is only a place to put a text together.
    pub(super) fn holds(&self, data: &Data, node: TermId, text: &mut String) -> bool {
        let parts = data.parts(node);
        let digits = || {
            let TermParts::Literal(literal) = parts else {
                return None;
            };
            concrete(literal)?.decimal_digits()
        };
        match &self.test {
            Test::Kind(kind) => match parts {
                TermParts::Iri(_) => matches!(kind, NodeKind::Iri | NodeKind::NonLiteral),
                TermParts::Blank => matches!(kind, NodeKind::BNode | NodeKind::NonLiteral),
                TermParts::Literal(_) => matches!(kind, NodeKind::Literal),
                TermParts::Triple(_) => false,
            },
            Test::Datatype(datatype) => {
                matches!(parts, TermParts::Literal(literal) if datatype.has(literal))
            },
            Test::Length(least, most) => {
                let length = match parts {
                    TermParts::Iri([first, second]) => {
                        first.chars().count() + second.chars().count()
                    },
                    TermParts::Literal(literal) => literal.value().chars().count(),
                    TermParts::Blank => match data.read.term(node) {
                        Some(Term::BlankNode(label)) => label.as_str().chars().count(),
                        _ => return false,
                    },
                    // A triple term has no lexical form for a string facet.
                    TermParts::Triple(_) => return false,
                };
                (*least..=*most).contains(&length)
            },
            Test::Pattern(pattern) => match parts {
                TermParts::Iri(pieces) => {
                    text.clear();
                    text.extend(pieces);
                    pattern.is_match(text)
                },
                TermParts::Blank => {
                    let label = data.read.term(node);
                    matches!(label, Some(Term::BlankNode(it)) if pattern.is_match(it.as_str()))
                },
                TermParts::Literal(literal) => pattern.is_match(literal.value()),
                TermParts::Triple(_) => false,
            },
            Test::Range { limit, accepts } => {
                let TermParts::Literal(literal) = parts else {
                    return false;
                };
                Value::new(literal).compare(limit).is_some_and(accepts)
            },
            Test::TotalDigits(most) => digits().is_some_and(|(whole, part)| whole + part <= *most),
            Test::FractionDigits(most) => digits().is_some_and(|(_, part)| part <= *most),
            Test::OneOf(values) => values.have(node, &parts),
        }
    }
}

/// A value set.
#[derive(Debug)]
struct Values<'a> {
    /// The IRIs and literals of the set that the dataset has, in order.
    terms: Vec<TermId>,
    /// Literals with a language, if the dataset has languages that are not in lower case.
    tagged: Vec<Literal>,
    others: Vec<&'a ValueSetValue>,
}

impl<'a> Values<'a> {
    fn new(set: &'a ValueSet, data: &Data) -> Self {
        let mixed = |name: &str| name.contains(char::is_uppercase);
        let mixed = data.read.languages().any(mixed);
        let mut values = Self {
            terms: Vec::new(),
            tagged: Vec::new(),
            others: Vec::new(),
        };
        for value in set.values() {
            match value {
                ValueSetValue::ObjectValue(ObjectValue::IriRef(iri)) => {
                    values.terms.extend(data.iri(iri));
                },
                ValueSetValue::ObjectValue(ObjectValue::ObjectLiteral(value)) => {
                    let literal = literal(value.clone());
                    if mixed && literal.language().is_some() {
                        values.tagged.push(literal);
                    } else {
                        values.terms.extend(data.read.number(literal));
                    }
                },
                ValueSetValue::ObjectValue(ObjectValue::TripleTerm(term)) => {
                    values
                        .terms
                        .extend(data.read.number(Term::from((**term).clone())));
                },
                other => values.others.push(other),
            }
        }
        values.terms.sort_unstable();
        values
    }

    fn have(&self, node: TermId, parts: &TermParts<'_>) -> bool {
        let same = |a: &Literal| {
            let TermParts::Literal(b) = parts else {
                return false;
            };
            let language = b.language().zip(a.language());
            let language = language.is_some_and(|(a, b)| a.eq_ignore_ascii_case(b));
            language && a.value() == b.value() && a.direction() == b.direction()
        };
        self.terms.binary_search(&node).is_ok()
            || self.others.iter().any(|value| fits(value, parts))
            || self.tagged.iter().any(same)
    }
}

/// Whether a value set with this value has a node. Single IRIs and literals are compared by their numbers instead.
fn fits(value: &ValueSetValue, node: &TermParts<'_>) -> bool {
    let iri = match node {
        TermParts::Iri(pieces) => Some(pieces),
        _ => None,
    };
    let literal = match node {
        TermParts::Literal(literal) => Some(literal),
        _ => None,
    };
    let text = literal.map(|it| it.value());
    let direction = literal.and_then(|it| it.direction()).map(Into::into);
    let language = |wanted: Option<rudof_rdf::rdf_core::term::literal::BaseDirection>| {
        literal
            .filter(|_| wanted.is_none() || direction == wanted)
            .and_then(|it| it.language())
    };
    let matches = |stem: &LangOrWildcard, wanted| {
        language(wanted).is_some_and(|tag| match stem {
            LangOrWildcard::Lang(stem) => is_below(tag, stem.as_str()),
            LangOrWildcard::AnyLang | LangOrWildcard::Wildcard { .. } => true,
        })
    };
    match value {
        ValueSetValue::IriStem { stem } => iri.is_some_and(|iri| begins(iri, stem.as_str())),
        ValueSetValue::IriStemRange { stem, exclusions } => {
            let in_range = match stem {
                IriOrWildcard::Iri(stem) => iri.is_some_and(|iri| begins(iri, stem.as_str())),
                IriOrWildcard::Wildcard { .. } => true,
            };
            let excluded = |iri: &[&str; 2]| {
                exclusions.iter().flatten().any(|it| match it {
                    IriExclusion::Iri(it) => it.as_str().strip_prefix(iri[0]) == Some(iri[1]),
                    IriExclusion::IriStem(stem) => begins(iri, stem.as_str()),
                })
            };
            in_range && !iri.is_some_and(excluded)
        },
        ValueSetValue::LiteralStem { stem } => text.is_some_and(|text| text.starts_with(stem)),
        ValueSetValue::LiteralStemRange { stem, exclusions } => {
            let in_range = match stem {
                StringOrWildcard::String(stem) => text.is_some_and(|text| text.starts_with(stem)),
                StringOrWildcard::Wildcard { .. } => true,
            };
            let excluded = |text: &str| {
                exclusions.iter().flatten().any(|it| match it {
                    LiteralExclusion::Literal(it) => text == it,
                    LiteralExclusion::LiteralStem(stem) => text.starts_with(stem),
                })
            };
            in_range && !text.is_some_and(excluded)
        },
        ValueSetValue::Language {
            language_tag,
            base_direction,
        } => language(*base_direction)
            .is_some_and(|it| it.eq_ignore_ascii_case(language_tag.as_str())),
        ValueSetValue::LanguageStem {
            stem,
            base_direction,
        } => matches(stem, *base_direction),
        ValueSetValue::LanguageStemRange {
            stem,
            base_direction,
            exclusions,
        } => {
            let in_range = (matches!(stem, LangOrWildcard::Wildcard { .. })
                && base_direction.is_none())
                || matches(stem, *base_direction);
            in_range
                && !exclusions.iter().flatten().any(|it| match it {
                    LanguageExclusion::Language {
                        language_tag,
                        base_direction,
                    } => language(*base_direction)
                        .is_some_and(|tag| tag.eq_ignore_ascii_case(language_tag.as_str())),
                    LanguageExclusion::LanguageStem {
                        stem,
                        base_direction,
                    } => matches(stem, *base_direction),
                })
        },
        ValueSetValue::ObjectValue(_) => false,
    }
}

fn begins([first, second]: &[&str; 2], stem: &str) -> bool {
    match stem.strip_prefix(first) {
        Some(rest) => second.starts_with(rest),
        None => first.starts_with(stem),
    }
}

/// Whether a language is another one or a kind of it, as `en-US` is of `en`.
fn is_below(language: &str, stem: &str) -> bool {
    let mut parts = language.split('-');
    stem.split('-').all(|it| {
        let part = parts.next();
        part.is_some_and(|part| part.eq_ignore_ascii_case(it))
    })
}
