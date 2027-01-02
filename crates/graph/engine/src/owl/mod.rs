//! OWL documents and their import closure. The source graphs retain their
//! individual document addresses. Only combined() merges them for reasoning.
use crate::dataset::{IndexedDataset, View};
use oxrdf::{BlankNode, GraphName, NamedNode, NamedOrBlankNode, Quad, Term};
use std::collections::{BTreeMap, BTreeSet, HashMap};
mod functional;
mod profiles;
mod semantics;
pub use profiles::{Finding, Profile};
pub use semantics::{Decision, Model, Semantics};
#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Invalid(String),
    Unsupported(String),
    Limit,
    Cancelled,
    UnexpectedDocument,
}
type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Copy)]
pub enum Syntax {
    Functional,
    RdfXml,
}
pub struct Limits<'a> {
    pub documents: usize,
    pub bytes: usize,
    pub statements: usize,
    pub depth: usize,
    pub stop: Option<&'a (dyn Fn() -> bool + Sync)>,
}
impl Default for Limits<'_> {
    fn default() -> Self {
        Self {
            documents: 256,
            bytes: 64 << 20,
            statements: 1_000_000,
            depth: 128,
            stop: None,
        }
    }
}
impl Limits<'_> {
    fn poll(&self) -> Result<()> {
        if self.stop.is_some_and(|f| f()) {
            Err(Error::Cancelled)
        } else {
            Ok(())
        }
    }
}

