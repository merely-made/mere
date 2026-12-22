//! Whether SHACL's layers and order give the same result as stratified evaluation.

use spargebra::term::NamedNodePattern;

use super::super::validate::dependency;
use super::super::{ValidatedRule, WORKING};
use super::{LowerError, Unit, unsupported};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Read {
    Presence,
    Absence,
}

/// `rules` are the admitted rules, in the order the units wrote them.
pub(super) fn check(units: &[Unit], rules: &[ValidatedRule]) -> Result<(), LowerError> {
    let mut rest = rules;
    let mut admitted = Vec::new();
    for unit in units {
        let (own, after) = rest.split_at(unit.rules.len());
        admitted.push(own);
        rest = after;
    }
    let reads: Vec<Vec<Option<Read>>> = units
        .iter()
        .zip(&admitted)
        .map(|(unit, rules)| {
            admitted
                .iter()
                .map(|from| read(unit, rules, from))
                .collect()
        })
        .collect();
    for (to, unit) in units.iter().enumerate() {
        for (from, source) in units.iter().enumerate() {
            let Some(read) = reads[to][from] else {
                continue;
            };
            let agrees = if source.layer != unit.layer {
                source.layer < unit.layer
            } else if unit.run_once {
                source.run_once && source.order < unit.order
            } else {
                read == Read::Presence
                    || source.run_once
                    || source.order < unit.order && settled(from, units, &reads)
            };
            if !agrees {
                return Err(unsupported(
                    &unit.id,
                    format!("its result depends on when {} runs", source.id),
                ));
            }
        }
    }
    Ok(())
}

fn read(unit: &Unit, rules: &[ValidatedRule], from: &[ValidatedRule]) -> Option<Read> {
    let heads: Vec<_> = from
        .iter()
        .flat_map(ValidatedRule::head)
        .filter(|head| {
            !matches!(&head.predicate, NamedNodePattern::NamedNode(name)
                if name.as_str().starts_with(WORKING))
        })
        .cloned()
        .collect();
    unit.rules
        .iter()
        .zip(rules)
        .filter_map(|(text, rule)| dependency(rule.body(), &heads, text.negated))
        .max()
        .map(|distance| {
            if distance == 0 {
                Read::Presence
            } else {
                Read::Absence
            }
        })
}

/// Whether one pass over the layer's earlier rules already gives this rule's whole result.
fn settled(unit: usize, units: &[Unit], reads: &[Vec<Option<Read>>]) -> bool {
    units.iter().enumerate().all(|(from, source)| {
        reads[unit][from].is_none()
            || source.layer < units[unit].layer
            || source.run_once
            || source.order < units[unit].order && settled(from, units, reads)
    })
}
