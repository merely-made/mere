use std::collections::BTreeMap;
use std::fmt;

use eidetic::pack::{BodyValue, Pin, SignerReview, TrustPolicy};
use mere::dataset::{IndexedDataset, IndexedRead, View};
use mere::formats::canon::{CanonError, CanonOptions, canonicalize_quads};
use mere::profile::lens::SelectionRecord;
use mere::profile::load::{
    Limits, LoadRefusal, Profile, ShapePackBody, ShapeSelection, load_local_shape_selection,
    load_shape_selection,
};
use mere::profile::resolve::{PackRef, PackSource};
use mere::profile::{ActiveRuleSet, RuleShapeSelection, load_local_rule_shape_selection};
use mere::rules::shacl::{LowerError, Program, compile};
use oxrdf::{Graph, GraphName, NamedNode, Quad, Term, Triple};

use crate::{CompiledShapes, GraphSelector, ValidationError, ValidationOptions, ValidationReport};

const META_SHAPES: &str = include_str!("../assets/shacl12-shacl.ttl");
const OWL_IMPORTS: NamedNode =
    NamedNode::new_const_unchecked("http://www.w3.org/2002/07/owl#imports");
const SH_ENTAILMENT: NamedNode =
    NamedNode::new_const_unchecked("http://www.w3.org/ns/shacl#entailment");
const SH_RULES: NamedNode =
    NamedNode::new_const_unchecked("http://www.w3.org/ns/shacl#RulesEntailment");
const SH_VIOLATION: NamedNode =
    NamedNode::new_const_unchecked("http://www.w3.org/ns/shacl#Violation");

#[derive(Debug, Clone)]
pub struct PackedShape {
    iri: String,
    pack_pin: Pin,
    graph: Graph,
    rules: Option<Program>,
}

impl PackedShape {
    pub fn iri(&self) -> &str {
        &self.iri
    }

    pub fn pack_pin(&self) -> &Pin {
        &self.pack_pin
    }

    pub fn graph(&self) -> &Graph {
        &self.graph
    }

    /// The rules `sh:entailment` names. The host derives from them before it validates.
    pub fn rules(&self) -> Option<&Program> {
        self.rules.as_ref()
    }
}

#[derive(Debug, Clone)]
pub struct ShapeProfile {
    profile: Profile,
    shapes: BTreeMap<String, PackedShape>,
}

#[derive(Debug)]
pub struct RuleShapeProfile {
    pub rules: Vec<ActiveRuleSet>,
    pub shapes: ShapeProfile,
}

impl RuleShapeProfile {
    /// Read the rules and shapes selected by a local pack.
    ///
    /// # Errors
    /// Propagates selection, limit and shape preparation errors.
    pub fn load_local(bytes: &[u8], limits: &Limits) -> Result<Self, ShapeLoadError> {
        let selected =
            load_local_rule_shape_selection(bytes, limits).map_err(ShapeLoadError::Load)?;
        Self::try_from(selected)
    }
}

impl TryFrom<RuleShapeSelection> for RuleShapeProfile {
    type Error = ShapeLoadError;

    fn try_from(selected: RuleShapeSelection) -> Result<Self, Self::Error> {
        Ok(Self {
            shapes: interpret(selected.shapes)?,
            rules: selected.rules,
        })
    }
}

impl ShapeProfile {
    pub fn profile(&self) -> &Profile {
        &self.profile
    }

    pub fn selection(&self) -> &SelectionRecord {
        &self.profile.selection
    }

    pub fn shapes(&self) -> impl ExactSizeIterator<Item = &PackedShape> {
        self.shapes.values()
    }

    pub fn shape(&self, iri: &str) -> Option<&PackedShape> {
        self.shapes.get(iri)
    }
}

#[derive(Debug)]
pub enum ShapeLoadError {
    Load(LoadRefusal),
    Body {
        pack: String,
    },
    Set {
        pack: String,
        set: String,
        error: ShapeSetError,
    },
    Duplicate {
        set: String,
        packs: [String; 2],
    },
    Missing {
        lens: String,
        set: String,
    },
    NoActiveSet {
        lens: String,
    },
    Meta(ValidationError),
}

#[derive(Debug)]
pub enum ShapeSetError {
    InvalidIri,
    Undeclared,
    ExpectedText,
    Rdf(String),
    NamedGraph,
    Canonicalization(CanonError),
    NonCanonical,
    UnsupportedDirective(NamedNode),
    Rules(LowerError),
    InvalidShape(ValidationError),
    MetaReport(Box<ValidationReport>),
}

