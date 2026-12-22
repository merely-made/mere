//! The node expressions a triple rule may use: constants, lists, path values, class instances
//! and a count of path values.

use oxrdf::vocab::rdf;
use oxrdf::{NamedOrBlankNode, Term, Variable};
use spargebra::term::TermPattern;

use super::body::{Branch, Item, Lowering, item};
use super::graph::{Shapes, sh};
use super::shape::{constant, property_path};
use super::{LowerError, failure, unsupported};

const NODE_EXPRESSION: &str = "http://www.w3.org/ns/shacl-node-expr#";

type Outputs = Vec<(Branch, TermPattern)>;

impl Lowering {
    /// Each output node with the branch that finds it. `focus` is absent in a global rule.
    pub fn outputs(
        &mut self,
        shapes: &Shapes<'_>,
        rule: &NamedOrBlankNode,
        expression: &Term,
        focus: Option<&Variable>,
    ) -> Result<Outputs, LowerError> {
        let refuse = |reason: String| unsupported(rule, reason);
        let node = match expression {
            Term::NamedNode(name) if *name == rdf::NIL => return Ok(Vec::new()),
            Term::NamedNode(name) if *name == sh("this") => {
                return Err(refuse("sh:this as a node expression".into()));
            },
            Term::NamedNode(_) | Term::Literal(_) => {
                return Ok(vec![(
                    Branch::default(),
                    constant(expression).map_err(refuse)?,
                )]);
            },
            Term::BlankNode(node) => NamedOrBlankNode::from(node.clone()),
            Term::Triple(_) => return Err(refuse("a triple term as a node expression".into())),
        };
        if let Some(items) = shapes.list(expression) {
            let mut outputs = Vec::new();
            for expression in items {
                outputs.extend(self.outputs(shapes, rule, &expression, focus)?);
            }
            return Ok(outputs);
        }
        let mut parts: Vec<_> = shapes
            .0
            .triples_for_subject(&node)
            .map(|triple| {
                (
                    triple.predicate.as_str().to_owned(),
                    triple.object.into_owned(),
                )
            })
            .collect();
        parts.sort_by_cached_key(|(name, value)| (name.clone(), value.to_string()));
        let named: Vec<_> = parts
            .iter()
            .map(|(name, value)| (name.strip_prefix(NODE_EXPRESSION).unwrap_or(name), value))
            .collect();
        let value = self.fresh();
        match named.as_slice() {
            [("instancesOf", class)] => {
                let branches = self.instances(value.clone(), class).map_err(refuse)?;
                Ok(branches
                    .into_iter()
                    .map(|branch| (branch, value.clone().into()))
                    .collect())
            },
            [("pathValues", path)] => {
                let Some(focus) = focus else {
                    return Err(refuse("path values without a focus node".into()));
                };
                self.values(shapes, rule, path, focus.clone().into(), value)
            },
            [("focusNode", from), ("pathValues", path)] => {
                let mut from = self.outputs(shapes, rule, from, focus)?;
                if from.iter().any(|(branch, _)| !branch.items.is_empty()) {
                    return Err(refuse("a computed shnex:focusNode".into()));
                }
                match (from.pop(), from.is_empty()) {
                    (Some((_, from)), true) => self.values(shapes, rule, path, from, value),
                    (None, _) => Ok(Vec::new()),
                    _ => Err(failure(
                        rule,
                        "shnex:pathValues has more than one focus node",
                    )),
                }
            },
            [("count", counted)] => {
                let Some(focus) = focus else {
                    return Err(refuse("a count in a global rule".into()));
                };
                let mut found = self.outputs(shapes, rule, counted, Some(focus))?;
                let (Some((branch, TermPattern::Variable(counted))), true) =
                    (found.pop(), found.is_empty())
                else {
                    return Err(refuse("a count over several expressions".into()));
                };
                if !branch.merges.is_empty() {
                    return Err(refuse("a count over an optional path".into()));
                }
                let some = item([Item::Count {
                    target: value.clone(),
                    counted,
                    keys: vec![focus.clone()],
                    inner: branch.items.clone(),
                }]);
                let none = item([
                    Item::Not(branch.items),
                    Item::Set(value.clone(), oxrdf::Literal::from(0).into()),
                ]);
                Ok(vec![(some, value.clone().into()), (none, value.into())])
            },
            _ => Err(refuse(format!(
                "a node expression with {}",
                parts.first().map_or("no parts", |(name, _)| name)
            ))),
        }
    }

    fn values(
        &mut self,
        shapes: &Shapes<'_>,
        rule: &NamedOrBlankNode,
        path: &Term,
        from: TermPattern,
        value: Variable,
    ) -> Result<Outputs, LowerError> {
        let branches = property_path(shapes, path)
            .and_then(|path| self.path(from, &path, value.clone().into()))
            .map_err(|reason| unsupported(rule, reason))?;
        Ok(branches
            .into_iter()
            .map(|branch| (branch, value.clone().into()))
            .collect())
    }
}
