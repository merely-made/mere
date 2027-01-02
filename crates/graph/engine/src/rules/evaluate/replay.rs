use std::collections::HashSet;
use std::sync::Arc;

use oxrdf::{BlankNode, Literal, NamedNode, Term, vocab::xsd};
use serde::{Deserialize, Serialize};
use spareval::QueryEvaluator;
use spargebra::algebra::{Expression, QueryExpression};
use spargebra::vocab::sparql as op;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

use super::RuleEvalError;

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
        Ok((seed, Literal::new_typed_unchecked(lexical, xsd::DATE_TIME)))
    }
}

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
            *expression = Expression::FunctionCall(name, std::mem::take(arguments));
        });
        let mut evaluator = QueryEvaluator::new();
        for (name, function, id) in generators {
            let now = self.now.clone();
            let blanks = self.blanks.clone();
            let mapping_id = self.mapping_id;
            evaluator = evaluator.with_custom_function(name, move |args| {
                let args: Vec<Term> = args.iter().cloned().map(Term::from).collect();
                generate(&function, &args, id, mapping_id, &now, &blanks).map(Into::into)
            });
        }
        (expression, evaluator)
    }
}

fn generate(
    function: &NamedNode,
    args: &[Term],
    id: Uuid,
    mapping_id: Uuid,
    now: &Literal,
    blanks: &HashSet<BlankNode>,
) -> Option<Term> {
    match (function, args) {
        (f, []) if *f == op::NOW => Some(now.clone().into()),
        (f, []) if *f == op::UUID || *f == op::STRUUID => {
            let id = uuid::Builder::from_random_bytes(*id.as_bytes()).into_uuid();
            Some(if *function == op::UUID {
                NamedNode::new_unchecked(format!("urn:uuid:{id}")).into()
            } else {
                Literal::from(id.to_string()).into()
            })
        },
        (f, []) if *f == op::RAND => {
            let hash = id.as_u128();
            let bits = ((hash >> 80) << 5) | (hash & 31);
            Some(Literal::from((bits as f64) * (1.0 / 9_007_199_254_740_992.0)).into())
        },
        (f, []) if *f == op::BNODE => Some(fresh_blank(id, blanks).into()),
        (f, [Term::Literal(value)]) if *f == op::BNODE && value.datatype() == &xsd::STRING => {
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

fn volatile(function: &NamedNode) -> bool {
    [op::NOW, op::UUID, op::STRUUID, op::BNODE, op::RAND].contains(function)
}

pub(super) fn requires_replay(pattern: &QueryExpression) -> bool {
    match pattern {
        QueryExpression::Join { left, right } => requires_replay(left) || requires_replay(right),
        QueryExpression::Graph { inner, .. } | QueryExpression::Group { inner, .. } => {
            requires_replay(inner)
        },
        QueryExpression::Extend {
            expression, inner, ..
        }
        | QueryExpression::Filter {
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
        Or(a, b) | And(a, b) => {
            visit(a, visit_node);
            visit(b, visit_node);
        },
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
