//! ShEx's own tests: <https://github.com/shexSpec/shexTest>.

use std::any::Any;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use mere::dataset::{IndexedDataset, IndexedRead};
use oxrdf::vocab::xsd;
use oxrdf::{BlankNode, GraphName, Literal, NamedNode, NamedOrBlankNode, Term};
use oxttl::TurtleParser;
use rudof_iri::IriS;
use serde_json::Value;

use super::read;
use crate::{
    CompiledSchema, GraphSelector, Nodes, Parts, Schema, SchemaError, SchemaFormat,
    SemanticActionContext, SemanticActionError, SemanticActionExtension, ShapeLabel, ShapeMap,
    ValidationOptions,
};

const PIN: &str = "1d01117871400459f1115fadf053145f6759020b";

/// An address for the folder of the suite.
const ROOT: &str = "http://suite.example/";

pub(super) struct Suite(PathBuf);

impl Suite {
    pub(super) fn new() -> Self {
        let folder = mere_test_suites::suite("shexTest");
        mere_test_suites::assert_pinned(&folder, ".", PIN);
        Self(folder)
    }

    pub(super) fn read(&self, file: &str) -> String {
        let path = self.0.join(file);
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    pub(super) fn entries(&self, part: &str) -> Vec<Value> {
        let manifest: Value =
            serde_json::from_str(&self.read(&file(part, "manifest.jsonld"))).unwrap();
        manifest["@graph"][0]["entries"].as_array().unwrap().clone()
    }

    /// Reads a schema, whose address does not have the ending of the file.
    fn schema(&self, file: &str, format: SchemaFormat) -> Result<Schema, SchemaError> {
        let name = file.rsplit_once('.').map_or(file, |(name, _)| name);
        let ending = match format {
            SchemaFormat::ShExC => "shex",
            SchemaFormat::ShExJ => "json",
        };
        let address = NamedNode::new_unchecked(format!("{ROOT}{name}"));
        Schema::parse(&self.read(&format!("{name}.{ending}")), format, address)
    }

    fn compiled(
        &self,
        file: &str,
        format: SchemaFormat,
        mut parts: Parts,
    ) -> Result<CompiledSchema, SchemaError> {
        let schema = self.schema(file, format)?;
        let mut next: Vec<_> = schema.imports().to_vec();
        while let Some(address) = next.pop() {
            if &address != schema.address()
                && parts.imports.iter().all(|it| it.address() != &address)
            {
                let name = address.as_str().strip_prefix(ROOT).unwrap();
                let imported = self.schema(&format!("{name}."), format)?;
                next.extend_from_slice(imported.imports());
                parts.imports.push(imported);
            }
        }
        CompiledSchema::new(&schema, parts)
    }

    pub(super) fn data(&self, entry: &Value) -> IndexedRead {
        let text = self.read(&action(entry, "data").unwrap());
        let base = format!("{ROOT}validation/");
        // Some languages have a part that is too long.
        let parser = TurtleParser::new().lenient().with_base_iri(&base).unwrap();
        let triples = parser.for_slice(text.as_bytes());
        let quads = triples.map(|it| (it.unwrap().in_graph(GraphName::DefaultGraph), true));
        read(IndexedDataset::from_quads(quads))
    }

    pub(super) fn map(&self, entry: &Value) -> ShapeMap {
        let mut pairs = Vec::new();
        if let Some(map) = action(entry, "map") {
            let map: Value = serde_json::from_str(&self.read(&map)).unwrap();
            for pair in map.as_array().unwrap() {
                let [of, shape] = ["node", "shape"].map(|key| node(pair[key].as_str().unwrap()));
                pairs.push((Nodes::Node(of.into()), ShapeLabel::Named(shape)));
            }
        }
        let action = &entry["action"];
        if let Some(focus) = action.get("focus") {
            let focus = match focus.as_str() {
                Some(name) => node(name).into(),
                None => {
                    let datatype =
                        NamedNode::new_unchecked(focus["@type"].as_str().unwrap().to_owned());
                    let text = focus["@value"].as_str().unwrap();
                    Literal::new_typed_unchecked(text.to_owned(), datatype).into()
                },
            };
            let shape = action["shape"].as_str();
            let shape = shape.map_or(ShapeLabel::Start, |name| ShapeLabel::Named(node(name)));
            pairs.push((Nodes::Node(focus), shape));
        }
        ShapeMap(pairs)
    }
}

/// A file as another one in a folder of the suite names it.
fn file(folder: &str, name: &str) -> String {
    let above = name.strip_prefix("../").map(str::to_owned);
    above.unwrap_or_else(|| format!("{folder}/{name}"))
}

/// A file that a validation test names.
pub(super) fn action(entry: &Value, key: &str) -> Option<String> {
    let name = entry["action"][key].as_str();
    name.map(|name| file("validation", name))
}

/// Prints and fails as <https://shexspec.github.io/extensions/Test/> says.
struct Test(Arc<Mutex<Vec<String>>>);

impl SemanticActionExtension for Test {
    fn action_iri(&self) -> IriS {
        IriS::new_unchecked("http://shex.io/extensions/Test/")
    }

