//! Whether the values of a node keep to a rule, exactly as rudof decides it.

use std::cmp::Ordering;
use std::collections::HashSet;

use mere::dataset::{TermId, TermParts};
use mere_shapes::Value;
use shacl::ir::components::Pattern;
use shacl::types::NodeKind;

use super::path::Path;
use super::shapes::Rule;
use super::worker::Worker;

impl<'a> Worker<'a> {
    /// The values are in order and each comes once.
    pub(super) fn holds(&mut self, rule: &'a Rule, node: TermId, values: &[TermId]) -> bool {
        let data = self.quick.data;
        let ticks = &mut self.ticks;
        let mut each = |test: &dyn Fn(TermParts<'_>) -> bool| {
            let mut values = values.iter();
            values.all(|&value| ticks.tick() && test(data.parts(value)))
        };
        match rule {
            Rule::Nothing => true,
            Rule::Count { least, most } => (*least..=*most).contains(&values.len()),
            Rule::Class(classes) => {
                let mut values = values.iter();
                values.all(|&value| self.ticks.tick() && self.is_instance(value, classes))
            },
            Rule::Datatype(datatypes) => each(&|value| {
                let TermParts::Literal(literal) = value else {
                    return false;
                };
                datatypes.iter().any(|datatype| datatype.has(literal))
            }),
            Rule::Kind(kinds) => each(&|value| has_kind(value, kinds)),
            Rule::Range { limit, accepts } => each(&|value| {
                let TermParts::Literal(literal) = value else {
                    return false;
                };
                Value::new(literal).compare(limit).is_some_and(accepts)
            }),
            Rule::Length { least, most } => each(&|value| has_length(value, *least, *most)),
            Rule::Pattern(pattern) => self.all_match(values, pattern),
            Rule::SingleLine => each(&|value| {
                let breaks = |c| matches!(c, '\u{A}'..='\u{D}');
                !matches!(value, TermParts::Literal(literal) if literal.value().contains(breaks))
            }),
            Rule::LanguageIn(ranges) => each(&|value| language_in(value, ranges)),
            Rule::UniqueLanguage => self.unique_languages(values),
            Rule::In(allowed) => self.are_within(values, allowed),
            Rule::Has(wanted) => wanted.is_some_and(|it| values.binary_search(&it).is_ok()),
            Rule::ClassBelow(classes) => {
                let is_iri = |&it: &TermId| matches!(data.parts(it), TermParts::Iri(_));
                self.are_within(values, classes) && values.iter().all(is_iri)
            },
            Rule::Closed(allowed) => values.iter().all(|&value| {
                let mut rows = data.rows(Some(value), None, None);
                rows.all(|row| self.ticks.tick() && allowed.binary_search(&row.predicate).is_ok())
            }),
            Rule::Equals(path) => self.with_others(path, node, |_, others| values == others),
            Rule::Disjoint(path) => self.with_others(path, node, |it, others| {
                let mut values = values.iter();
                values.all(|value| it.ticks.tick() && others.binary_search(value).is_err())
            }),
            Rule::Within(path) => {
                self.with_others(path, node, |it, others| it.are_within(values, others))
            },
            Rule::Before { path, accepts } => self.is_before(values, path, node, *accepts),
            Rule::All(shapes) => self.every(values, |it, value| it.all_conform(shapes, value)),
            Rule::Any(shapes) => self.every(values, |it, value| it.any_conforms(shapes, value)),
            Rule::One(shapes) => self.every(values, |it, value| {
                let conforming = shapes.iter().filter(|&&shape| it.conforms(shape, value));
                conforming.count() == 1
            }),
            Rule::Not(shape) => self.every(values, |it, value| !it.conforms(*shape, value)),
            Rule::Some(shape) => {
                let mut values = values.iter();
                values.any(|&value| !self.ticks.tick() || self.conforms(*shape, value))
            },
            Rule::Qualified {
                shape,
                others,
                least,
                most,
            } => (*least..=*most).contains(&self.qualified_count(values, *shape, others)),
            Rule::Members(shape) => self.every(values, |it, value| {
                let members = it.members(value);
                members.is_some_and(|all| it.every(&all, |it, one| it.conforms(*shape, one)))
            }),
            Rule::ListLength { least, most } => self.every(values, |it, value| {
                let members = it.members(value);
                members.is_some_and(|members| (*least..=*most).contains(&members.len()))
            }),
            Rule::UniqueMembers(unique) => self.every(values, |it, value| {
                let mut seen = HashSet::new();
                let members = it.members(value);
                members.is_some_and(|members| {
                    let mut members = members.into_iter();
                    !unique || members.all(|member| it.ticks.tick() && seen.insert(member))
                })
            }),
            Rule::Reifiers {
                predicate,
                shape,
                required,
            } => self.every(values, |it, value| {
                let reifiers = it.reifiers(node, *predicate, value);
                !(reifiers.is_empty() && *required)
                    && it.every(&reifiers, |it, reifier| it.conforms(*shape, reifier))
            }),
        }
    }

    fn all_match(&mut self, values: &[TermId], pattern: &Pattern) -> bool {
        let data = self.quick.data;

        for &value in values {
            if !self.ticks.tick() {
                return false;
            }
            let matches = match data.parts(value) {
                TermParts::Iri(pieces) => {
                    self.text.clear();
                    self.text.extend(pieces);
                    pattern.match_str(&self.text)
                },
                TermParts::Literal(literal) => pattern.match_str(literal.value()),
                TermParts::Blank | TermParts::Triple(_) => false,
            };
            if !matches {
                return false;
            }
        }
        true
    }

