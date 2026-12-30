//! OWL Functional Syntax to RDF (OWL 2 Mapping to RDF, tables 1 and 2).
//! The reader accepts the constructs it can translate without losing an axiom.
use super::*;
#[derive(Clone, Debug)]
struct Node(String, Vec<Node>);
type Prefixes = BTreeMap<String, String>;
fn invalid() -> Error {
    Error::Invalid("malformed OWL Functional Syntax".into())
}
fn tokens(mut s: &str, limits: &Limits<'_>) -> Result<Vec<String>> {
    let mut out = vec![];
    while !s.is_empty() {
        limits.poll()?;
        if out.len() > limits.statements.saturating_mul(24).saturating_add(256) {
            return Err(Error::Limit);
        }
        s = s.trim_start();
        if s.is_empty() {
            break;
        }
        let n = match s.as_bytes()[0] {
            b'#' => {
                s = s.split_once('\n').map_or("", |x| x.1);
                continue;
            },
            b'(' | b')' | b'=' => 1,
            b'<' => s.find('>').ok_or_else(invalid)? + 1,
            b'"' => {
                let mut escape = false;
                let mut end = None;
                for (i, c) in s.char_indices().skip(1) {
                    if escape {
                        escape = false;
                        continue;
                    }
                    if c == '\\' {
                        escape = true;
                    }
                    if c == '"' {
                        end = Some(i + 1);
                        break;
                    }
                }
                end.ok_or_else(invalid)?
            },
            b'^' if s.starts_with("^^") => 2,
            _ => s
                .find(|c: char| c.is_whitespace() || "()=<\"^#".contains(c))
                .unwrap_or(s.len()),
        };
        if n == 0 {
            return Err(invalid());
        }
        out.push(s[..n].to_owned());
        s = &s[n..];
    }
    Ok(out)
}
fn iri(s: &str, p: &Prefixes) -> Result<String> {
    let full = if let Some(i) = s.strip_prefix('<').and_then(|s| s.strip_suffix('>')) {
        i.to_owned()
    } else {
        let (prefix, local) = s.split_once(':').ok_or_else(invalid)?;
        format!("{}{local}", p.get(prefix).ok_or_else(invalid)?)
    };
    NamedNode::new(full)
        .map(|n| n.to_string())
        .map_err(|e| Error::Invalid(e.to_string()))
}
fn node(t: &mut &[String], p: &Prefixes, d: usize) -> Result<Node> {
    if d == 0 {
        return Err(Error::Limit);
    }
    let (head, tail) = t.split_first().ok_or_else(invalid)?;
    *t = tail;
    if head == "("
        || head.chars().all(|c| c.is_ascii_alphabetic()) && t.first().is_some_and(|x| x == "(")
    {
        let tag = if head == "(" {
            "List"
        } else {
            *t = &t[1..];
            head
        };
        let mut args = vec![];
        while t.first().is_some_and(|x| x != ")") {
            args.push(node(t, p, d - 1)?);
        }
        *t = t.get(1..).ok_or_else(invalid)?;
        return Ok(Node(tag.to_string(), args));
    }
    let v = if head.starts_with('"') {
        let mut literal = head.clone();
        if t.first().is_some_and(|x| x == "^^") {
            literal += "^^";
            literal += &iri(t.get(1).ok_or_else(invalid)?, p)?;
            *t = &t[2..];
        } else if let Some(tag) = t.first().filter(|x| x.starts_with('@')) {
            literal += tag;
            *t = &t[1..];
        }
        literal
            .parse::<oxrdf::Literal>()
            .map_err(|_| invalid())?
            .to_string()
    } else if head.starts_with("_:") {
        head.parse::<BlankNode>()
            .map_err(|_| invalid())?
            .to_string()
    } else if head.bytes().all(|x| x.is_ascii_digit()) {
        head.clone()
    } else {
        iri(head, p)?
    };
    Ok(Node(v, vec![]))
}
struct Mapper<'a> {
    text: String,
    limits: &'a Limits<'a>,
    left: usize,
}
fn fresh() -> String {
    BlankNode::default().to_string()
}
fn atom(n: &Node) -> Result<&str> {
    if n.1.is_empty() && n.0.starts_with(['<', '_', '"']) {
        Ok(&n.0)
    } else {
        Err(invalid())
    }
}
impl Mapper<'_> {
    fn add(&mut self, s: &str, p: &str, o: &str) -> Result<()> {
        self.limits.poll()?;
        self.left = self.left.checked_sub(1).ok_or(Error::Limit)?;
        if self
            .text
            .len()
            .saturating_add(s.len() + p.len() + o.len() + 5)
            > self.limits.bytes.saturating_mul(8)
        {
            return Err(Error::Limit);
        }
        self.text += &format!("{s} {p} {o} .\n");
        Ok(())
    }
    fn list(&mut self, items: &[Node]) -> Result<String> {
        let mut at = "rdf:nil".to_string();
        for n in items.iter().rev() {
            let next = fresh();
            let v = self.expr(n)?;
            self.add(&next, "rdf:first", &v)?;
            self.add(&next, "rdf:rest", &at)?;
            at = next;
        }
        Ok(at)
    }
    fn expr(&mut self, n: &Node) -> Result<String> {
        if n.1.is_empty() {
            return Ok(atom(n)?.to_owned());
        }
        let b = fresh();
        let k = n.0.as_str();
        let args = n.1.as_slice();
        match (k, args) {
            ("ObjectIntersectionOf" | "ObjectUnionOf", [_, _, ..]) | ("ObjectOneOf", [_, ..]) => {
                let seq = self.list(args)?;
                self.add(&b, "rdf:type", "owl:Class")?;
                self.add(
                    &b,
                    match k {
                        "ObjectIntersectionOf" => "owl:intersectionOf",
                        "ObjectUnionOf" => "owl:unionOf",
                        _ => "owl:oneOf",
                    },
                    &seq,
                )?;
            },
            ("DataIntersectionOf" | "DataUnionOf", [_, _, ..]) | ("DataOneOf", [_, ..]) => {
                let list = self.list(args)?;
                self.add(&b, "rdf:type", "rdfs:Datatype")?;
                self.add(
                    &b,
                    match k {
                        "DataIntersectionOf" => "owl:intersectionOf",
                        "DataOneOf" => "owl:oneOf",
                        _ => "owl:unionOf",
                    },
                    &list,
                )?;
            },
            ("DataComplementOf", [x]) => {
                let val = self.expr(x)?;
                self.add(&b, "rdf:type", "rdfs:Datatype")?;
                self.add(&b, "owl:datatypeComplementOf", &val)?;
            },
            ("ObjectComplementOf" | "ObjectInverseOf", [x]) => {
                let v = self.expr(x)?;
                if k == "ObjectComplementOf" {
                    self.add(&b, "rdf:type", "owl:Class")?;
                    self.add(&b, "owl:complementOf", &v)?
                } else {
                    self.add(&b, "owl:inverseOf", &v)?
                }
            },
            (
                "ObjectHasValue"
                | "DataHasValue"
                | "ObjectSomeValuesFrom"
                | "DataSomeValuesFrom"
                | "ObjectAllValuesFrom"
                | "DataAllValuesFrom",
                [p, x],
            ) => {
                self.add(&b, "rdf:type", "owl:Restriction")?;
                let prop = self.expr(p)?;
                let value = self.expr(x)?;
                self.add(&b, "owl:onProperty", &prop)?;
                self.add(
                    &b,
                    if k.ends_with("HasValue") {
                        "owl:hasValue"
                    } else if k.ends_with("SomeValuesFrom") {
                        "owl:someValuesFrom"
                    } else {
                        "owl:allValuesFrom"
                    },
                    &value,
                )?;
            },
            ("ObjectHasSelf", [p]) => {
                self.add(&b, "rdf:type", "owl:Restriction")?;
                self.add(&b, "owl:onProperty", atom(p)?)?;
                self.add(&b, "owl:hasSelf", "true")?;
            },
            (
                "ObjectMaxCardinality"
                | "ObjectMinCardinality"
                | "ObjectExactCardinality"
                | "DataMaxCardinality"
                | "DataMinCardinality"
                | "DataExactCardinality",
                [count, p, qualifier @ ..],
            ) if qualifier.len() <= 1 => {
                count.0.parse::<u64>().map_err(|_| invalid())?;
                self.add(&b, "rdf:type", "owl:Restriction")?;
                self.add(&b, "owl:onProperty", atom(p)?)?;
                let prop = match (k.contains("Max"), k.contains("Min"), qualifier.is_empty()) {
                    (true, _, true) => "owl:maxCardinality",
                    (true, _, false) => "owl:maxQualifiedCardinality",
                    (_, true, true) => "owl:minCardinality",
                    (_, true, false) => "owl:minQualifiedCardinality",
                    (_, _, true) => "owl:cardinality",
                    _ => "owl:qualifiedCardinality",
                };
                self.add(
                    &b,
                    prop,
                    &format!("\"{}\"^^xsd:nonNegativeInteger", count.0),
                )?;
                if let [q] = qualifier {
                    let v = self.expr(q)?;
                    self.add(
                        &b,
                        if k.starts_with("Data") {
                            "owl:onDataRange"
                        } else {
                            "owl:onClass"
                        },
                        &v,
                    )?
                }
            },
            _ => return Err(Error::Unsupported(k.into())),
        }
        Ok(b)
    }
    fn annotations(&mut self, s: &str, p: &str, o: &str, anns: &[Node], kind: &str) -> Result<()> {
        self.add(s, p, o)?;
        if anns.is_empty() {
            return Ok(());
        }
        let b = fresh();
        self.add(&b, "rdf:type", kind)?;
        self.add(&b, "owl:annotatedSource", s)?;
        self.add(&b, "owl:annotatedProperty", p)?;
        self.add(&b, "owl:annotatedTarget", o)?;
        for a in anns {
            self.axiom(&b, a)?;
        }
        Ok(())
    }
    fn axiom(&mut self, root: &str, n: &Node) -> Result<()> {
        let k = n.0.as_str();
        let (anns, a) =
            n.1.split_at(n.1.iter().take_while(|x| x.0 == "Annotation").count());
        let mut edge = |s: &str, p: &str, o: &str| self.annotations(s, p, o, anns, "owl:Axiom");
        match (k, a) {
            ("Import", [target]) if anns.is_empty() => edge(root, "owl:imports", atom(target)?),
            ("Annotation", [p, o]) => {
                self.annotations(root, atom(p)?, atom(o)?, anns, "owl:Annotation")
            },
            ("Declaration", [x]) if x.1.len() == 1 => {
                let kind = match x.0.as_str() {
                    "DataProperty" => "owl:DatatypeProperty",
                    "ObjectProperty" => "owl:ObjectProperty",
                    "AnnotationProperty" => "owl:AnnotationProperty",
                    "Class" => "owl:Class",
                    "NamedIndividual" => "owl:NamedIndividual",
                    "Datatype" => "rdfs:Datatype",
                    _ => return Err(invalid()),
                };
                edge(atom(&x.1[0])?, "rdf:type", kind)
            },
            ("ClassAssertion", [class, i]) => {
                let c = self.expr(class)?;
                self.annotations(atom(i)?, "rdf:type", &c, anns, "owl:Axiom")
            },
            (
                "DataPropertyAssertion" | "ObjectPropertyAssertion" | "AnnotationAssertion",
                [p, s, o],
            ) => edge(atom(s)?, atom(p)?, atom(o)?),
            ("NegativeDataPropertyAssertion" | "NegativeObjectPropertyAssertion", [p, s, o]) => {
                let b = fresh();
                self.add(&b, "rdf:type", "owl:NegativePropertyAssertion")?;
                self.add(&b, "owl:sourceIndividual", atom(s)?)?;
                self.add(&b, "owl:assertionProperty", atom(p)?)?;
                self.add(
                    &b,
                    if k.starts_with("NegativeData") {
                        "owl:targetValue"
                    } else {
                        "owl:targetIndividual"
                    },
                    atom(o)?,
                )?;
                for a in anns {
                    self.axiom(&b, a)?;
                }
                Ok(())
            },
            ("DisjointUnion", [class, _, _, ..]) => {
                let values = self.list(&a[1..])?;
                self.annotations(
                    atom(class)?,
                    "owl:disjointUnionOf",
                    &values,
                    anns,
                    "owl:Axiom",
                )
            },
            ("HasKey", [c, o, d]) if o.0 == "List" && d.0 == "List" => {
                let list = self.list(&[o.1.as_slice(), d.1.as_slice()].concat())?;
                let class = self.expr(c)?;
                self.annotations(&class, "owl:hasKey", &list, anns, "owl:Axiom")
            },
            ("SubObjectPropertyOf", [chain, p])
                if chain.0 == "ObjectPropertyChain" && chain.1.len() >= 2 =>
            {
                let list = self.list(&chain.1)?;
                self.annotations(atom(p)?, "owl:propertyChainAxiom", &list, anns, "owl:Axiom")
            },
            (
                "DifferentIndividuals"
                | "DisjointClasses"
                | "DisjointObjectProperties"
                | "DisjointDataProperties",
                [_, _, _, ..],
            ) => {
                let b = fresh();
                self.add(
                    &b,
                    "rdf:type",
                    match k {
                        "DifferentIndividuals" => "owl:AllDifferent",
                        "DisjointClasses" => "owl:AllDisjointClasses",
                        _ => "owl:AllDisjointProperties",
                    },
                )?;
                let list = self.list(a)?;
                self.add(&b, "owl:members", &list)?;
                for a in anns {
                    self.axiom(&b, a)?;
                }
                Ok(())
            },
            (kind, [x]) => {
                let prop = match kind {
                    "TransitiveObjectProperty" => "Transitive",
                    "ReflexiveObjectProperty" => "Reflexive",
                    "IrreflexiveObjectProperty" => "Irreflexive",
                    "FunctionalDataProperty" | "FunctionalObjectProperty" => "Functional",
                    "InverseFunctionalObjectProperty" => "InverseFunctional",
                    "AsymmetricObjectProperty" => "Asymmetric",
                    "SymmetricObjectProperty" => "Symmetric",
                    _ => return Err(Error::Unsupported(k.into())),
                };
                edge(atom(x)?, "rdf:type", &format!("owl:{prop}Property"))
            },
            (kind, [_, _, ..]) => {
                let p = match kind {
                    "ObjectPropertyDomain" | "DataPropertyDomain" | "AnnotationPropertyDomain" => {
                        "rdfs:domain"
                    },
                    "ObjectPropertyRange" | "DataPropertyRange" | "AnnotationPropertyRange" => {
                        "rdfs:range"
                    },
                    "SubObjectPropertyOf" | "SubDataPropertyOf" | "SubAnnotationPropertyOf" => {
                        "rdfs:subPropertyOf"
                    },
                    "SubClassOf" => "rdfs:subClassOf",
                    "EquivalentClasses" | "DatatypeDefinition" => "owl:equivalentClass",
                    "SameIndividual" => "owl:sameAs",
                    "DifferentIndividuals" => "owl:differentFrom",
                    "DisjointClasses" => "owl:disjointWith",
                    "DisjointObjectProperties" | "DisjointDataProperties" => {
                        "owl:propertyDisjointWith"
                    },
                    "EquivalentObjectProperties" | "EquivalentDataProperties" => {
                        "owl:equivalentProperty"
                    },
                    "InverseObjectProperties" => "owl:inverseOf",
                    _ => return Err(Error::Unsupported(k.into())),
                };
                if a.len() > 2
                    && !matches!(
                        p,
                        "owl:sameAs" | "owl:equivalentClass" | "owl:equivalentProperty"
                    )
                {
                    return Err(invalid());
                }
                let mut prev = self.expr(&a[0])?;
                for x in &a[1..] {
                    let v = self.expr(x)?;
                    self.annotations(&prev, p, &v, anns, "owl:Axiom")?;
                    prev = v;
                }
                Ok(())
            },
            _ => Err(Error::Unsupported(k.into())),
        }
    }
}
pub(super) fn map(s: &str, limits: &Limits<'_>) -> Result<String> {
    let input = tokens(s, limits)?;
    let mut t = input.as_slice();
    let mut prefixes: Prefixes = NS
        .into_iter()
        .map(|(p, ns)| (p.to_owned(), ns.to_owned()))
        .collect();
    let mut text = String::new();
    for (p, ns) in NS {
        text += &format!("@prefix {p}: <{ns}> .\n");
    }
    while let [kw, open, p, eq, iri, close, rest @ ..] = t {
        if kw != "Prefix" {
            break;
        }
        if open != "(" || eq != "=" || close != ")" {
            return Err(invalid());
        }
        let addr = iri
            .strip_prefix('<')
            .and_then(|x| x.strip_suffix('>'))
            .ok_or_else(invalid)?;
        prefixes.insert(
            p.strip_suffix(':').ok_or_else(invalid)?.to_string(),
            addr.to_string(),
        );
        t = rest;
    }
    let n = node(&mut t, &prefixes, limits.depth.min(256))?;
    if n.0 != "Ontology" || !t.is_empty() {
        return Err(invalid());
    }
    let mut m = Mapper {
        text,
        limits,
        left: limits.statements,
    };
    let mut args = n.1.as_slice();
    let mut root = fresh();
    if let [name, rest @ ..] = args
        && name.0.starts_with('<')
    {
        root = name.0.clone();
        args = rest;
        if let [v, rest @ ..] = args
            && v.0.starts_with('<')
        {
            m.add(&root, "owl:versionIRI", &v.0)?;
            args = rest;
        }
    }
    m.add(&root, "rdf:type", "owl:Ontology")?;
    for item in args {
        m.axiom(&root, item)?;
    }
    Ok(m.text)
}
