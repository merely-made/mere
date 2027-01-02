//! Which nodes are checked against which shapes.

use std::fmt;

use oxrdf::{BlankNode, NamedNode, NamedOrBlankNode, Term};
use prefixmap::{IriRef, PrefixMap};
use rudof_iri::IriS;
use shex_ast::ShapeExprLabel;
use shex_ast::ast::object_value::ObjectValue;
use shex_ast::ir::shape_label;
use shex_ast::shapemap::{NodeSelector, Pattern, SHACLPathRef, ShapeSelector};

use crate::{CompiledSchema, ValidationError, literal, validation_error};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShapeMap(pub Vec<(Nodes, ShapeLabel)>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Nodes {
    /// A node, which the data does not need to have.
    Node(Term),
    /// All that have the predicate, or that have it with this object.
    SubjectsOf {
        predicate: NamedNode,
        object: Option<Term>,
    },
    /// All values of the predicate, or those of this subject.
    ObjectsOf {
        subject: Option<NamedOrBlankNode>,
        predicate: NamedNode,
    },
}

/// The name of a shape in a schema.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ShapeLabel {
    /// The one that the schema names as its start.
    Start,
    Named(NamedOrBlankNode),
}

impl fmt::Display for ShapeLabel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Start => f.write_str("START"),
            Self::Named(name) => name.fmt(f),
        }
    }
}

/// The start comes first, then those with an address.
fn key(label: &ShapeLabel) -> (usize, &str) {
    match label {
        ShapeLabel::Start => (0, ""),
        ShapeLabel::Named(NamedOrBlankNode::NamedNode(name)) => (1, name.as_str()),
        ShapeLabel::Named(NamedOrBlankNode::BlankNode(node)) => (2, node.as_str()),
    }
}

impl Ord for ShapeLabel {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        key(self).cmp(&key(other))
    }
}

