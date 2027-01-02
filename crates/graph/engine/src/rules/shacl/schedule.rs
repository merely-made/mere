// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! A barrier is a property of the SHACL program, not of the hashed RL text.
use super::*;
#[cfg(test)]
mod tests;
use crate::dataset::{DerivedFact, IndexedDataset};
use crate::rules::{
    Closure, EvalOptions, RuleEvalError, RuleGraphScope, RuleReplayContext, evaluate::scheduled,
};

#[derive(Debug, Clone)]
pub struct Program(Execution);
#[derive(Debug, Clone)]
enum Execution {
    Lowered(LoweredRules),
    Scheduled(Vec<Operation>),
}

impl Program {
    /// The equivalent ordinary rule set, only when the orders agree.
    pub fn lowered(&self) -> Option<&LoweredRules> {
        match &self.0 {
            Execution::Lowered(v) => Some(v),
            _ => None,
        }
    }
    /// Run once against the current graph.
    /// # Errors
    /// Fails on unsupported algebra, limits, cancellation or evaluation errors.
    pub fn evaluate(&self, data: &IndexedDataset) -> Result<Vec<DerivedFact>, RuleEvalError> {
        if let Some(flat) = self.lowered() {
            return crate::rules::evaluate(data, &flat.set);
        }
        self.replay(data, &EvalOptions::default(), &RuleReplayContext::capture())
    }
    /// Rebuild from the selected revision. Returning a new vector is deliberate:
    /// absence, temporary statements and ordering can invalidate an entire layer.
    /// # Errors
    /// As for [`Self::evaluate`], also for an invalid retained clock.
    pub fn replay(
        &self,
        data: &IndexedDataset,
        options: &EvalOptions,
        context: &RuleReplayContext,
    ) -> Result<Vec<DerivedFact>, RuleEvalError> {
        match &self.0 {
            Execution::Lowered(rules) => Ok(Closure::run(
                data,
                &rules.set,
                &RuleGraphScope::default(),
                options,
                Some(context),
            )?
            .facts()
            .collect()),
            Execution::Scheduled(ops) => scheduled::run(data, ops, options, context),
        }
    }
}

#[derive(Debug, Clone)]
pub(in crate::rules) struct Operation {
    pub layer: Decimal,
    pub order: Decimal,
    pub once: bool,
    pub name: NamedNode,
    pub targets: Option<Selector>,
    pub queries: Vec<Construct>,
    pub computed: Vec<Computed>,
}
#[derive(Debug, Clone)]
pub(in crate::rules) struct Selector {
    pub helpers: ValidatedRuleSet,
    pub focus: NamedNode,
}
#[derive(Debug, Clone)]
pub(in crate::rules) struct Computed {
    pub targets: Selector,
    pub path: NamedNode,
    pub values: Vec<Construct>,
    pub default: Option<Term>,
}

/// Compile a complete rule selection. Keep the fast stratified plan whenever
/// it is equivalent; otherwise retain the layer, order and focus barriers.
/// # Errors
/// Reports a SHACL failure or an unsupported expression before evaluation.
pub fn compile(graph: &Graph, sets: &[NamedNode]) -> Result<Program, LowerError> {
    match lower(graph, sets) {
        Ok(flat) => return Ok(Program(Execution::Lowered(flat))),
        Err(e @ LowerError::Failure { .. }) => return Err(e),
        Err(LowerError::Unsupported { .. }) => {},
    }
    let shapes = Shapes(graph);
    let mut ops = Vec::new();
    for (i, id) in shapes.rules(sets)?.into_iter().enumerate() {
        if shapes.flag(&id, "deactivated")? {
            continue;
        }
        let linked = shapes.subjects(&sh("rule"), &id.clone().into());
        let targets = if linked.is_empty() {
            None
        } else {
            Some(selector(&shapes, &id, &linked, i, true)?)
        };
        let queries = match construct(&shapes, &id)? {
            Some(q) => vec![q],
            None => triple_queries(&shapes, &id, i, targets.is_some())?,
        };
        let mut computed = vec![];
        for p in shapes.objects(&id, &sh("expectedPredicate")) {
            let Term::NamedNode(path) = p else {
                return Err(failure(&id, "expected predicate must be an IRI"));
            };
            for property in shapes.subjects(&sh("path"), &path.clone().into()) {
                if shapes.flag(&property, "deactivated")? {
                    continue;
                }
                let mut owners = shapes.subjects(&sh("property"), &property.clone().into());
                owners.push(property.clone());
                let targets = selector(&shapes, &property, &owners, i, false)?;
                let mut values = vec![];
                for expr in shapes.objects(&property, &sh("values")) {
                    let mut body = QueryExpression::Bgp { patterns: vec![] };
                    let value = expression(&shapes, &property, &expr, &mut body, &mut 0, 0)?;
                    let out = Variable::new_unchecked("value");
                    values.push(Construct {
                        template: vec![
                            triple(Variable::new_unchecked("this"), path.clone(), out.clone())
                                .into(),
                        ],
                        pattern: QueryExpression::Extend {
                            inner: Box::new(body),
                            variable: out,
                            expression: value,
                        },
                    })
                }
                let default = shapes.one(&property, "defaultValue")?;
                computed.push(Computed {
                    targets,
                    path: path.clone(),
                    values,
                    default,
                });
            }
        }
        ops.push(Operation {
            layer: shapes.number(&id, "layer")?,
            order: shapes.number(&id, "order")?,
            once: shapes.flag(&id, "runOnce")?,
            name: match &id {
                NamedOrBlankNode::NamedNode(n) => n.clone(),
                _ => NamedNode::new_unchecked(format!("urn:mere:shacl:rule:{i}")),
            },
            targets,
            queries,
            computed,
        });
    }
    ops.sort_by_key(|op| (op.layer, op.order));
    Ok(Program(Execution::Scheduled(ops)))
}

