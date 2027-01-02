//! SHACL 1.2 inference rules lowered into SPARQL 1.2 RL rules, so both run in one evaluator.
//!
//! SHACL runs layers of rules in order, each to a fixed point; a rule set here is stratified by
//! what its rules read. `order` admits a set only where the two readings must agree.

mod body;
mod expression;
mod graph;
mod order;
pub(in crate::rules) mod schedule;
mod shape;
pub use schedule::{Inference, Program, compile};
mod substitute;
mod text;

use std::collections::BTreeSet;

use oxrdf::{Graph, NamedNode, NamedOrBlankNode, Term, Variable};
use oxsdatatypes::Decimal;
use spargebra::algebra::{Expression, QueryExpression};
use spargebra::term::{NamedNodePattern, TermPattern, TripleTemplate};
use spargebra::vocab::sparql as op;
use spargebra::{Query, SparqlParser};

use super::{RuleError, ValidatedRuleSet};
use body::{Branch, Branches, Item, Lowering, cross, item, triple};
pub(in crate::rules) use graph::sh;
use graph::{Shapes, node};
use substitute::{ABSENT, Substitution, substitute_pattern, substitute_template};
use text::RuleText;

pub(in crate::rules) const SHACL_BASE_GRAPH: &str = "urn:graph:base";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LowerError {
    /// SHACL itself requires a failure here.
    Failure { rule: String, reason: String },
    /// Valid SHACL that has no equal in the rule language.
    Unsupported { rule: String, reason: String },
}

impl std::fmt::Display for LowerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Failure { rule, reason } => write!(f, "SHACL rule {rule} fails: {reason}"),
            Self::Unsupported { rule, reason } => {
                write!(f, "SHACL rule {rule} cannot be lowered: {reason}")
            },
        }
    }
}

impl std::error::Error for LowerError {}

fn failure(rule: &NamedOrBlankNode, reason: impl Into<String>) -> LowerError {
    LowerError::Failure {
        rule: rule.to_string(),
        reason: reason.into(),
    }
}