impl PartialOrd for ShapeLabel {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl From<&shape_label::ShapeLabel> for ShapeLabel {
    fn from(label: &shape_label::ShapeLabel) -> Self {
        match label {
            shape_label::ShapeLabel::Iri(iri) => Self::Named(named(iri).into()),
            shape_label::ShapeLabel::BNode(node) => {
                Self::Named(BlankNode::new_unchecked(node.value().to_owned()).into())
            },
            shape_label::ShapeLabel::Start => Self::Start,
        }
    }
}

impl From<&ShapeLabel> for shape_label::ShapeLabel {
    fn from(label: &ShapeLabel) -> Self {
        match label {
            ShapeLabel::Start => Self::Start,
            ShapeLabel::Named(NamedOrBlankNode::NamedNode(name)) => {
                Self::Iri(IriS::new_unchecked(name.as_str()))
            },
            ShapeLabel::Named(NamedOrBlankNode::BlankNode(node)) => {
                Self::BNode(shex_ast::BNode::new(node.as_str()))
            },
        }
    }
}

fn named(iri: &IriS) -> NamedNode {
    NamedNode::new_unchecked(iri.as_str().to_owned())
}

impl CompiledSchema {
    /// Reads a shape map in the compact syntax, such as `<http://a.example/x>@<S>, {FOCUS a ex:Person}@START`.
    ///
    /// `prefixes` and `base` are for the nodes. For the shapes, those of the schema are taken.
    ///
    /// # Errors
    ///
    /// If the text is not a shape map, or if it selects nodes by a query or by a path of several steps.
    pub fn shape_map(
        &self,
        text: &str,
        prefixes: &[(String, NamedNode)],
        base: Option<&NamedNode>,
    ) -> Result<ShapeMap, ValidationError> {
        let mut of_nodes = PrefixMap::new();
        for (prefix, name) in prefixes {
            of_nodes.add_prefix(prefix.as_str(), IriS::new_unchecked(name.as_str()));
        }
        let base = base.map(|base| IriS::new_unchecked(base.as_str()));
        let map = shex_ast::ShapeMapParser::parse(
            text,
            &Some(of_nodes),
            &base,
            &Some(self.prefixes.clone()),
            &Some(self.base.clone()),
        );
        let map = map.map_err(validation_error)?;
        let pairs = map.iter().map(|pair| {
            let nodes = nodes(&pair.node_selector)?;
            Ok((nodes, label(&pair.shape_selector)?))
        });
        pairs.collect::<Result<_, _>>().map(ShapeMap)
    }
}

fn label(selector: &ShapeSelector) -> Result<ShapeLabel, ValidationError> {
    Ok(match selector {
        ShapeSelector::Start | ShapeSelector::Label(ShapeExprLabel::Start) => ShapeLabel::Start,
        ShapeSelector::Label(ShapeExprLabel::IriRef { value }) => {
            ShapeLabel::Named(resolved(value)?.into())
        },
        ShapeSelector::Label(ShapeExprLabel::BNode { value }) => {
            ShapeLabel::Named(BlankNode::new_unchecked(value.value().to_owned()).into())
        },
    })
}

fn resolved(iri: &IriRef) -> Result<NamedNode, ValidationError> {
    iri.get_iri().map(named).map_err(validation_error)
}

fn term(value: &ObjectValue) -> Result<Term, ValidationError> {
    Ok(match value {
        ObjectValue::IriRef(iri) => resolved(iri)?.into(),
        ObjectValue::TripleTerm(triple) => oxrdf::Triple::new(
            resolved(&triple.subject)?,
            resolved(&triple.predicate)?,
            term(&triple.object)?,
        )
        .into(),
        ObjectValue::Literal(value) => literal(value.clone()).into(),
    })
}

fn exact(pattern: &Pattern) -> Result<Term, ValidationError> {
    match pattern {
        Pattern::Node(value) => term(value),
        Pattern::BNode(label) => Ok(BlankNode::new_unchecked(label.clone()).into()),
        Pattern::TripleTerm(triple) => triple_term(triple),
        Pattern::Wildcard | Pattern::Focus => Err(ValidationError(
            "A triple term used as a node must name each part".to_owned(),
        )),
    }
}

fn triple_term(triple: &shex_ast::shapemap::TripleTermPattern) -> Result<Term, ValidationError> {
    let subject = NamedOrBlankNode::try_from(exact(&triple.subject)?).map_err(validation_error)?;
    Ok(oxrdf::Triple::new(
        subject,
        resolved(&triple.predicate)?,
        exact(&triple.object)?,
    )
    .into())
}

fn nodes(selector: &NodeSelector) -> Result<Nodes, ValidationError> {
    let cannot = |what: &str| ValidationError(format!("{what} cannot select nodes: {selector}"));
    let (subject, path, object) = match selector {
        NodeSelector::Node(value) => return term(value).map(Nodes::Node),
        NodeSelector::TripleTerm(triple) => return triple_term(triple).map(Nodes::Node),
        NodeSelector::BNode(name) => {
            return Ok(Nodes::Node(BlankNode::new_unchecked(name.clone()).into()));
        },
        NodeSelector::TriplePattern {
            subject,
            path,
            object,
        } => (subject, path, object),
        NodeSelector::Sparql { .. } | NodeSelector::Generic { .. } => {
            return Err(cannot("a query"));
        },
    };
    let SHACLPathRef::Predicate { pred } = path else {
        return Err(cannot("a path of several steps"));
    };
    let predicate = resolved(pred)?;
    let other = |pattern: &Pattern| match pattern {
        Pattern::Node(_) | Pattern::BNode(_) | Pattern::TripleTerm(_) => exact(pattern).map(Some),
        Pattern::Wildcard => Ok(None),
        Pattern::Focus => Err(cannot("a pattern with FOCUS twice")),
    };
    match (subject, object) {
        (Pattern::Focus, object) => {
            let object = other(object)?;
            Ok(Nodes::SubjectsOf { predicate, object })
        },
        (subject, Pattern::Focus) => {
            let subject = match other(subject)? {
                None => None,
                Some(Term::NamedNode(name)) => Some(name.into()),
                Some(Term::BlankNode(node)) => Some(node.into()),
                Some(_) => return Err(cannot("a literal as subject")),
            };
            Ok(Nodes::ObjectsOf { subject, predicate })
        },
        _ => Err(cannot("a pattern without FOCUS")),
    }
}
