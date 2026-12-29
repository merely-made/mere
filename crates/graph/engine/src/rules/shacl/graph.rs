//! Reads over a shapes graph: types, lists, rule sets, prefixes and rule parameters.

use std::collections::BTreeSet;

use oxrdf::vocab::{rdf, rdfs};
use oxrdf::{Graph, NamedNode, NamedNodeRef, NamedOrBlankNode, Term};
use oxsdatatypes::Decimal;

use super::{LowerError, failure};

pub(super) const SH: &str = "http://www.w3.org/ns/shacl#";

pub(in crate::rules) fn sh(name: &str) -> NamedNode {
    NamedNode::new_unchecked(format!("{SH}{name}"))
}

pub(super) struct Shapes<'a>(pub &'a Graph);

impl Shapes<'_> {
    pub fn objects(&self, subject: &NamedOrBlankNode, predicate: &NamedNode) -> Vec<Term> {
        let mut found: Vec<_> = self
            .0
            .objects_for_subject_predicate(subject, predicate)
            .map(oxrdf::TermRef::into_owned)
            .collect();
        found.sort_by_cached_key(ToString::to_string);
        found
    }

    pub fn subjects(&self, predicate: &NamedNode, object: &Term) -> Vec<NamedOrBlankNode> {
        let mut found: Vec<_> = self
            .0
            .subjects_for_predicate_object(predicate, object)
            .map(oxrdf::NamedOrBlankNodeRef::into_owned)
            .collect();
        found.sort_by_cached_key(ToString::to_string);
        found
    }

    pub fn one(&self, subject: &NamedOrBlankNode, name: &str) -> Result<Option<Term>, LowerError> {
        let mut values = self.objects(subject, &sh(name));
        if values.len() > 1 {
            return Err(failure(
                subject,
                format!("sh:{name} has more than one value"),
            ));
        }
        Ok(values.pop())
    }

    pub fn flag(&self, subject: &NamedOrBlankNode, name: &str) -> Result<bool, LowerError> {
        match self.one(subject, name)? {
            None => Ok(false),
            Some(Term::Literal(literal)) if matches!(literal.value(), "true" | "1") => Ok(true),
            Some(Term::Literal(literal)) if matches!(literal.value(), "false" | "0") => Ok(false),
            Some(_) => Err(failure(subject, format!("sh:{name} is not a boolean"))),
        }
    }

    pub fn number(&self, subject: &NamedOrBlankNode, name: &str) -> Result<Decimal, LowerError> {
        let Some(value) = self.one(subject, name)? else {
            return Ok(Decimal::default());
        };
        match &value {
            Term::Literal(literal) => literal.value().parse().ok(),
            _ => None,
        }
        .ok_or_else(|| failure(subject, format!("sh:{name} is not a number")))
    }

    pub fn list(&self, head: &Term) -> Option<Vec<Term>> {
        let mut items = Vec::new();
        let mut seen = BTreeSet::new();
        let mut cell = head.clone();
        while cell != Term::from(rdf::NIL) {
            let node = NamedOrBlankNode::try_from(cell).ok()?;
            if !seen.insert(node.to_string()) {
                return None;
            }
            items.push(self.objects(&node, &rdf::FIRST.into()).pop()?);
            cell = self.objects(&node, &rdf::REST.into()).pop()?;
        }
        Some(items)
    }

    /// The class and its SHACL superclasses. The vocabulary's own subclass triples are built in.
    pub fn superclasses(&self, class: &Term) -> Vec<Term> {
        let mut found = vec![class.clone()];
        let mut next = 0;
        while let Some(class) = found.get(next).cloned() {
            next += 1;
            let mut above = match NamedOrBlankNode::try_from(class.clone()) {
                Ok(node) => self.objects(&node, &rdfs::SUB_CLASS_OF.into()),
                Err(_) => Vec::new(),
            };
            if class == sh("ShapeClass").into() {
                above.extend([rdfs::CLASS.into(), sh("NodeShape").into()]);
            }
            for class in above {
                if !found.contains(&class) {
                    found.push(class);
                }
            }
        }
        found
    }

    pub fn is_a(&self, node: &NamedOrBlankNode, class: NamedNodeRef<'_>) -> bool {
        self.objects(node, &rdf::TYPE.into())
            .iter()
            .any(|declared| self.superclasses(declared).contains(&class.into()))
    }

    fn instances(&self, class: &NamedNode) -> Vec<NamedOrBlankNode> {
        let mut found: Vec<_> = self
            .0
            .triples_for_predicate(rdf::TYPE)
            .map(|triple| triple.subject.into_owned())
            .filter(|node| self.is_a(node, class.as_ref()))
            .collect();
        found.sort_by_cached_key(ToString::to_string);
        found.dedup();
        found
    }

    /// The rules to run, or every rule in the graph when no rule set is named.
    pub fn rules(&self, sets: &[NamedNode]) -> Result<Vec<NamedOrBlankNode>, LowerError> {
        let everything = sets.is_empty() || sets.contains(&sh("RulesEntailment"));
        let mut pending: Vec<NamedOrBlankNode> = if everything {
            self.instances(&sh("RuleSet"))
        } else {
            sets.iter().cloned().map(Into::into).collect()
        };
        let mut rules = Vec::new();
        let mut seen = Vec::new();
        while let Some(set) = pending.pop() {
            if seen.contains(&set) {
                continue;
            }
            if !self.is_a(&set, sh("RuleSet").as_ref()) {
                return Err(failure(&set, "is not a sh:RuleSet"));
            }
            self.processor(&set)?;
            for rule in self.objects(&set, &sh("hasRule")) {
                rules.push(node(&set, rule)?);
            }
            for included in self.objects(&set, &sh("includesRuleSet")) {
                pending.push(node(&set, included)?);
            }
            seen.push(set);
        }
        if everything {
            rules.extend(self.instances(&sh("Rule")));
            for kind in ["SPARQLRule", "TripleRule"] {
                rules.extend(self.instances(&sh(kind)));
            }
            for triple in self.0.triples_for_predicate(&sh("rule")) {
                rules.push(node(
                    &triple.subject.into_owned(),
                    triple.object.into_owned(),
                )?);
            }
        }
        rules.sort_by_cached_key(ToString::to_string);
        rules.dedup();
        for rule in &rules {
            self.processor(rule)?;
        }
        Ok(rules)
    }

    fn processor(&self, subject: &NamedOrBlankNode) -> Result<(), LowerError> {
        match self.objects(subject, &sh("ruleProcessor")).first() {
            Some(name) => Err(failure(subject, format!("unknown sh:ruleProcessor {name}"))),
            None => Ok(()),
        }
    }

    pub fn prologue(&self, subject: &NamedOrBlankNode) -> Result<String, LowerError> {
        let mut graphs: Vec<_> = self.objects(subject, &sh("prefixes"));
        if graphs.is_empty() {
            for kind in ["ShapesGraph", "RulesGraph"] {
                graphs.extend(self.instances(&sh(kind)).into_iter().map(Term::from));
            }
        }
        let mut next = 0;
        let mut prefixes = BTreeSet::new();
        let imports = NamedNode::new_unchecked("http://www.w3.org/2002/07/owl#imports");
        while let Some(graph) = graphs.get(next).cloned() {
            next += 1;
            let graph = node(subject, graph)?;
            for import in self.objects(&graph, &imports) {
                if !graphs.contains(&import) {
                    graphs.push(import);
                }
            }
            for declaration in self.objects(&graph, &sh("declare")) {
                let declaration = node(&graph, declaration)?;
                let (Some(Term::Literal(prefix)), Some(Term::Literal(namespace))) = (
                    self.one(&declaration, "prefix")?,
                    self.one(&declaration, "namespace")?,
                ) else {
                    return Err(failure(&graph, "has an incomplete prefix declaration"));
                };
                prefixes.insert((prefix.value().to_owned(), namespace.value().to_owned()));
            }
        }
        for ((prefix, _), (next, _)) in prefixes.iter().zip(prefixes.iter().skip(1)) {
            if prefix == next {
                return Err(failure(
                    subject,
                    format!("prefix {prefix}: names two namespaces"),
                ));
            }
        }
        Ok(prefixes
            .iter()
            .map(|(prefix, namespace)| format!("PREFIX {prefix}: <{namespace}>\n"))
            .collect())
    }
}

pub(super) fn node(owner: &NamedOrBlankNode, term: Term) -> Result<NamedOrBlankNode, LowerError> {
    NamedOrBlankNode::try_from(term).map_err(|_| failure(owner, "refers to a literal"))
}