impl fmt::Display for ShapeLoadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Load(error) => write!(formatter, "Pack load refused: {error:?}"),
            Self::Body { pack } => write!(formatter, "Pack {pack} must map shape set IRIs to RDF"),
            Self::Set { pack, set, error } => {
                write!(formatter, "Shape set {set} in {pack}: {error}")
            },
            Self::Duplicate { set, packs: [a, b] } => {
                write!(formatter, "Both {a} and {b} declare shape set {set}")
            },
            Self::Missing { lens, set } => write!(formatter, "Lens {lens} needs shape set {set}"),
            Self::NoActiveSet { lens } => write!(formatter, "Lens {lens} selects no shape set"),
            Self::Meta(error) => write!(formatter, "SHACL-SHACL validation failed: {error}"),
        }
    }
}

impl fmt::Display for ShapeSetError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidIri => formatter.write_str("Expected an absolute set IRI"),
            Self::Undeclared => formatter.write_str("Set IRI is outside the provided namespaces"),
            Self::ExpectedText => formatter.write_str("Expected canonical N-Quads text"),
            Self::Rdf(error) => write!(formatter, "Could not parse N-Quads: {error}"),
            Self::NamedGraph => formatter.write_str("A set must contain one default graph"),
            Self::Canonicalization(error) => write!(formatter, "RDFC-1.0 refused the set: {error}"),
            Self::NonCanonical => formatter.write_str("Expected RDFC-1.0 canonical N-Quads"),
            Self::UnsupportedDirective(iri) => write!(formatter, "Unsupported directive {iri}"),
            Self::Rules(error) => write!(formatter, "{error}"),
            Self::InvalidShape(error) => write!(formatter, "Could not compile SHACL: {error}"),
            Self::MetaReport(report) => {
                let findings = report.findings.iter();
                let violations = findings.filter(|f| f.severity.as_str() == SH_VIOLATION.as_str());
                let count = violations.count();
                write!(formatter, "SHACL-SHACL found {count} problems")
            },
        }
    }
}

impl std::error::Error for ShapeLoadError {}

/// Load and prepare the shapes named by the lens.
///
/// # Errors
/// Returns an error if loading, trust checks or shape preparation fail.
pub fn load_shape_profile<R: SignerReview>(
    lens: &PackRef,
    source: &dyn PackSource,
    policy: &TrustPolicy<R>,
    limits: &Limits,
) -> Result<ShapeProfile, ShapeLoadError> {
    interpret(load_shape_selection(lens, source, policy, limits).map_err(ShapeLoadError::Load)?)
}

/// Prepare the active sets of a local shape pack.
///
/// # Errors
/// Rejects an empty selection and propagates loading and preparation errors.
pub fn load_local_shape_pack(
    bytes: &[u8],
    limits: &Limits,
) -> Result<ShapeProfile, ShapeLoadError> {
    let selected = load_local_shape_selection(bytes, limits).map_err(ShapeLoadError::Load)?;
    if selected.profile.lens.shapes.is_empty() {
        return Err(ShapeLoadError::NoActiveSet {
            lens: selected.profile.selection.lens.id,
        });
    }
    interpret(selected)
}

/// Canonicalize the shapes as a single default graph.
///
/// # Errors
/// Propagates canonicalization errors, including work limits.
pub fn canonical_shape_nquads(graph: &Graph) -> Result<String, CanonError> {
    let quads: Vec<Quad> = graph
        .iter()
        .map(|triple| triple.in_graph(GraphName::DefaultGraph))
        .collect();
    Ok(canonicalize_quads(&quads, &CanonOptions::default())?.nquads)
}

