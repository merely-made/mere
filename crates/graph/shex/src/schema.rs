//! Schemas, as they are written and ready to check data with.

use std::any::Any;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

use oxrdf::NamedNode;
use prefixmap::{IriRef, PrefixMap};
use rbe::{Component, MatchCond};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::utils::RDFRegex;
use serde_json::Value;
use shex_ast::ast::{self, SemAct, ShapeExpr, TripleExpr};
use shex_ast::cond_kind::CondKind;
use shex_ast::ir::ast2ir::AST2IR;
use shex_ast::ir::external_resolver::{ExternalShapeResolverRegistry, SchemaExternalResolver};
use shex_ast::ir::schema_ir::SchemaIR;
use shex_ast::ir::sem_act;
pub use shex_ast::ir::semantic_action_context::SemanticActionContext;
pub use shex_ast::ir::semantic_action_error::SemanticActionError;
pub use shex_ast::ir::semantic_action_extension::SemanticActionExtension;
use shex_ast::ir::semantic_actions_registry::SemanticActionsRegistry;
use shex_ast::ir::{shape, shape_expr};
use shex_ast::{Cond, ResolveMethod, ShExParser, ShapeLabelIdx};

use crate::forbidden;

/// The fields of ShExJ that have addresses, by <http://www.w3.org/ns/shex.jsonld>.
const ADDRESSES: [&str; 14] = [
    "datatype",
    "expression",
    "expressions",
    "extends",
    "extra",
    "id",
    "name",
    "object",
    "predicate",
    "shapeExpr",
    "shapeExprs",
    "start",
    "valueExpr",
    "values",
];

/// How a schema is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SchemaFormat {
    /// The compact syntax.
    ShExC,
    /// JSON.
    ShExJ,
}

/// A schema as it is written.
#[derive(Clone, Debug)]
pub struct Schema {
    pub(crate) ast: ast::Schema,
    address: NamedNode,
    imports: Vec<NamedNode>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SchemaError {
    /// The schema breaks a rule of the specification, or asks for more than a check can do.
    Invalid(String),
    /// Schemas that have to be in [`Parts::imports`] too.
    Missing(Vec<NamedNode>),
}

impl fmt::Display for SchemaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(why) => f.write_str(why),
            Self::Missing(schemas) => {
                f.write_str("the schema imports others that were not given:")?;
                schemas.iter().try_for_each(|it| write!(f, " {it}"))
            },
        }
    }
}

impl std::error::Error for SchemaError {}

pub(crate) fn invalid(why: impl fmt::Display) -> SchemaError {
    SchemaError::Invalid(why.to_string())
}

fn iri(address: &NamedNode) -> IriS {
    IriS::new_unchecked(address.as_str())
}

/// Makes the relative addresses of a field in ShExJ absolute, and says whether it had some.
fn resolve(field: &str, value: &mut Value, base: &IriS) -> bool {
    match value {
        Value::String(text) if ADDRESSES.contains(&field) => {
            // The label of a blank node is neither whole nor relative.
            if IriS::new(text).is_err()
                && let Ok(whole) = base.resolve_str(text)
            {
                whole.as_str().clone_into(text);
                return true;
            }
            false
        },
        Value::Array(items) => {
            let resolved = items.iter_mut().map(|it| resolve(field, it, base));
            resolved.fold(false, |any, it| any | it)
        },
        Value::Object(fields) => {
            let resolved = fields.iter_mut().map(|(name, it)| resolve(name, it, base));
            resolved.fold(false, |any, it| any | it)
        },
        _ => false,
    }
}

