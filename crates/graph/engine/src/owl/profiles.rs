//! Profile recognition is syntactic and independent of the pack and of the
//! reasoner. Positions follow OWL 2 Profiles sections 2.2, 3.2 and 4.2.
use super::*;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Ord, PartialOrd)]
pub enum Profile {
    EL,
    QL,
    RL,
}
use Profile::*;

#[derive(Debug)]
pub struct Finding<'a> {
    pub axiom: &'a Fact,
    pub restriction: &'static str,
}
#[derive(Clone, Copy, PartialEq)]
enum Position {
    Sub,
    Super,
    Equivalent,
    Assertion,
}
use Position::*;

impl Ontology {
    /// An empty report means membership. Errors are not negative judgments.
    ///
    /// # Errors
    /// Propagates limits, cancellation and malformed structures instead of
    /// counting them as a negative answer.
    pub fn violations(&self, p: Profile, limits: &Limits<'_>) -> Result<Vec<Finding<'_>>> {
        let mut out = vec![];
        let mut budget = limits.statements.saturating_mul(16);
        for f in &self.facts {
            limits.poll()?;
            let (s, k, v) = (f.subject.as_str(), f.property.as_str(), f.value.as_str());
            let mut reject = |restriction| {
                out.push(Finding {
                    axiom: f,
                    restriction,
                })
            };
            let annotation = self.has(k, "rdf:type", "owl:AnnotationProperty")
                || matches!(
                    k,
                    "rdfs:comment"
                        | "rdfs:label"
                        | "rdfs:seeAlso"
                        | "rdfs:isDefinedBy"
                        | "owl:versionInfo"
                        | "owl:backwardCompatibleWith"
                        | "owl:incompatibleWith"
                );
            if annotation {
                continue;
            }
            if k == "rdf:type" {
                match v {
                    "owl:ReflexiveProperty" if p == RL => reject("4.2.5 reflexive property"),
                    // The 3.1 overview mentions irreflexivity, but the
                    // normative ObjectPropertyAxiom production (3.2.5) omits it.
                    "owl:IrreflexiveProperty" if p == QL => reject("3.2.5 irreflexive property"),
                    "owl:TransitiveProperty" if p == QL => reject("3.2.5 transitive property"),
                    "owl:FunctionalProperty"
                        if p == QL
                            || (p == EL && !self.has(s, "rdf:type", "owl:DatatypeProperty")) =>
                    {
                        reject("functional property kind")
                    },
                    "owl:InverseFunctionalProperty" if p != RL => {
                        reject("inverse functional property")
                    },
                    "owl:SymmetricProperty"
                    | "owl:AsymmetricProperty"
                    | "owl:IrreflexiveProperty"
                    | "owl:AllDisjointProperties"
                        if p == EL =>
                    {
                        reject("2.2.5 property axiom")
                    },
                    "owl:NegativePropertyAssertion" if p == QL => {
                        reject("3.2.5 negative assertion")
                    },
                    "owl:NamedIndividual" if s.starts_with("_:") && p != RL => {
                        reject("anonymous individual")
                    },
                    _ => {},
                }
            }
            match k {
                "owl:propertyChainAxiom" => {
                    let members = self.list(v)?;
                    if members.len() < 2 {
                        return Err(Error::Invalid("short property chain".into()));
                    }
                    if p == QL {
                        reject("3.2.5 property chain")
                    }
                    if p == EL {
                        let tail = members[members.len() - 1];
                        for r in self.at(s).filter(|t| t.property == "rdfs:range") {
                            if !self.has(tail, "rdfs:range", &r.value) {
                                reject("2.2.6 missing range on chain tail")
                            }
                        }
                    }
                },
                "owl:inverseOf" | "owl:propertyDisjointWith" if p == EL => {
                    reject("2.2.5 property expression")
                },
                "owl:sameAs" if p == QL => reject("3.2.5 same individual"),
                "owl:hasKey" if p == QL => reject("3.2.5 key"),
                "owl:disjointUnionOf" | "owl:withRestrictions" | "owl:datatypeComplementOf" => {
                    reject("excluded axiom or data range")
                },
                "owl:oneOf" if p == EL && self.list(v)?.len() != 1 => {
                    reject("2.2.3 enumeration requires one value")
                },
                "owl:oneOf" if p == RL && self.has(s, "rdf:type", "rdfs:Datatype") => {
                    reject("4.2.4 data enumeration")
                },
                "owl:unionOf" if self.has(s, "rdf:type", "rdfs:Datatype") => reject("data union"),
                "owl:oneOf" if p == QL => reject("3.2.3 enumeration"),
                "owl:unionOf" if p != RL => reject("union"),
                "owl:complementOf" if p == EL => reject("2.2.3 complement"),
                "owl:allValuesFrom" if p != RL => reject("universal restriction"),
                "owl:hasValue" if p == QL => reject("3.2.3 has value"),
                "owl:hasSelf" if p != EL => reject("self restriction"),
                "owl:maxCardinality" | "owl:maxQualifiedCardinality" => {
                    if p != RL || !matches!(v.split('"').nth(1), Some("0" | "1")) {
                        reject("maximum cardinality")
                    }
                },
                "owl:cardinality"
                | "owl:minCardinality"
                | "owl:qualifiedCardinality"
                | "owl:minQualifiedCardinality" => reject("minimum or exact cardinality"),
                _ => {},
            }
            if p != RL
                && (s.starts_with("_:") || v.starts_with("_:"))
                && (self.has(k, "rdf:type", "owl:ObjectProperty")
                    || self.has(k, "rdf:type", "owl:DatatypeProperty")
                    || matches!(k, "owl:sameAs" | "owl:differentFrom")
                    || (matches!(
                        k,
                        "owl:sourceIndividual" | "owl:targetIndividual" | "owl:hasValue"
                    ) && v.starts_with("_:"))
                    || (k == "rdf:type"
                        && s.starts_with("_:")
                        && (v.starts_with('<') || v.starts_with("_:") || v == "owl:Thing")))
            {
                reject("anonymous individual")
            }
            let dt = if v.starts_with('"')
                && !matches!(
                    k,
                    "owl:maxCardinality"
                        | "owl:minCardinality"
                        | "owl:maxQualifiedCardinality"
                        | "owl:hasSelf"
                ) {
                v.parse::<oxrdf::Literal>()
                    .ok()
                    .map(|l| short(l.datatype().as_str()))
            } else if matches!(
                k,
                "rdfs:range" | "owl:onDataRange" | "owl:someValuesFrom" | "owl:allValuesFrom"
            ) || v == "rdfs:Datatype"
            {
                Some(if v == "rdfs:Datatype" { s } else { v }.to_owned())
            } else {
                None
            };
            if let Some(dt) = dt {
                if p != RL
                    && matches!(
                        dt.as_str(),
                        "xsd:double"
                            | "xsd:float"
                            | "xsd:nonPositiveInteger"
                            | "xsd:positiveInteger"
                            | "xsd:negativeInteger"
                            | "xsd:long"
                            | "xsd:int"
                            | "xsd:short"
                            | "xsd:byte"
                            | "xsd:unsignedLong"
                            | "xsd:unsignedInt"
                            | "xsd:unsignedShort"
                            | "xsd:unsignedByte"
                            | "xsd:language"
                            | "xsd:boolean"
                    )
                {
                    reject("excluded EL/QL datatype")
                }
                if p == RL && matches!(dt.as_str(), "owl:real" | "owl:rational") {
                    reject("4.2.1 excluded datatype")
                }
            }
            let mut check = |term: &str, pos| -> Result<()> {
                if !self.allowed(term, p, pos, limits.depth.min(256), &mut budget)? {
                    reject("class expression in this position")
                }
                Ok(())
            };
            match k {
                "owl:hasKey" => check(s, Sub)?,
                "rdfs:subClassOf" => {
                    check(s, Sub)?;
                    check(v, Super)?;
                },
                "owl:equivalentClass" => {
                    check(s, Equivalent)?;
                    check(v, Equivalent)?;
                },
                "owl:disjointWith" => {
                    check(s, Sub)?;
                    check(v, Sub)?;
                },
                "rdfs:domain" | "rdfs:range" => check(v, Super)?,
                "rdf:type" if v.starts_with("_:") || v == "owl:Thing" => check(v, Assertion)?,
                "owl:members" if self.has(s, "rdf:type", "owl:AllDisjointClasses") => {
                    for item in self.list(v)? {
                        check(item, Sub)?
                    }
                },
                _ => {},
            }
        }
        Ok(out)
    }

    fn allowed(
        &self,
        s: &str,
        p: Profile,
        pos: Position,
        depth: usize,
        budget: &mut usize,
    ) -> Result<bool> {
        *budget = budget.checked_sub(1).ok_or(Error::Limit)?;
        if depth == 0 {
            return Err(Error::Limit);
        }
        if !s.starts_with("_:") {
            return Ok(p != RL || s != "owl:Thing");
        }
        if p == QL && pos == Assertion {
            return Ok(false);
        }
        let sub = pos == Sub || p == QL && pos == Equivalent;
        for f in self.at(s) {
            let value = &f.value;
            match f.property.as_str() {
                "owl:intersectionOf" | "owl:unionOf" => {
                    if p == QL && sub || f.property == "owl:unionOf" && (p != RL || !sub) {
                        return Ok(false);
                    }
                    for item in self.list(value)? {
                        if !self.allowed(item, p, pos, depth - 1, budget)? {
                            return Ok(false);
                        }
                    }
                    return Ok(true);
                },
                "owl:complementOf" => {
                    return Ok(p != EL
                        && !sub
                        && pos != Equivalent
                        && self.allowed(value, p, Sub, depth - 1, budget)?);
                },
                "owl:someValuesFrom" => {
                    return Ok(match p {
                        EL => true,
                        RL => {
                            sub && (value == "owl:Thing"
                                || self.allowed(value, p, Sub, depth - 1, budget)?)
                        },
                        QL => {
                            !value.starts_with("_:")
                                && (!sub || value == "owl:Thing" || value.starts_with("xsd:"))
                        },
                    });
                },
                "owl:allValuesFrom" => {
                    return Ok(p == RL
                        && !sub
                        && pos != Equivalent
                        && self.allowed(value, p, Super, depth - 1, budget)?);
                },
                "owl:hasValue" => return Ok(p != QL),
                "owl:hasSelf" => return Ok(p == EL),
                "owl:oneOf" => {
                    return Ok((p == EL && self.list(value)?.len() == 1) || (p == RL && sub));
                },
                "owl:maxCardinality" | "owl:maxQualifiedCardinality" => {
                    return Ok(p == RL && !sub && pos != Equivalent);
                },
                "owl:minCardinality"
                | "owl:minQualifiedCardinality"
                | "owl:cardinality"
                | "owl:qualifiedCardinality" => return Ok(false),
                _ => {},
            }
        }
        Err(Error::Unsupported(format!(
            "unrecognized class expression {s}"
        )))
    }
}