fn interpret(selected: ShapeSelection) -> Result<ShapeProfile, ShapeLoadError> {
    let mut declared: BTreeMap<String, PackedShape> = BTreeMap::new();
    if !selected.packs.is_empty() {
        let meta = meta_shapes().map_err(ShapeLoadError::Meta)?;
        for pack in &selected.packs {
            let BodyValue::Map(sets) = &pack.body else {
                return Err(ShapeLoadError::Body {
                    pack: pack.pin.id.clone(),
                });
            };
            for (iri, text) in sets {
                let refusal = |error| ShapeLoadError::Set {
                    pack: pack.pin.id.clone(),
                    set: iri.clone(),
                    error,
                };
                if let Some(prior) = declared.get(iri) {
                    return Err(ShapeLoadError::Duplicate {
                        set: iri.clone(),
                        packs: [prior.pack_pin.id.clone(), pack.pin.id.clone()],
                    });
                }
                let (graph, rules) = check_set(pack, iri, text, &meta).map_err(refusal)?;
                declared.insert(
                    iri.clone(),
                    PackedShape {
                        iri: iri.clone(),
                        pack_pin: pack.pin.clone(),
                        graph,
                        rules,
                    },
                );
            }
        }
    }
    let shapes = selected
        .profile
        .lens
        .shapes
        .iter()
        .map(|iri| {
            declared
                .remove(iri)
                .map(|shape| (iri.clone(), shape))
                .ok_or_else(|| ShapeLoadError::Missing {
                    lens: selected.profile.selection.lens.id.clone(),
                    set: iri.clone(),
                })
        })
        .collect::<Result<_, _>>()?;
    Ok(ShapeProfile {
        profile: selected.profile,
        shapes,
    })
}

fn check_set(
    pack: &ShapePackBody,
    iri: &str,
    value: &BodyValue,
    meta: &CompiledShapes,
) -> Result<(Graph, Option<Program>), ShapeSetError> {
    NamedNode::new(iri.to_owned()).map_err(|_| ShapeSetError::InvalidIri)?;
    if !pack
        .provides
        .iter()
        .any(|namespace| iri.starts_with(namespace.as_str()))
    {
        return Err(ShapeSetError::Undeclared);
    }
    let BodyValue::Text(text) = value else {
        return Err(ShapeSetError::ExpectedText);
    };
    let data =
        mere::parse_nquads(text, None).map_err(|error| ShapeSetError::Rdf(error.to_string()))?;
    if data
        .quads(View::Live)
        .any(|quad| quad.graph_name != GraphName::DefaultGraph)
    {
        return Err(ShapeSetError::NamedGraph);
    }
    let graph = graph_from(&data);
    let canonical = canonical_shape_nquads(&graph).map_err(ShapeSetError::Canonicalization)?;
    if canonical != *text {
        return Err(ShapeSetError::NonCanonical);
    }
    if graph.triples_for_predicate(&OWL_IMPORTS).next().is_some() {
        return Err(ShapeSetError::UnsupportedDirective(OWL_IMPORTS));
    }
    let rules = entailed_rules(&graph)?;
    let report = check_syntax(data, meta).map_err(ShapeSetError::InvalidShape)?;
    if !report.conforms {
        return Err(ShapeSetError::MetaReport(Box::new(report)));
    }
    CompiledShapes::new(&graph).map_err(ShapeSetError::InvalidShape)?;
    Ok((graph, rules))
}

fn meta_shapes() -> Result<CompiledShapes, ValidationError> {
    let shapes = mere::parse_turtle(META_SHAPES, None).map_err(crate::validation_error)?;
    CompiledShapes::new(&graph_from(&shapes))
}

/// The warnings are about what the specification only advises against, such as an empty `sh:in`.
fn check_syntax(
    shapes: IndexedDataset,
    meta: &CompiledShapes,
) -> Result<ValidationReport, ValidationError> {
    let options = ValidationOptions {
        conformance_disallows: Some(vec![SH_VIOLATION]),
        ..ValidationOptions::default()
    };
    let shapes = IndexedRead::asserted(shapes, View::Live);
    meta.validate(shapes, GraphSelector::Default, &options)
}

fn entailed_rules(graph: &Graph) -> Result<Option<Program>, ShapeSetError> {
    let sets = graph
        .triples_for_predicate(&SH_ENTAILMENT)
        .map(|triple| match triple.object {
            Term::NamedNode(regime)
                if regime == SH_RULES
                    || graph
                        .triples_for_subject(&regime.clone().into())
                        .next()
                        .is_some() =>
            {
                Ok(regime)
            },
            _ => Err(ShapeSetError::UnsupportedDirective(SH_ENTAILMENT)),
        })
        .collect::<Result<Vec<NamedNode>, _>>()?;
    if sets.is_empty() {
        return Ok(None);
    }
    compile(graph, &sets)
        .map(Some)
        .map_err(ShapeSetError::Rules)
}

fn graph_from(dataset: &IndexedDataset) -> Graph {
    dataset
        .quads(View::Live)
        .map(|quad| Triple::new(quad.subject, quad.predicate, quad.object))
        .collect()
}

#[cfg(test)]
#[path = "shape_pack_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "shape_rules_tests.rs"]
mod rule_tests;