impl Schema {
    /// Reads a schema. Its relative addresses start from `address`, by which others can import it.
    ///
    /// # Errors
    ///
    /// If the text is not a schema.
    pub fn parse(
        text: &str,
        format: SchemaFormat,
        address: NamedNode,
    ) -> Result<Self, SchemaError> {
        let base = iri(&address);
        let ast = match format {
            SchemaFormat::ShExC => {
                ShExParser::parse(text, Some(base.clone()), &base).map_err(invalid)
            },
            SchemaFormat::ShExJ => {
                // What can't be read here gets its error below.
                let mut value = serde_json::from_str(text).unwrap_or_default();
                let whole = resolve("", &mut value, &base).then(|| value.to_string());
                ast::Schema::from_json_str(whole.as_deref().unwrap_or(text)).map_err(invalid)
            },
        }?;
        let imports = ast.imports_resolved(&Some(base)).map_err(invalid)?;
        let imports = imports
            .iter()
            .map(|it| NamedNode::new_unchecked(it.as_str()));
        Ok(Self {
            imports: imports.collect(),
            ast,
            address,
        })
    }

    pub fn address(&self) -> &NamedNode {
        &self.address
    }

    /// The schemas that this one imports itself.
    pub fn imports(&self) -> &[NamedNode] {
        &self.imports
    }
}

/// What a schema gets from elsewhere.
#[derive(Default)]
pub struct Parts {
    /// The schemas that it imports, and those that these import.
    pub imports: Vec<Schema>,
    /// Has definitions of `EXTERNAL` shapes under their labels. A node never conforms to one that has no definition.
    pub externals: Option<Schema>,
    /// What runs the semantic actions. Those that nothing here is for are passed over, see
    /// [`CompiledSchema::ignored_actions`]. The actions of a shape run in the order of the schema, and for the values of
    /// a property in the order of the data, after those of the shapes that it refers to. An action can run again for a
    /// triple that it saw before, when a node is checked again. One that a shape has twice for the same triple, with the
    /// same code, runs once.
    pub extensions: Vec<Box<dyn SemanticActionExtension + Send + Sync>>,
}

/// A schema with all of its parts, ready to check data with as often as needed.
#[derive(Debug)]
pub struct CompiledSchema {
    /// Without start actions, as rudof runs them for each node.
    pub(crate) ir: SchemaIR,
    /// Where relative addresses in the schema start from.
    pub(crate) base: IriS,
    pub(crate) prefixes: PrefixMap,
    pub(crate) start_actions: Vec<sem_act::SemAct>,
    pub(crate) registry: Arc<SemanticActionsRegistry>,
    /// The names of all semantic actions.
    pub(crate) actions: Vec<IriS>,
    ignored: Vec<NamedNode>,
    /// The conditions of the node constraints.
    pub(crate) constraints: HashMap<usize, Cond>,
    /// By their text and their flags.
    pub(crate) patterns: HashMap<(String, Option<String>), RDFRegex>,
    /// See [`forbidden::odd`].
    pub(crate) odd: Vec<bool>,
}