// Use the very same target, subclass and condition lowering as an ordinary
// pack, but expose the focus solutions to the scheduler instead of joining
// all targets into one query (which would give a shared LIMIT).
fn selector(
    shapes: &Shapes<'_>,
    id: &NamedOrBlankNode,
    linked: &[NamedOrBlankNode],
    i: usize,
    conditions: bool,
) -> Result<Selector, LowerError> {
    let refuse = |why: String| unsupported(id, why);
    let mut lowering = Lowering::new(i);
    let mut targets = vec![];
    for shape in linked {
        if !shapes.flag(shape, "deactivated")? {
            targets.extend(lowering.targets(shapes, shape).map_err(refuse)?);
        }
    }
    if conditions {
        for condition in shapes.objects(id, &sh("condition")) {
            let condition = node(id, condition)?;
            targets = cross(
                targets,
                &lowering
                    .condition_shape(shapes, &condition)
                    .map_err(refuse)?,
            );
        }
    }
    let focus = lowering.working("focus");
    lowering
        .derive(
            &triple(
                focus.clone(),
                focus.clone(),
                Variable::new_unchecked("this"),
            ),
            targets,
        )
        .map_err(refuse)?;
    let text: String = lowering
        .helpers
        .into_iter()
        .map(|h| {
            RuleText {
                name: None,
                heads: vec![h.head],
                items: h.items,
                ground: false,
                negated: h.negated,
            }
            .text()
        })
        .collect();
    let helpers = crate::rules::admit_with_limit(&text, None, usize::MAX)
        .map_err(|e| refuse(e.to_string()))?;
    Ok(Selector { helpers, focus })
}
fn triple_queries(
    shapes: &Shapes<'_>,
    id: &NamedOrBlankNode,
    i: usize,
    linked: bool,
) -> Result<Vec<Construct>, LowerError> {
    let mut lowering = Lowering::new(i);
    let this = Variable::new_unchecked("this");
    let (heads, branches) = triple_rule(&mut lowering, shapes, id, linked.then_some(&this))?;
    if !lowering.helpers.is_empty() {
        return Err(unsupported(
            id,
            "a recursive triple expression in an ordered group",
        ));
    }
    let mut queries = vec![];
    for (head, branch) in heads.into_iter().zip(branches) {
        if !branch.merges.is_empty() {
            return Err(unsupported(id, "unresolved triple expression"));
        }
        let mut pattern = QueryExpression::Bgp { patterns: vec![] };
        for item in branch.items {
            match item {
                Item::Triple(t) => append(&mut pattern, QueryExpression::Bgp { patterns: vec![t] }),
                Item::Set(variable, expression) => {
                    pattern = QueryExpression::Extend {
                        inner: Box::new(pattern),
                        variable,
                        expression,
                    }
                },
                Item::Filter(expr) => {
                    pattern = QueryExpression::Filter {
                        inner: Box::new(pattern),
                        expr,
                    }
                },
                _ => return Err(unsupported(id, "a grouped triple expression")),
            }
        }
        queries.push(Construct {
            template: vec![head],
            pattern,
        })
    }
    Ok(queries)
}
fn append(body: &mut QueryExpression, other: QueryExpression) {
    let left = std::mem::take(body);
    *body = QueryExpression::Join {
        left: Box::new(left),
        right: Box::new(other),
    }
}

