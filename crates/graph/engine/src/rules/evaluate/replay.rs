// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use std::collections::HashSet;
use std::sync::Arc;

use oxrdf::{BlankNode, Literal, NamedNode, Term, vocab::xsd};
use serde::{Deserialize, Serialize};
use spareval::QueryEvaluator;
use spargebra::algebra::{Expression, Function, GraphPattern};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

use super::RuleEvalError;

/// The versioned clock and entropy inputs for a pinned rule evaluation.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "version", deny_unknown_fields)]
pub enum RuleReplayContext {
    #[serde(rename = "1")]
    V1 {
        unix_seconds: i64,
        nanoseconds: u32,
        seed: Uuid,
    },
}

impl RuleReplayContext {
    /// Capture the host clock and a fresh random generator seed.
    pub fn capture() -> Self {
        let elapsed = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH);
        let nanos = match elapsed {
            Ok(duration) => duration.as_nanos() as i128,
            Err(error) => -(error.duration().as_nanos() as i128),
        };
        Self::V1 {
            unix_seconds: i64::try_from(nanos.div_euclid(1_000_000_000))
                .expect("the system clock fits i64 seconds"),
            nanoseconds: u32::try_from(nanos.rem_euclid(1_000_000_000))
                .expect("a fractional second"),
            seed: Uuid::new_v4(),
        }
    }

    pub(super) fn clock(&self) -> Result<(Uuid, Literal), RuleEvalError> {
        let Self::V1 {
            unix_seconds,
            nanoseconds,
            seed,
        } = *self;
        if nanoseconds >= 1_000_000_000 {
            return Err(RuleEvalError::InvalidReplayTime);
        }
        let nanos = i128::from(unix_seconds) * 1_000_000_000 + i128::from(nanoseconds);
        let lexical = OffsetDateTime::from_unix_timestamp_nanos(nanos)
            .ok()
            .and_then(|time| time.format(&Rfc3339).ok())
            .ok_or(RuleEvalError::InvalidReplayTime)?;
        Ok((seed, Literal::new_typed_literal(lexical, xsd::DATE_TIME)))
    }
}

/// A version-1 namespace at one node of the checked rule algebra.
#[derive(Clone)]
pub(super) struct Site<'a> {
    id: Uuid,
    mapping_scope: Uuid,
    mapping_id: Uuid,
    now: &'a Literal,
    blanks: &'a Arc<HashSet<BlankNode>>,
}

impl<'a> Site<'a> {
    pub fn new(
        seed: Uuid,
        now: &'a Literal,
        blanks: &'a Arc<HashSet<BlankNode>>,
        digest: &str,
        rule_index: usize,
    ) -> Self {
        let id = Uuid::new_v5(
            &seed,
            format!("mere-rule-replay/v1/{digest}/{rule_index}").as_bytes(),
        );
        Self {
            id,
            mapping_scope: id,
            mapping_id: id,
            now,
            blanks,
        }
    }

    pub fn step(&self, branch: u8) -> Self {
        Self {
            id: Uuid::new_v5(&self.id, &[branch]),
            ..self.clone()
        }
    }

    pub fn mapping(&self, key: &str, occurrence: u64, blank_mapping: &mut Option<Uuid>) -> Self {
        let id = Uuid::new_v5(&self.id, key.as_bytes());
        // FILTER and SET carry the same row forward. Keeping its blank-node
        // identity lets several expressions reuse a labeled blank node.
        let mapping_id = *blank_mapping.get_or_insert_with(|| {
            let mapping = Uuid::new_v5(&self.mapping_scope, key.as_bytes());
            Uuid::new_v5(&mapping, &occurrence.to_be_bytes())
        });
        Self {
            id: Uuid::new_v5(&id, &occurrence.to_be_bytes()),
            mapping_id,
            ..self.clone()
        }
    }

    pub fn nested(&self) -> Self {
        Self {
            mapping_scope: self.id,
            ..self.clone()
        }
    }

    pub fn expression(&self, expression: &Expression) -> (Expression, QueryEvaluator) {
        let mut expression = expression.clone();
        let mut generators = Vec::new();
        visit(&mut expression, &mut |expression| {
            let Expression::FunctionCall(function, arguments) = expression else {
                return;
            };
            if !volatile(function) {
                return;
            }
            let index = u64::try_from(generators.len()).expect("expression call count fits u64");
            let id = Uuid::new_v5(&self.id, &index.to_be_bytes());
            let name = NamedNode::new_unchecked(format!("urn:mere:rule-replay:{id}"));
            generators.push((name.clone(), function.clone(), id));
            *expression =
                Expression::FunctionCall(Function::Custom(name), std::mem::take(arguments));
        });
        let mut evaluator = QueryEvaluator::new();
        for (name, function, id) in generators {
            let now = self.now.clone();
            let blanks = self.blanks.clone();
            let mapping_id = self.mapping_id;
            evaluator = evaluator.with_custom_function(name, move |args| {
                generate(&function, args, id, mapping_id, &now, &blanks)
            });
        }
        (expression, evaluator)
    }
}