impl CompiledSchema {
    /// # Errors
    ///
    /// If the schema breaks a rule of the specification, or if an import is missing.
    pub fn new(schema: &Schema, parts: Parts) -> Result<Self, SchemaError> {
        let schemas = with_imports(schema, &parts.imports)?;
        let mut labels = HashSet::new();
        for (at, schema) in schemas.iter().enumerate() {
            if at > 0 && schema.ast.start_actions().is_some() {
                let address = &schema.address;
                return Err(invalid(format!(
                    "{address} is imported, but has start actions"
                )));
            }
            for declared in schema.ast.shapes().into_iter().flatten() {
                if let Some(label) = labels.replace(declared.id) {
                    return Err(invalid(format!(
                        "the shape {label} is defined more than once"
                    )));
                }
            }
        }

        let mut names = Actions::default();
        for schema in schemas.iter().copied().chain(&parts.externals) {
            names.of_schema(&schema.ast);
        }
        let mut registry = SemanticActionsRegistry::new().with(parts.extensions);
        let given = registry.clone();
        let is_ignored = |name: &IriS| given.find_code(name).is_err();
        let actions: Vec<_> = names.0.into_iter().collect();
        let ignored: Vec<_> = actions
            .iter()
            .filter(|it| is_ignored(it))
            .cloned()
            .collect();
        for name in &ignored {
            registry.register(Box::new(PassedOver(name.clone())));
        }

        let root = iri(&schema.address);
        let ast = |it: &&Schema| (iri(&it.address), it.ast.clone());
        let mut imports: HashMap<_, _> = schemas.iter().skip(1).map(ast).collect();
        // What it says is there already if another one imports it.
        imports.insert(root.clone(), ast::Schema::new(&root));
        let externals = parts.externals.map(|it| {
            let resolver = SchemaExternalResolver::from_schema(it.address.as_str(), it.ast);
            ExternalShapeResolverRegistry::empty().with_resolver(resolver)
        });
        let mut ir = SchemaIR::new(registry.clone());
        let registry = Arc::new(registry);
        AST2IR::with_registry(&ResolveMethod::Given(Arc::new(imports)), registry.clone())
            .compile(
                &schema.ast,
                &root,
                &Some(root.clone()),
                &mut ir,
                &externals.unwrap_or_default(),
            )
            .map_err(invalid)?;
        let start_actions = ir.start_acts().clone();
        ir.set_start_actions(Vec::new());

        let mut constraints = HashMap::new();
        let mut patterns = HashMap::new();
        for at in 0..ir.shapes_counter() {
            match expression(&ir, at) {
                shape_expr::ShapeExpr::NodeConstraint(constraint) => {
                    let cond = constraint.cond();
                    add_patterns(&cond, &mut patterns)?;
                    constraints.insert(at, cond);
                },
                shape_expr::ShapeExpr::Shape(shape) => {
                    for (.., cond) in shape.triple_expr().components() {
                        add_patterns(cond, &mut patterns)?;
                    }
                },
                _ => {},
            }
        }
        Ok(Self {
            odd: forbidden::odd(&ir)?,
            ir,
            base: schema.ast.base().unwrap_or(root),
            prefixes: schema.ast.prefixmap().unwrap_or_default(),
            start_actions,
            registry,
            actions,
            ignored: ignored
                .iter()
                .map(|it| NamedNode::new_unchecked(it.as_str()))
                .collect(),
            constraints,
            patterns,
        })
    }

    /// The names of the semantic actions that a check passes over, as nothing runs them.
    pub fn ignored_actions(&self) -> &[NamedNode] {
        &self.ignored
    }

    /// How many shapes there are, with those that have no label.
    pub(crate) fn len(&self) -> usize {
        self.ir.shapes_counter()
    }

    pub(crate) fn expression(&self, at: usize) -> &shape_expr::ShapeExpr {
        expression(&self.ir, at)
    }

    /// Whether something runs one of the actions in a condition.
    pub(crate) fn acts(&self, cond: &Cond) -> bool {
        match cond {
            MatchCond::Single(one) => match one.kind() {
                Some(CondKind::SemAct { name, .. }) => {
                    !self.ignored.iter().any(|it| it.as_str() == name.as_str())
                },
                _ => false,
            },
            MatchCond::Ref(_) => false,
            MatchCond::And(conds) => conds.iter().any(|it| self.acts(it)),
        }
    }

    /// Whether something runs one of the actions of a shape with triple constraints.
    pub(crate) fn shape_acts(&self, shape: &shape::Shape) -> bool {
        let table = shape.triple_expr();
        let all: Vec<Component> = table
            .components()
            .map(|(component, ..)| component)
            .collect();
        let mut conds = table.components().map(|(.., cond)| cond);
        conds.any(|it| self.acts(it)) || table.group_conditions(&all).any(|it| self.acts(it))
    }
}

pub(crate) fn expression(ir: &SchemaIR, at: usize) -> &shape_expr::ShapeExpr {
    let info = ir.find_shape_idx(&ShapeLabelIdx::from(at));
    info.map_or(&shape_expr::ShapeExpr::Empty, |info| info.expr())
}