const OWL: &str = "http://www.w3.org/2002/07/owl#";
const NS: [(&str, &str); 4] = [
    ("owl", OWL),
    ("rdf", "http://www.w3.org/1999/02/22-rdf-syntax-ns#"),
    ("rdfs", "http://www.w3.org/2000/01/rdf-schema#"),
    ("xsd", "http://www.w3.org/2001/XMLSchema#"),
];
fn short(iri: &str) -> String {
    for (p, ns) in NS {
        if let Some(local) = iri.strip_prefix(ns) {
            return format!("{p}:{local}");
        }
    }
    format!("<{iri}>")
}
fn obj(t: &Term) -> String {
    if let Term::NamedNode(n) = t {
        short(n.as_str())
    } else {
        t.to_string()
    }
}
fn sub(t: &NamedOrBlankNode) -> String {
    if let NamedOrBlankNode::NamedNode(n) = t {
        short(n.as_str())
    } else {
        t.to_string()
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fact {
    pub source: String,
    pub subject: String,
    pub property: String,
    pub value: String,
}
impl Fact {
    fn from(q: &Quad, source: String) -> Self {
        Self {
            source,
            subject: sub(&q.subject),
            property: short(q.predicate.as_str()),
            value: obj(&q.object),
        }
    }
}
#[derive(Default, Debug)]
pub struct Ontology {
    rows: Vec<Quad>,
    facts: Vec<Fact>,
    by_subject: BTreeMap<String, Vec<usize>>,
    pub imports: BTreeMap<String, BTreeSet<String>>,
    pub resolutions: BTreeMap<String, String>,
}
impl Ontology {
    pub fn named(&self) -> IndexedDataset {
        IndexedDataset::from_quads(self.rows.iter().cloned().map(|q| (q, true)))
    }
    pub fn combined(&self) -> IndexedDataset {
        IndexedDataset::from_quads(self.rows.iter().cloned().map(|mut q| {
            q.graph_name = GraphName::DefaultGraph;
            (q, true)
        }))
    }
    pub fn facts(&self) -> &[Fact] {
        &self.facts
    }
    fn at<'a>(&'a self, s: &str) -> impl Iterator<Item = &'a Fact> {
        self.by_subject
            .get(s)
            .into_iter()
            .flatten()
            .map(|i| &self.facts[*i])
    }
    fn one(&self, s: &str, p: &str) -> Option<&str> {
        self.at(s)
            .find(|f| f.property == p)
            .map(|f| f.value.as_str())
    }
    fn has(&self, s: &str, p: &str, o: &str) -> bool {
        self.at(s).any(|f| f.property == p && f.value == o)
    }
    fn list<'a>(&'a self, mut s: &'a str) -> Result<Vec<&'a str>> {
        let mut out = vec![];
        let mut seen = BTreeSet::new();
        while s != "rdf:nil" {
            if !seen.insert(s) {
                return Err(Error::Invalid("circular RDF list".into()));
            }
            let item = |p: &str| {
                let mut v = self.at(s).filter(|f| f.property == p);
                match (v.next(), v.next()) {
                    (Some(x), None) => Ok(x.value.as_str()),
                    _ => Err(Error::Invalid("malformed RDF list".into())),
                }
            };
            out.push(item("rdf:first")?);
            s = item("rdf:rest")?;
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    pub paths: [Vec<String>; 2],
    pub identities: [(String, Option<String>); 2],
}
#[derive(Debug)]
pub enum Step {
    Request(String),
    Conflict(Conflict),
    Complete(Ontology),
}
#[derive(Debug)]
struct Document {
    rows: Vec<Quad>,
    name: Option<String>,
    version: Option<String>,
    imports: BTreeSet<String>,
    incompatible: BTreeSet<String>,
}
/// A host supplies the document for a requested address. Retries and redirects are
/// host decisions: the reader owns neither a client nor an implicit grant.
pub struct Reader<'a> {
    root: String,
    docs: BTreeMap<String, Document>,
    choices: BTreeMap<String, String>,
    pending: Option<String>,
    conflict: Option<Conflict>,
    limits: Limits<'a>,
    bytes: usize,
    statements: usize,
}
impl<'a> Reader<'a> {
    /// # Errors
    /// Returns Invalid for a non-absolute document address.
    pub fn new(root: &str, limits: Limits<'a>) -> Result<Self> {
        NamedNode::new(root.to_owned()).map_err(|e| Error::Invalid(e.to_string()))?;
        Ok(Self {
            root: root.to_owned(),
            pending: Some(root.to_owned()),
            conflict: None,
            docs: BTreeMap::new(),
            choices: BTreeMap::new(),
            limits,
            bytes: 0,
            statements: 0,
        })
    }
    /// # Errors
    /// Rejects unsolicited inputs, syntax errors and exhausted limits. A
    /// cancelled traversal can be retried with resume.
    pub fn supply(&mut self, address: &str, syntax: Syntax, bytes: &[u8]) -> Result<Step> {
        self.limits.poll()?;
        if self.pending.as_deref() != Some(address) {
            return Err(Error::UnexpectedDocument);
        }
        if self.docs.len() >= self.limits.documents
            || bytes.len() > self.limits.bytes.saturating_sub(self.bytes)
        {
            return Err(Error::Limit);
        }
        let source = std::str::from_utf8(bytes).map_err(|e| Error::Invalid(e.to_string()))?;
        let (format, body) = match syntax {
            Syntax::RdfXml => (oxrdfio::RdfFormat::RdfXml, source.to_owned()),
            Syntax::Functional => (
                oxrdfio::RdfFormat::Turtle,
                functional::map(source, &self.limits)?,
            ),
        };
        let remaining = self.limits.statements.saturating_sub(self.statements);
        let data = crate::load(
            format,
            body.as_bytes(),
            Some(address),
            crate::ContextCache::new(),
            crate::dataset::load::LoadOptions {
                stop: self.limits.stop,
                limits: crate::dataset::load::LoadLimits {
                    statements: Some(remaining),
                    ..Default::default()
                },
                ..Default::default()
            },
        )
        .map_err(|e| match e {
            crate::dataset::LoadError::Cancelled => Error::Cancelled,
            crate::dataset::LoadError::Refused(_) => Error::Limit,
            _ => Error::Invalid(e.to_string()),
        });
        self.limits.poll()?;
        let mut doc = Document {
            rows: vec![],
            name: None,
            version: None,
            imports: BTreeSet::new(),
            incompatible: BTreeSet::new(),
        };
        let mut ids = HashMap::new();
        let graph = GraphName::from(NamedNode::new_unchecked(address.to_owned()));
        let mut header = None;
        for mut q in data?.quads(View::Live) {
            self.limits.poll()?;
            let mut rename = |b: &mut BlankNode| {
                *b = ids
                    .entry(b.clone())
                    .or_insert_with(BlankNode::default)
                    .clone();
            };
            if let NamedOrBlankNode::BlankNode(b) = &mut q.subject {
                rename(b);
            }
            if let Term::BlankNode(b) = &mut q.object {
                rename(b);
            }
            if matches!(
                short(q.predicate.as_str()).as_str(),
                "owl:imports" | "owl:versionIRI" | "owl:incompatibleWith"
            ) && !matches!(q.object, Term::NamedNode(_))
            {
                return Err(Error::Invalid("ontology reference must be an IRI".into()));
            }
            if let Term::NamedNode(v) = &q.object {
                match short(q.predicate.as_str()).as_str() {
                    "owl:imports" => {
                        doc.imports.insert(v.as_str().into());
                    },
                    "owl:versionIRI" => {
                        if doc.version.replace(v.as_str().into()).is_some() {
                            return Err(Error::Invalid("multiple version IRIs".into()));
                        }
                    },
                    "owl:incompatibleWith" => {
                        doc.incompatible.insert(v.as_str().into());
                    },
                    "rdf:type" if short(v.as_str()) == "owl:Ontology" => {
                        if header.replace(q.subject.clone()).is_some() {
                            return Err(Error::Invalid("ambiguous ontology header".into()));
                        }
                        if let NamedOrBlankNode::NamedNode(n) = &q.subject {
                            doc.name = Some(n.as_str().into());
                        }
                    },
                    _ => {},
                }
            }
            q.graph_name = graph.clone();
            doc.rows.push(q);
        }
        self.bytes += bytes.len();
        self.statements += doc.rows.len();
        self.docs.insert(address.into(), doc);
        self.pending = None;
        self.advance()
    }
    /// Choose which document to keep. The rejected import address and its
    /// replacement remain visible to the caller and in the completed closure.
    ///
    /// # Errors
    /// Rejects choices outside the current conflict or removing the root.
    pub fn resolve(&mut self, keep: &str) -> Result<Step> {
        let conflict = self.conflict.as_ref().ok_or(Error::UnexpectedDocument)?;
        let drop = conflict
            .paths
            .iter()
            .filter_map(|p| p.last())
            .find(|addr| addr.as_str() != keep)
            .ok_or(Error::UnexpectedDocument)?;
        if !conflict
            .paths
            .iter()
            .any(|p| p.last().is_some_and(|x| x == keep))
            || drop == &self.root
        {
            return Err(Error::UnexpectedDocument);
        }
        self.choices.insert(drop.clone(), keep.into());
        self.conflict = None;
        self.advance()
    }
    /// Return to a pending request or restart a traversal after interruption.
    ///
    /// # Errors
    /// Returns Cancelled or Limit if the closure cannot be traversed.
    pub fn resume(&mut self) -> Result<Step> {
        self.advance()
    }

    fn advance(&mut self) -> Result<Step> {
        let mut todo = vec![(self.root.clone(), vec![])];
        let mut paths: BTreeMap<String, Vec<String>> = BTreeMap::new();
        while let Some((mut addr, mut path)) = todo.pop() {
            self.limits.poll()?;
            while let Some(choice) = self.choices.get(&addr) {
                addr = choice.clone();
            }
            if paths.contains_key(&addr) {
                continue;
            }
            if path.len() >= self.limits.depth {
                return Err(Error::Limit);
            }
            let Some(doc) = self.docs.get(&addr) else {
                self.pending = Some(addr.clone());
                return Ok(Step::Request(addr));
            };
            path.push(addr.clone());
            for (other, chain) in &paths {
                let prev = &self.docs[other];
                let ids = |d: &Document| (d.name.clone().unwrap_or_default(), d.version.clone());
                let excludes = |a: &Document, b: &Document| {
                    b.name
                        .iter()
                        .chain(&b.version)
                        .any(|v| a.incompatible.contains(v))
                };
                if (doc.name.is_some() && doc.name == prev.name && doc.version != prev.version)
                    || excludes(doc, prev)
                    || excludes(prev, doc)
                {
                    let c = Conflict {
                        paths: [chain.clone(), path],
                        identities: [ids(prev), ids(doc)],
                    };
                    self.conflict = Some(c.clone());
                    return Ok(Step::Conflict(c));
                }
            }
            for target in &doc.imports {
                todo.push((target.clone(), path.clone()));
            }
            paths.insert(addr, path);
        }
        let mut out = Ontology {
            resolutions: self.choices.clone(),
            ..Default::default()
        };
        for addr in paths.keys() {
            let doc = &self.docs[addr];
            out.imports.insert(addr.clone(), doc.imports.clone());
            for q in &doc.rows {
                self.limits.poll()?;
                let fact = Fact::from(q, addr.clone());
                out.by_subject
                    .entry(fact.subject.clone())
                    .or_default()
                    .push(out.facts.len());
                out.facts.push(fact);
                out.rows.push(q.clone());
            }
        }
        Ok(Step::Complete(out))
    }
}