fn unsupported(rule: &NamedOrBlankNode, reason: impl Into<String>) -> LowerError {
    LowerError::Unsupported {
        rule: rule.to_string(),
        reason: reason.into(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoweredRules {
    /// The SPARQL 1.2 RL text, as a rules pack would carry it.
    pub source: String,
    pub set: ValidatedRuleSet,
}

/// One SHACL rule and the rules it became.
struct Unit {
    id: NamedOrBlankNode,
    layer: Decimal,
    order: Decimal,
    run_once: bool,
    rules: Vec<RuleText>,
}

/// Lowers the rules of the named rule sets, or every rule in the graph when `sets` is empty.
/// # Errors
/// A required SHACL failure or a rule selection without equivalent RL text.
/// Use [`compile`] for rule sets requiring SHACL execution order.
pub fn lower(shapes: &Graph, sets: &[NamedNode]) -> Result<LoweredRules, LowerError> {
    let shapes = Shapes(shapes);
    let mut units = Vec::new();
    for (index, id) in shapes.rules(sets)?.into_iter().enumerate() {
        if !shapes.flag(&id, "deactivated")? {
            units.extend(unit(&shapes, id, index)?);
        }
    }
    let source: String = units
        .iter()
        .flat_map(|unit| &unit.rules)
        .map(RuleText::text)
        .collect();
    let set = super::admit_with_limit(&source, None, usize::MAX).map_err(|error| {
        LowerError::Unsupported {
            rule: "set".into(),
            reason: match error {
                RuleError::Unstratified => "a rule reads the absence of what it infers".into(),
                error => error.to_string(),
            },
        }
    })?;
    order::check(&units, set.rules())?;
    Ok(LoweredRules { source, set })
}

fn unit(
    shapes: &Shapes<'_>,
    id: NamedOrBlankNode,
    index: usize,
) -> Result<Option<Unit>, LowerError> {
    let refuse = |reason: String| unsupported(&id, reason);
    if !shapes.objects(&id, &sh("expectedPredicate")).is_empty() {
        return Err(refuse("sh:expectedPredicate".into()));
    }
    let mut unit = Unit {
        layer: shapes.number(&id, "layer")?,
        order: shapes.number(&id, "order")?,
        run_once: shapes.flag(&id, "runOnce")?,
        rules: Vec::new(),
        id: id.clone(),
    };
    let linked = shapes.subjects(&sh("rule"), &id.clone().into());
    let mut lowering = Lowering::new(index);
    let this = Variable::new_unchecked("this");
    let mut seed = Branch::default();
    if !linked.is_empty() {
        let mut targets = Branches::new();
        for shape in &linked {
            if !shapes.flag(shape, "deactivated")? {
                targets.extend(lowering.targets(shapes, shape).map_err(refuse)?);
            }
        }
        for condition in shapes.objects(&id, &sh("condition")) {
            let condition = node(&id, condition)?;
            let conforms = lowering
                .condition_shape(shapes, &condition)
                .map_err(refuse)?;
            targets = cross(targets, &conforms);
        }
        let focus = lowering.working("focus");
        let head = triple(focus.clone(), focus, this.clone());
        seed = item([Item::Triple(head.clone())]);
        lowering.derive(&head, targets).map_err(refuse)?;
    }
    let focus = (!linked.is_empty()).then_some(&this);
    let query = construct(shapes, &id)?;
    let (heads, branches, ground) = match query {
        Some(query) => sparql(&mut lowering, &id, query, focus, unit.run_once)?,
        None => {
            let (heads, branches) = triple_rule(&mut lowering, shapes, &id, focus)?;
            for (head, branch) in heads.into_iter().zip(branches) {
                push(
                    &mut unit,
                    vec![head],
                    cross(vec![seed.clone()], &[branch]),
                    false,
                )?;
            }
            (Vec::new(), Vec::new(), false)
        },
    };
    push(&mut unit, heads, cross(vec![seed], &branches), ground)?;
    for helper in lowering.helpers {
        let rule = RuleText {
            name: None,
            heads: vec![helper.head],
            items: helper.items,
            ground: false,
            negated: helper.negated,
        };
        unit.rules.push(rule);
    }
    Ok(Some(unit))
}

fn push(
    unit: &mut Unit,
    heads: Vec<TripleTemplate>,
    branches: Branches,
    ground: bool,
) -> Result<(), LowerError> {
    let name = match &unit.id {
        NamedOrBlankNode::NamedNode(name) => Some(name.clone()),
        NamedOrBlankNode::BlankNode(_) => None,
    };
    for branch in branches {
        let rules = branch
            .settle(heads.clone())
            .and_then(|settled| match settled {
                Some((heads, items)) => text::rules(name.clone(), heads, items, ground),
                None => Ok(Vec::new()),
            })
            .map_err(|reason| unsupported(&unit.id, reason))?;
        unit.rules.extend(rules);
    }
    Ok(())
}

#[derive(Clone, Debug)]
pub(in crate::rules) struct Construct {
    pub template: Vec<TripleTemplate>,
    pub pattern: QueryExpression,
}

/// The rule's query with its template parameters in place, or `None` for a triple rule.
fn construct(shapes: &Shapes<'_>, id: &NamedOrBlankNode) -> Result<Option<Construct>, LowerError> {
    let types = shapes.objects(id, &oxrdf::vocab::rdf::TYPE);
    let mut parameters = Substitution::new();
    let owner = if shapes.is_a(id, sh("SPARQLRule").clone()) {
        id.clone()
    } else if let Some(template) = types
        .iter()
        .flat_map(|class| shapes.superclasses(class))
        .filter_map(|class| NamedOrBlankNode::try_from(class).ok())
        .find(|class| shapes.is_a(class, sh("SPARQLRuleTemplate").clone()))
    {
        parameters = arguments(shapes, id, &template)?;
        template
    } else if shapes.is_a(id, sh("TripleRule").clone()) {
        return Ok(None);
    } else {
        return Err(failure(id, "has no rule type this engine runs"));
    };
    let Some(Term::Literal(text)) = shapes.one(&owner, "construct")? else {
        return Err(failure(id, "has no sh:construct text"));
    };
    let source = format!("{}{}", shapes.prologue(&owner)?, text.value());
    let query = SparqlParser::new()
        .parse_query(&source)
        .map_err(|error| failure(id, error.to_string()))?;
    let Query::Construct(spargebra::query::ConstructQuery {
        template,
        expression: pattern,
        dataset: None,
        ..
    }) = query
    else {
        return Err(failure(id, "sh:construct is not a plain CONSTRUCT query"));
    };
    let pattern = match pattern {
        QueryExpression::Project { inner, .. } => *inner,
        pattern => pattern,
    };
    Ok(Some(Construct {
        template: template
            .iter()
            .filter_map(|triple| substitute_template(triple, &parameters))
            .collect(),
        pattern: substitute_pattern(&pattern, &parameters)
            .map_err(|reason| unsupported(id, reason))?,
    }))
}

fn arguments(
    shapes: &Shapes<'_>,
    id: &NamedOrBlankNode,
    template: &NamedOrBlankNode,
) -> Result<Substitution, LowerError> {
    let mut found = Substitution::new();
    for (index, parameter) in shapes
        .objects(template, &sh("parameter"))
        .into_iter()
        .enumerate()
    {
        let parameter = node(template, parameter)?;
        let Some(Term::NamedNode(path)) = shapes.one(&parameter, "path")? else {
            return Err(failure(template, "has a parameter without an IRI path"));
        };
        let name = path
            .as_str()
            .rsplit(['#', '/', ':'])
            .next()
            .unwrap_or_default();
        let name = Variable::new(name.to_owned())
            .map_err(|_| failure(template, "has an unusable parameter name"))?;
        let value = match shapes.objects(id, &path).as_slice() {
            [value] => shape::constant(value).map_err(|reason| unsupported(id, reason))?,
            [] if shapes.flag(&parameter, "optional")? => {
                Variable::new_unchecked(format!("{ABSENT}{index}")).into()
            },
            [] => return Err(failure(id, format!("has no value for {path}"))),
            _ => return Err(failure(id, format!("has several values for {path}"))),
        };
        found.insert(name, value);
    }
    Ok(found)
}

fn sparql(
    lowering: &mut Lowering,
    id: &NamedOrBlankNode,
    query: Construct,
    focus: Option<&Variable>,
    run_once: bool,
) -> Result<(Vec<TripleTemplate>, Branches, bool), LowerError> {
    let refuse = |reason: String| unsupported(id, reason);
    if query.template.iter().any(|triple| {
        matches!(&triple.predicate, NamedNodePattern::NamedNode(name) if *name == sh("tempTriple"))
    }) {
        return Err(refuse("sh:tempTriple".into()));
    }
    let blank = query.template.iter().any(super::validate::allocates_blank);
    lowering.allocates = blank || allocates(&query.pattern);
    if lowering.allocates && !run_once {
        return Err(refuse("it creates new nodes and is not sh:runOnce".into()));
    }
    let (pattern, ground) = match &query.pattern {
        QueryExpression::Graph {
            name: NamedNodePattern::NamedNode(name),
            inner,
        } if name.as_str() == SHACL_BASE_GRAPH && focus.is_none() => (inner.as_ref(), true),
        pattern => (pattern, false),
    };
    let outer: BTreeSet<_> = focus.into_iter().cloned().collect();
    let branches = lowering.pattern(pattern, &outer).map_err(refuse)?;
    if ground && !lowering.helpers.is_empty() {
        return Err(refuse("a repeated path over the base graph".into()));
    }
    Ok((query.template, branches, ground))
}

fn allocates(pattern: &QueryExpression) -> bool {
    match pattern {
        QueryExpression::Extend {
            inner, expression, ..
        }
        | QueryExpression::Filter {
            inner,
            expr: expression,
        } => allocates(inner) || new_term(expression),
        QueryExpression::Join { left, right } | QueryExpression::Union { left, right } => {
            allocates(left) || allocates(right)
        },
        QueryExpression::Project { inner, .. }
        | QueryExpression::Distinct { inner }
        | QueryExpression::Reduced { inner }
        | QueryExpression::Graph { inner, .. } => allocates(inner),
        _ => false,
    }
}

fn new_term(expression: &Expression) -> bool {
    let mut found = false;
    substitute::visit(expression, &mut |part| {
        found |= matches!(
            part,
            Expression::FunctionCall(f, _) if [op::BNODE,op::RAND,op::STRUUID,op::UUID].contains(f)
        );
    });
    found
}

fn triple_rule(
    lowering: &mut Lowering,
    shapes: &Shapes<'_>,
    id: &NamedOrBlankNode,
    focus: Option<&Variable>,
) -> Result<(Vec<TripleTemplate>, Branches), LowerError> {
    let mut parts = Vec::new();
    for name in ["subject", "predicate", "object"] {
        parts.push(match shapes.one(id, name)? {
            Some(expression) => lowering.outputs(shapes, id, &expression, focus)?,
            None => focus
                .map(|focus| (Branch::default(), TermPattern::from(focus.clone())))
                .into_iter()
                .collect(),
        });
    }
    let mut heads = Vec::new();
    let mut branches = Branches::new();
    for (subject_branch, subject) in &parts[0] {
        for (predicate_branch, predicate) in &parts[1] {
            for (object_branch, object) in &parts[2] {
                let predicate = match predicate {
                    TermPattern::NamedNode(name) => NamedNodePattern::from(name.clone()),
                    TermPattern::Variable(name) => name.clone().into(),
                    _ => continue,
                };
                if matches!(subject, TermPattern::Literal(_)) {
                    continue;
                }
                heads.push(triple(subject.clone(), predicate, object.clone()).into());
                let found = cross(
                    vec![subject_branch.clone()],
                    std::slice::from_ref(predicate_branch),
                );
                branches.extend(cross(found, std::slice::from_ref(object_branch)));
            }
        }
    }
    Ok((heads, branches))
}