/// The schema and all that it needs, each once.
fn with_imports<'a>(
    schema: &'a Schema,
    given: &'a [Schema],
) -> Result<Vec<&'a Schema>, SchemaError> {
    let given: HashMap<_, _> = given.iter().map(|it| (&it.address, it)).collect();
    let mut seen = HashSet::from([&schema.address]);
    let mut missing = Vec::new();
    let mut all = vec![schema];
    let mut next = 0;
    while let Some(schema) = all.get(next).copied() {
        next += 1;
        for address in &schema.imports {
            if seen.insert(address) {
                match given.get(address) {
                    Some(schema) => all.push(schema),
                    None => missing.push(address.clone()),
                }
            }
        }
    }
    match missing.is_empty() {
        true => Ok(all),
        false => Err(SchemaError::Missing(missing)),
    }
}

/// rudof takes a pattern that it cannot read for one that nothing matches.
fn add_patterns(
    cond: &Cond,
    patterns: &mut HashMap<(String, Option<String>), RDFRegex>,
) -> Result<(), SchemaError> {
    match cond {
        MatchCond::Single(one) => {
            if let Some(CondKind::Pattern { regex, flags, .. }) = one.kind() {
                let pattern = RDFRegex::new(regex, flags.as_deref()).map_err(invalid)?;
                patterns.insert((regex.clone(), flags.clone()), pattern);
            }
            Ok(())
        },
        MatchCond::Ref(_) => Ok(()),
        MatchCond::And(conds) => conds.iter().try_for_each(|it| add_patterns(it, patterns)),
    }
}

/// Stands in for what runs an action, as rudof does not take a schema with an action that nothing runs.
struct PassedOver(IriS);

impl SemanticActionExtension for PassedOver {
    fn action_iri(&self) -> IriS {
        self.0.clone()
    }

    fn run_action(
        &self,
        _: Option<&str>,
        _: &SemanticActionContext,
    ) -> Result<(), SemanticActionError> {
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// The names of the semantic actions of schemas.
#[derive(Default)]
struct Actions(BTreeSet<IriS>);

impl Actions {
    fn of_schema(&mut self, schema: &ast::Schema) {
        self.add(&schema.start_actions());
        schema.start().iter().for_each(|it| self.of_shape(it));
        let shapes = schema.shapes().unwrap_or_default();
        shapes.iter().for_each(|it| self.of_shape(&it.shape_expr));
    }

    fn of_shape(&mut self, shape: &ShapeExpr) {
        match shape {
            ShapeExpr::ShapeOr { shape_exprs } | ShapeExpr::ShapeAnd { shape_exprs } => {
                shape_exprs.iter().for_each(|it| self.of_shape(&it.se));
            },
            ShapeExpr::ShapeNot { shape_expr } => self.of_shape(&shape_expr.se),
            ShapeExpr::NodeConstraint(constraint) => self.add(&constraint.sem_acts()),
            ShapeExpr::Shape(shape) => {
                self.add(&shape.sem_acts);
                shape
                    .expression
                    .iter()
                    .for_each(|it| self.of_triples(&it.te));
            },
            ShapeExpr::External | ShapeExpr::Ref(_) => {},
        }
    }

    fn of_triples(&mut self, expression: &TripleExpr) {
        match expression {
            TripleExpr::EachOf {
                expressions,
                sem_acts,
                ..
            }
            | TripleExpr::OneOf {
                expressions,
                sem_acts,
                ..
            } => {
                self.add(sem_acts);
                expressions.iter().for_each(|it| self.of_triples(&it.te));
            },
            TripleExpr::TripleConstraint {
                value_expr,
                sem_acts,
                ..
            } => {
                self.add(sem_acts);
                value_expr.iter().for_each(|it| self.of_shape(it));
            },
            TripleExpr::Ref(_) => {},
        }
    }

    fn add(&mut self, actions: &Option<Vec<SemAct>>) {
        for action in actions.iter().flatten() {
            if let IriRef::Iri(name) = action.name() {
                self.0.insert(name);
            }
        }
    }
}