// Compile arithmetic over path values to the ordinary SPARQL algebra. Values
// are terms throughout; SPARQL performs promotion and rejects type errors.
fn expression(
    shapes: &Shapes<'_>,
    id: &NamedOrBlankNode,
    t: &Term,
    body: &mut QueryExpression,
    next: &mut usize,
    depth: usize,
) -> Result<Expression, LowerError> {
    let refuse = || unsupported(id, "unsupported computed value expression");
    if depth >= 64 {
        return Err(refuse());
    }
    let node = match t {
        Term::Literal(l) => return Ok(Expression::Literal(l.clone())),
        Term::NamedNode(n) if n == &sh("this") => {
            return Ok(Expression::Variable(Variable::new_unchecked("this")));
        },
        Term::NamedNode(n) => return Ok(Expression::NamedNode(n.clone())),
        Term::BlankNode(b) => NamedOrBlankNode::from(b.clone()),
        _ => return Err(refuse()),
    };
    let mut parts = shapes.0.triples_for_subject(&node);
    let arc = parts.next().ok_or_else(refuse)?;
    if parts.next().is_some() {
        return Err(refuse());
    }
    let arg = arc.object;
    if arc.predicate.as_str() == "http://www.w3.org/ns/shacl-node-expr#pathValues" {
        *next += 1;
        let v = Variable::new_unchecked(format!("v{next}"));
        let path = shape::property_path(shapes, &arg).map_err(|e| unsupported(id, e))?;
        append(
            body,
            QueryExpression::Path {
                subject: Variable::new_unchecked("this").into(),
                path,
                object: v.clone().into(),
            },
        );
        return Ok(Expression::Variable(v));
    }
    let args = shapes.list(&arg).ok_or_else(refuse)?;
    let [l, r] = args.as_slice() else {
        return Err(refuse());
    };
    let l = expression(shapes, id, l, body, next, depth + 1)?;
    let r = expression(shapes, id, r, body, next, depth + 1)?;
    Ok(
        match arc
            .predicate
            .as_str()
            .strip_prefix("http://www.w3.org/ns/sparql#")
        {
            Some("multiply") => Expression::FunctionCall(op::MULTIPLY, vec![l, r]),
            Some("divide") => Expression::FunctionCall(op::DIVIDE, vec![l, r]),
            Some("add") => Expression::FunctionCall(op::ADD, vec![l, r]),
            Some("subtract") => Expression::FunctionCall(op::SUBTRACT, vec![l, r]),
            _ => return Err(refuse()),
        },
    )
}

/// A complete inference result for a saved input revision. Keep `context` with the
/// input and rule selection, never with just the resulting triples.
pub struct Inference<'a> {
    program: &'a Program,
    context: RuleReplayContext,
    facts: Vec<DerivedFact>,
}

impl Program {
    /// Start tracking results and their supports.
    /// # Errors
    /// As for [`Self::replay`]. An incomplete run returns no inference.
    pub fn start(
        &self,
        data: &IndexedDataset,
        options: &EvalOptions,
        context: RuleReplayContext,
    ) -> Result<Inference<'_>, RuleEvalError> {
        let facts = self.replay(data, options, &context)?;
        Ok(Inference {
            program: self,
            context,
            facts,
        })
    }
}
impl Inference<'_> {
    pub fn context(&self) -> &RuleReplayContext {
        &self.context
    }
    pub fn facts(&self) -> &[DerivedFact] {
        &self.facts
    }

    /// Replace the whole ordered result from an edited input. Return the graph
    /// delta even if the only change was to the support for a retained fact.
    /// # Errors
    /// As for [`Program::replay`]. Leave the previous facts and clock intact.
    pub fn refresh(
        &mut self,
        data: &IndexedDataset,
        options: &EvalOptions,
        context: RuleReplayContext,
    ) -> Result<crate::rules::Changes, RuleEvalError> {
        use std::collections::HashSet;
        let next = self.program.replay(data, options, &context)?;
        let before: HashSet<_> = self.facts.iter().map(|f| &f.quad).collect();
        let after: HashSet<_> = next.iter().map(|f| &f.quad).collect();
        let mut changes = crate::rules::Changes {
            added: after.difference(&before).copied().cloned().collect(),
            removed: before.difference(&after).copied().cloned().collect(),
        };
        changes.added.sort_by_cached_key(ToString::to_string);
        changes.removed.sort_by_cached_key(ToString::to_string);
        self.facts = next;
        self.context = context;
        Ok(changes)
    }
}
