//! Node expressions by themselves, which a validation meets in `sh:expression` and `sh:nodeByExpression`: rudof
//! evaluates them over Mere's index.

use std::collections::HashMap;
use std::sync::Arc;

use mere::dataset::{IndexedDataset, IndexedRead, View};
use mere::query::Bounds;
use mere_shacl::GraphSelector;
use mere_shapes::{IndexedGraph, Watch};
use oxrdf::vocab::xsd;
use oxrdf::{Graph, NamedOrBlankNode, Term};
use rudof_rdf::rdf_core::BuildRDF;
use rudof_rdf::rdf_impl::OxigraphInMemory;
use shacl::ir::{IRNodeExpr, IRSchema};
use shacl::node_functions::Scope;
use shacl::rdf::ShaclParser;
use shacl::validator::engine::NativeEngine;

use crate::{MF, Result, SHT, iri, list, objects, one};

/// What is wrong with the nodes that an expression gives, if anything. The file of the test is its shapes graph and
/// its data.
pub(crate) fn compare(
    data: IndexedDataset,
    file: &Graph,
    case: &NamedOrBlankNode,
) -> Result<Option<String>> {
    let action = NamedOrBlankNode::try_from(one(file, case, &iri(MF, "action"))?)?;
    let focus = objects(file, &action, &iri(SHT, "focusNode")).pop();
    let any_order = objects(file, &action, &iri(SHT, "ignoreOrder"));
    let any_order = any_order.contains(&Term::from(oxrdf::Literal::from(true)));
    let of_scope = format!("{SHT}scope-");
    let variables = file.triples_for_subject(&action).filter_map(|triple| {
        let name = triple.predicate.as_str().strip_prefix(&of_scope)?;
        Some((name.to_owned(), triple.object))
    });
    let scope = Scope::from(variables.collect::<HashMap<_, _>>());

    let mut shapes = OxigraphInMemory::empty();
    for triple in file {
        if let Term::Literal(text) = &triple.object {
            IRSchema::check_local_query(triple.predicate.as_str(), text.value())?;
        }
        shapes.add_triple(triple.subject, triple.predicate, triple.object)?;
    }
    let mut parser = ShaclParser::new(shapes);
    let parsed = parser.parse()?;
    let expression = parser.parse_node_expr(&one(file, &action, &iri(SHT, "nodeExpr"))?)?;
    let mut schema = IRSchema::compile(&parsed)?;
    let expression = IRNodeExpr::compile(&expression, &parsed, &mut schema)?;
    schema.check_service(false)?;
    let graph = IndexedGraph::new(
        IndexedRead::asserted(data, View::Live),
        &GraphSelector::Default,
        None,
        Arc::new(Watch::new(Bounds::default())),
    );
    let mut engine = NativeEngine::default();
    let got = expression.evaluate(&graph, focus.as_ref(), &scope, &mut engine, &schema);

    let wanted = match objects(file, case, &iri(MF, "result")).pop() {
        Some(failure) if failure == iri(SHT, "Failure") => {
            return Ok(got
                .ok()
                .map(|nodes| format!("wanted a failure, got {nodes:?}")));
        },
        Some(nodes) => list(file, nodes)?,
        None => Vec::new(),
    };
    let got = got?;
    let [mut left, mut right] =
        [&wanted, &got].map(|nodes| nodes.iter().map(value).collect::<Vec<_>>());
    if any_order {
        left.sort();
        right.sort();
    }
    Ok((left != right).then(|| format!("wanted {left:?}, got {right:?}")))
}

/// `node` as text. A decimal can be written in several ways, such as `4`, `4.0` and `04`.
fn value(node: &Term) -> String {
    match node {
        Term::Literal(literal) if literal.datatype() == &xsd::DECIMAL => {
            let number = literal.value();
            let (whole, rest) = number.split_once('.').unwrap_or((number, ""));
            let whole = whole.trim_start_matches('0');
            format!("{whole}.{} as a decimal", rest.trim_end_matches('0'))
        },
        _ => node.to_string(),
    }
}