fn generate(
    function: &Function,
    args: &[Term],
    id: Uuid,
    mapping_id: Uuid,
    now: &Literal,
    blanks: &HashSet<BlankNode>,
) -> Option<Term> {
    match (function, args) {
        (Function::Now, []) => Some(now.clone().into()),
        (Function::Uuid | Function::StrUuid, []) => {
            let id = uuid::Builder::from_random_bytes(*id.as_bytes()).into_uuid();
            Some(if matches!(function, Function::Uuid) {
                NamedNode::new_unchecked(format!("urn:uuid:{id}")).into()
            } else {
                Literal::from(id.to_string()).into()
            })
        },
        (Function::Rand, []) => {
            let hash = id.as_u128();
            // Use 53 bits outside the fixed UUID version and variant fields.
            let bits = ((hash >> 80) << 5) | (hash & 31);
            Some(Literal::from((bits as f64) * (1.0 / 9_007_199_254_740_992.0)).into())
        },
        (Function::BNode, []) => Some(fresh_blank(id, blanks).into()),
        (Function::BNode, [Term::Literal(value)]) if value.datatype() == xsd::STRING => {
            // SPARQL's string key identifies a blank node only within this
            // solution mapping. It need not be a syntactically valid RDF label.
            Some(fresh_blank(Uuid::new_v5(&mapping_id, value.value().as_bytes()), blanks).into())
        },
        _ => None,
    }
}

fn fresh_blank(id: Uuid, blanks: &HashSet<BlankNode>) -> BlankNode {
    (0_u64..)
        .find_map(|salt| {
            let id = Uuid::new_v5(&id, &salt.to_be_bytes());
            let node = BlankNode::new_unchecked(format!("replay{}", id.simple()));
            (!blanks.contains(&node)).then_some(node)
        })
        .expect("a fresh replay blank node")
}

fn volatile(function: &Function) -> bool {
    matches!(
        function,
        Function::Now | Function::Uuid | Function::StrUuid | Function::BNode | Function::Rand
    )
}

pub(super) fn requires_replay(pattern: &GraphPattern) -> bool {
    match pattern {
        GraphPattern::Join { left, right } => requires_replay(left) || requires_replay(right),
        GraphPattern::Graph { inner, .. } | GraphPattern::Group { inner, .. } => {
            requires_replay(inner)
        },
        GraphPattern::Extend {
            expression, inner, ..
        }
        | GraphPattern::Filter {
            expr: expression,
            inner,
        } => expression_requires_replay(expression) || requires_replay(inner),
        _ => false,
    }
}

fn expression_requires_replay(expression: &Expression) -> bool {
    let mut found = false;
    visit(&mut expression.clone(), &mut |expr| match expr {
        Expression::FunctionCall(function, _) => found |= volatile(function),
        Expression::Exists(pattern) => found |= requires_replay(pattern),
        _ => {},
    });
    found
}

fn visit(expression: &mut Expression, visit_node: &mut impl FnMut(&mut Expression)) {
    use Expression::*;
    match expression {
        Or(a, b)
        | And(a, b)
        | Equal(a, b)
        | SameTerm(a, b)
        | Greater(a, b)
        | GreaterOrEqual(a, b)
        | Less(a, b)
        | LessOrEqual(a, b)
        | Add(a, b)
        | Subtract(a, b)
        | Multiply(a, b)
        | Divide(a, b) => {
            visit(a, visit_node);
            visit(b, visit_node);
        },
        UnaryPlus(a) | UnaryMinus(a) | Not(a) => visit(a, visit_node),
        In(term, list) => {
            visit(term, visit_node);
            for expression in list {
                visit(expression, visit_node);
            }
        },
        FunctionCall(_, list) | Coalesce(list) => {
            for expression in list {
                visit(expression, visit_node);
            }
        },
        If(condition, yes, no) => {
            visit(condition, visit_node);
            visit(yes, visit_node);
            visit(no, visit_node);
        },
        NamedNode(_) | Literal(_) | Variable(_) | Exists(_) | Bound(_) => {},
    }
    visit_node(expression);
}
