//! Bounded OWL 2 checks. Neither a missed proof nor the absence of a clash
//! establishes consistency. Only return a model for the fragment checked below.
use super::*;
use crate::values::{Datatype, Datatypes, Reading, Value};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Semantics {
    Direct,
    RdfBased,
}
#[derive(Debug)]
pub enum Decision {
    Model(Model),
    Clash(Vec<Fact>),
    Proved(Vec<Fact>),
    Undecided,
}
/// One object, plus the required datatype domain. The listed user classes and
/// object properties have empty extensions. Under RDF-Based Semantics include
/// the vocabulary interpretation, the header and the declared types.
#[derive(Debug, Default)]
pub struct Model {
    pub empty: BTreeSet<String>,
    pub declarations: Vec<Fact>,
}
fn declaration(f: &Fact) -> bool {
    f.property == "rdf:type"
        && matches!(
            f.value.as_str(),
            "owl:Ontology"
                | "owl:Class"
                | "owl:AnnotationProperty"
                | "owl:NamedIndividual"
                | "owl:ObjectProperty"
                | "owl:DatatypeProperty"
        )
}
impl Ontology {
    fn annotation(&self, f: &Fact) -> bool {
        matches!(
            f.property.as_str(),
            "rdfs:comment" | "rdfs:label" | "rdfs:seeAlso" | "rdfs:isDefinedBy" | "owl:versionInfo"
        ) || self.has(&f.property, "rdf:type", "owl:AnnotationProperty")
    }
    /// A constructive witness for declarations, transitivity and equivalence
    /// between user classes. Reserved vocabulary cannot be assigned arbitrarily.
    fn model(&self, how: Semantics) -> Option<Model> {
        let mut model = Model::default();
        for f in &self.facts {
            if how == Semantics::Direct && self.annotation(f) {
                continue;
            }
            if declaration(f) {
                if f.value != "owl:Ontology" && !f.subject.starts_with('<') {
                    return None;
                }
                model.declarations.push(f.clone());
                if matches!(f.value.as_str(), "owl:Class" | "owl:ObjectProperty") {
                    model.empty.insert(f.subject.clone());
                }
            } else if f.property == "owl:equivalentClass"
                && f.subject.starts_with('<')
                && f.value.starts_with('<')
                && how == Semantics::Direct
            {
                model.empty.extend([f.subject.clone(), f.value.clone()]);
            } else if f.property == "rdf:type"
                && f.value == "owl:TransitiveProperty"
                && f.subject.starts_with('<')
            {
                model.empty.insert(f.subject.clone());
            } else {
                return None;
            }
        }
        Some(model)
    }
    /// OWL 2 Direct Semantics, tables 4 and 5. Annotations and declarations
    /// impose no logical condition. In RDF they are statements, not a free pass.
    ///
    /// # Errors
    /// Propagates limits, cancellation and malformed structures instead of
    /// counting them as a negative answer.
    pub fn entails(
        &self,
        goal: &Ontology,
        how: Semantics,
        limits: &Limits<'_>,
    ) -> Result<Decision> {
        limits.poll()?;
        let mut proof = vec![];
        let mut lists = BTreeSet::new();
        for f in &goal.facts {
            limits.poll()?;
            if f.property != "owl:propertyChainAxiom" {
                continue;
            }
            let mut node = f.value.as_str();
            let members = goal.list(node)?;
            if members.len() < 2 || members.iter().any(|x| *x != f.subject) {
                return Ok(Decision::Undecided);
            }
            let Some(transitive) = self
                .at(&f.subject)
                .find(|a| a.property == "rdf:type" && a.value == "owl:TransitiveProperty")
            else {
                return Ok(Decision::Undecided);
            };
            proof.push(transitive.clone());
            while node != "rdf:nil" {
                if !node.starts_with("_:") {
                    return Ok(Decision::Undecided);
                }
                lists.insert(node);
                node = goal
                    .one(node, "rdf:rest")
                    .ok_or_else(|| Error::Invalid("missing list tail".into()))?;
            }
        }
        for f in &goal.facts {
            limits.poll()?;
            if matches!(f.property.as_str(), "rdf:first" | "rdf:rest")
                && lists.contains(f.subject.as_str())
                || f.property == "owl:propertyChainAxiom"
            {
                continue;
            }
            match how {
                Semantics::Direct if declaration(f) || goal.annotation(f) => continue,
                Semantics::RdfBased
                    if f.value == "owl:Ontology"
                        && f.subject.starts_with("_:")
                        && f.property == "rdf:type" =>
                {
                    if let Some(header) = self
                        .facts
                        .iter()
                        .find(|a| a.property == "rdf:type" && a.value == "owl:Ontology")
                    {
                        proof.push(header.clone());
                        continue;
                    }
                },
                _ => {},
            }
            if let Some(a) = self.at(&f.subject).find(|a| {
                a.property == f.property
                    && a.value == f.value
                    && !a.subject.starts_with("_:")
                    && !a.value.starts_with("_:")
            }) {
                proof.push(a.clone())
            } else {
                return Ok(Decision::Undecided);
            }
        }
        Ok(Decision::Proved(proof))
    }
    /// Evaluate a structural class assertion directly, or match the RDF
    /// restriction graph and propagate membership to its property extension.
    /// The two interpretations share XSD value identity, including signed zero.
    ///
    /// # Errors
    /// Propagates limits, cancellation and malformed structures instead of
    /// counting them as a negative answer.
    pub fn consistency(&self, how: Semantics, limits: &Limits<'_>) -> Result<Decision> {
        limits.poll()?;
        let mut assertions = vec![];
        for f in &self.facts {
            limits.poll()?;
            if f.value.starts_with('"') && self.has(&f.property, "rdf:type", "owl:DatatypeProperty")
            {
                assertions.push((
                    f.subject.as_str(),
                    f.property.as_str(),
                    f.value.as_str(),
                    vec![f.clone()],
                ));
            }
            let (class, instances) = match how {
                Semantics::Direct if f.property == "rdf:type" && f.value.starts_with("_:") => {
                    (f.value.as_str(), vec![f])
                },
                Semantics::RdfBased if f.property == "owl:hasValue" => (
                    f.subject.as_str(),
                    self.facts
                        .iter()
                        .filter(|a| a.property == "rdf:type" && a.value == f.subject)
                        .collect(),
                ),
                _ => continue,
            };
            let Some(restriction) = self
                .at(class)
                .find(|a| a.property == "rdf:type" && a.value == "owl:Restriction")
            else {
                continue;
            };
            let Some(on) = self.at(class).find(|a| a.property == "owl:onProperty") else {
                continue;
            };
            let Some(value) = self.at(class).find(|a| a.property == "owl:hasValue") else {
                continue;
            };
            if !self.has(&on.value, "rdf:type", "owl:DatatypeProperty") {
                continue;
            }
            for a in instances {
                if assertions.len() >= limits.statements {
                    return Err(Error::Limit);
                }
                assertions.push((
                    a.subject.as_str(),
                    on.value.as_str(),
                    value.value.as_str(),
                    vec![a.clone(), restriction.clone(), on.clone(), value.clone()],
                ));
            }
        }
        let mut previous: BTreeMap<_, (Value, Vec<Fact>)> = BTreeMap::new();
        for (individual, p, text, mut support) in assertions {
            limits.poll()?;
            let Ok(literal) = text.parse::<oxrdf::Literal>() else {
                continue;
            };
            let Reading::Value(value) = Datatypes::OWL2_RL.read(&literal) else {
                continue;
            };
            support.extend(
                self.at(p)
                    .filter(|a| a.property == "rdf:type" && a.value == "owl:DatatypeProperty")
                    .cloned(),
            );
            for condition in self.at(p) {
                if condition.property == "rdfs:range"
                    && let Some(name) = condition.value.strip_prefix("xsd:")
                    && let Some(t) = Datatype::from_iri(&format!("{}{name}", NS[3].1))
                    && !t.has(&value)
                {
                    support.push(condition.clone());
                    return Ok(Decision::Clash(support));
                }
                if condition.property == "rdf:type" && condition.value == "owl:FunctionalProperty" {
                    support.push(condition.clone());
                    if let Some((old, prior)) =
                        previous.insert((individual, p), (value.clone(), support.clone()))
                        && old != value
                    {
                        support.extend(prior);
                        return Ok(Decision::Clash(support));
                    }
                }
            }
        }
        Ok(self.model(how).map_or(Decision::Undecided, Decision::Model))
    }
}