    fn run_action(
        &self,
        code: Option<&str>,
        context: &SemanticActionContext,
    ) -> Result<(), SemanticActionError> {
        let Some(code) = code else {
            return Ok(());
        };
        let (action, what) = code.trim().split_once('(').unwrap();
        let what = what.strip_suffix(')').unwrap().trim();
        let node = |node: Option<shex_ast::Node>| {
            let node = node.expect("the action is about a triple");
            match Term::from(node.as_object().clone()) {
                Term::NamedNode(name) => name.as_str().to_owned(),
                Term::Literal(it) if it.datatype() == &xsd::STRING => it.value().to_owned(),
                Term::Literal(it) => format!("\"{}\"^^{}", it.value(), it.datatype().as_str()),
                other => other.to_string(),
            }
        };
        let text = match what {
            "s" => node(context.s()),
            "p" => context.p().unwrap().iri().as_str().to_owned(),
            "o" => node(context.o()),
            "n" => node(context.n()),
            text => {
                let text = text.strip_prefix('"').unwrap().strip_suffix('"').unwrap();
                text.replace("\\\\", "\\").replace("\\\"", "\"")
            },
        };
        self.0.lock().unwrap().push(text.clone());
        match action {
            "fail" => Err(SemanticActionError::FailAction { message: text }),
            _ => Ok(()),
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// A node or a shape as the manifest names it.
fn node(text: &str) -> NamedOrBlankNode {
    match text.strip_prefix("_:") {
        Some(label) => BlankNode::new_unchecked(label.to_owned()).into(),
        None if text.starts_with("http") => NamedNode::new_unchecked(text.to_owned()).into(),
        None => NamedNode::new_unchecked(format!("{ROOT}validation/{text}")).into(),
    }
}

fn validation(suite: &Suite, entry: &Value, format: SchemaFormat) -> Result<(), String> {
    let externals = action(entry, "shapeExterns").map(|name| {
        let address = NamedNode::new_unchecked(format!("{ROOT}{name}"));
        Schema::parse(&suite.read(&name), SchemaFormat::ShExC, address).unwrap()
    });
    let printed = Arc::<Mutex<_>>::default();
    let parts = Parts {
        externals,
        extensions: vec![Box::new(Test(printed.clone()))],
        ..Parts::default()
    };
    let schema = suite.compiled(&action(entry, "schema").unwrap(), format, parts);
    let schema = schema.map_err(|error| error.to_string())?;
    let (data, map) = (suite.data(entry), suite.map(entry));
    let options = ValidationOptions::default();
    let report = schema.validate(data, GraphSelector::Default, &map, &options);
    let report = report.map_err(|error| error.to_string())?;

    let expected = entry["@type"] == "sht:ValidationTest";
    if report.conforms != expected {
        let findings: Vec<_> = report.findings.iter().map(ToString::to_string).collect();
        return Err(format!(
            "conforms: {}\n    {}",
            report.conforms,
            findings.join("\n    ")
        ));
    }
    if let Some(finding) = report.findings.iter().find(|it| it.reasons.is_empty()) {
        return Err(format!("no reason: {finding}"));
    }
    let results = entry["extensionResults"].as_array().unwrap();
    let wanted: Vec<_> = results
        .iter()
        .map(|it| it["prints"].as_str().unwrap())
        .collect();
    let printed = printed.lock().unwrap();
    // The codes of `semActs` are in other files, by names that an extension is not told.
    if !wanted.is_empty() && action(entry, "semActs").is_none() && *printed != wanted {
        return Err(format!("printed {printed:?}, not {wanted:?}"));
    }
    Ok(())
}

/// The compact and the JSON form of a schema say the same.
fn same_schema(suite: &Suite, entry: &Value) -> Result<(), String> {
    let name = file("schemas", entry["shex"].as_str().unwrap());
    let [compact, json] = [SchemaFormat::ShExC, SchemaFormat::ShExJ].map(|format| {
        let schema = suite
            .schema(&name, format)
            .map_err(|error| error.to_string())?;
        let mut schema = schema.ast.with_base(None).with_prefixmap(None);
        schema.with_source_iri(&IriS::new_unchecked(""));
        Ok::<_, String>(schema)
    });
    match compact? == json? {
        true => Ok(()),
        false => Err("the two forms differ".to_owned()),
    }
}

fn is_refused(refused: bool) -> Result<(), String> {
    refused
        .then_some(())
        .ok_or_else(|| "it is not refused".to_owned())
}

/// Prints a line that `scripts/spec_results.py` reads, and gives the names of the tests that fail.
fn run(
    suite: &Suite,
    part: &str,
    kind: &str,
    test: impl Fn(&Value) -> Result<(), String>,
) -> Vec<String> {
    let entries = suite.entries(part);
    let mut failed = Vec::new();
    for entry in &entries {
        let name = entry["name"].as_str().unwrap();
        if let Err(why) = test(entry) {
            println!("FAIL {part} {name}: {why}");
            failed.push(name.to_owned());
        }
    }
    let passed = entries.len() - failed.len();
    println!(
        "ROW\tshexTest\t{part}\t{kind}\t{passed}\t{}\t0",
        failed.len()
    );
    failed
}

#[test]
#[ignore = "needs ShEx's test suite"]
fn shex_suite() {
    let suite = Suite::new();
    let mut failed = Vec::new();
    for (format, kind) in [
        (SchemaFormat::ShExC, "shexc"),
        (SchemaFormat::ShExJ, "shexj"),
    ] {
        failed.extend(run(&suite, "validation", kind, |entry| {
            validation(&suite, entry, format)
        }));
    }
    failed.extend(run(&suite, "schemas", "shex", |entry| {
        same_schema(&suite, entry)
    }));
    failed.extend(run(&suite, "negativeSyntax", "shex", |entry| {
        let name = file("negativeSyntax", entry["shex"].as_str().unwrap());
        is_refused(suite.schema(&name, SchemaFormat::ShExC).is_err())
    }));
    failed.extend(run(&suite, "negativeStructure", "shex", |entry| {
        let name = file("negativeStructure", entry["shex"].as_str().unwrap());
        is_refused(
            suite
                .compiled(&name, SchemaFormat::ShExC, Parts::default())
                .is_err(),
        )
    }));
    assert!(failed.is_empty(), "{} fail", failed.len());
}