    fn unique_languages(&mut self, values: &[TermId]) -> bool {
        let data = self.quick.data;
        let mut seen = HashSet::new();
        let values = values.iter().take_while(|_| self.ticks.tick());
        let mut literals = values.filter_map(|&value| data.literal(value));
        literals.all(|literal| {
            let language = literal.language().map(str::to_lowercase);
            language.is_none_or(|language| seen.insert((language, literal.direction())))
        })
    }

    fn qualified_count(&mut self, values: &[TermId], shape: usize, others: &[usize]) -> isize {
        let counts = |value: &&TermId| {
            self.ticks.tick()
                && self.conforms(shape, **value)
                && !self.any_conforms(others, **value)
        };
        values.iter().filter(counts).count() as isize
    }

    fn any_conforms(&mut self, shapes: &[usize], node: TermId) -> bool {
        shapes.iter().any(|&shape| self.conforms(shape, node))
    }

    fn with_others(
        &mut self,
        path: &'a Path,
        node: TermId,
        test: impl FnOnce(&mut Self, &[TermId]) -> bool,
    ) -> bool {
        let others = self.values(path, node);
        let holds = test(self, &others);
        self.give_back(others);
        holds
    }

    /// Both are in order.
    fn are_within(&mut self, values: &[TermId], all: &[TermId]) -> bool {
        let mut values = values.iter();
        values.all(|value| self.ticks.tick() && all.binary_search(value).is_ok())
    }

    /// Whether each value is in this order with each node that the path leads to.
    fn is_before(
        &mut self,
        values: &[TermId],
        path: &'a Path,
        node: TermId,
        accepts: fn(Ordering) -> bool,
    ) -> bool {
        let data = self.quick.data;
        let others = self.values(path, node);
        let mut read = |nodes: &[TermId]| -> Vec<Option<Value>> {
            let nodes = nodes.iter().take_while(|_| self.ticks.tick());
            nodes.map(|&it| data.literal(it).map(Value::new)).collect()
        };
        let (values, limits) = (read(values), read(&others));
        self.give_back(others);
        values.iter().all(|value| {
            limits.iter().all(|limit| {
                let pair = value.as_ref().zip(limit.as_ref());
                let order = pair.and_then(|(value, limit)| value.compare(limit));
                self.ticks.tick() && order.is_some_and(accepts)
            })
        })
    }

    /// The members of a list in their order, `None` if it is not a complete list.
    fn members(&mut self, list: TermId) -> Option<Vec<TermId>> {
        let names = &self.quick.data.names;
        let mut members = Vec::new();
        let mut seen = HashSet::new();
        let mut cell = list;
        while seen.insert(cell) {
            let first = self.only(cell, names.first)?;
            let rest = self.only(cell, names.rest)?;
            match (first, rest) {
                (None, None) => return (Some(cell) == names.nil).then_some(members),
                (Some(first), Some(rest)) => {
                    members.push(first);
                    cell = rest;
                },
                _ => return None,
            }
        }
        None
    }

    /// What a node has for a property, `None` if that is more than one.
    fn only(&mut self, node: TermId, property: Option<TermId>) -> Option<Option<TermId>> {
        let Some(property) = property else {
            return Some(None);
        };
        let mut found = self.buffer();
        self.step(node, property, false, &mut found);
        let first = found.first().copied();
        let only = found.iter().all(|it| Some(*it) == first);
        self.give_back(found);
        only.then_some(first)
    }

    fn reifiers(
        &mut self,
        subject: TermId,
        predicate: Option<TermId>,
        object: TermId,
    ) -> Vec<TermId> {
        let data = self.quick.data;
        let mut found = Vec::new();
        let triple = predicate.and_then(|it| data.read.triple_number([subject, it, object]));
        if let Some((triple, reifies)) = triple.zip(data.names.reifies) {
            self.step(triple, reifies, true, &mut found);
        }
        found
    }
}

fn has_kind(value: TermParts<'_>, kinds: &[NodeKind]) -> bool {
    use NodeKind::{BNode, BNodeOrIri, BNodeOrLit, Iri, IriOrLit, Lit, TripleTerm};
    kinds.iter().any(|kind| match value {
        TermParts::Iri(_) => matches!(kind, Iri | BNodeOrIri | IriOrLit),
        TermParts::Blank => matches!(kind, BNode | BNodeOrIri | BNodeOrLit),
        TermParts::Literal(_) => matches!(kind, Lit | BNodeOrLit | IriOrLit),
        TermParts::Triple(_) => *kind == TripleTerm,
    })
}

fn has_length(value: TermParts<'_>, least: usize, most: usize) -> bool {
    let length = match value {
        TermParts::Iri(pieces) => pieces.iter().map(|it| it.chars().count()).sum(),
        TermParts::Literal(literal) => literal.value().chars().count(),
        TermParts::Blank | TermParts::Triple(_) => return false,
    };
    (least..=most).contains(&length)
}

fn language_in(value: TermParts<'_>, ranges: &[String]) -> bool {
    let TermParts::Literal(literal) = value else {
        return false;
    };
    let language = literal.language().map(str::to_lowercase);
    language.is_some_and(|language| ranges.iter().any(|it| in_range(&language, it)))
}

fn in_range(language: &str, range: &str) -> bool {
    let rest = language.strip_prefix(range);
    range == "*" || rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
}
