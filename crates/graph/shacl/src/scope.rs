//! Give embedded SPARQL the validation clock and only the active data.
use std::sync::Arc;

use mere_shapes::{IndexedGraph, QueryScope};
use oxrdf::{NamedNode, Term};
use shacl::ir::IRSchema;
use spareval::{QueryEvaluationError, QueryEvaluator};

use crate::ValidationRun;

#[derive(Debug)]
pub(super) struct Functions {
    pub schema: Arc<IRSchema>,
    pub run: ValidationRun,
}

impl QueryScope for Functions {
    fn configure(&self, graph: &IndexedGraph, evaluator: QueryEvaluator) -> QueryEvaluator {
        let mut evaluator = evaluator.with_now(self.run.now());
        for (iri, optional) in self.schema.sparql_functions() {
            let name = iri.clone();
            let schema = self.schema.clone();
            let run = self.run.clone();
            let Some(available) = graph.active(&oxrdf::GraphName::DefaultGraph) else {
                unreachable!()
            };
            evaluator = evaluator.with_contextual_function_options(
                NamedNode::new_unchecked(iri.as_str().to_owned()),
                optional,
                move |context, args| {
                    if context.cancellation_token.is_cancelled() {
                        return Err(QueryEvaluationError::Cancelled);
                    }
                    let Some(graph) = available.active(&context.active_graph) else {
                        return Ok(None);
                    };
                    let terms: Vec<_> =
                        args.iter().map(|arg| arg.clone().map(Term::from)).collect();
                    let result = schema
                        .evaluate_function(&name, &graph, &terms, &run)
                        .map_err(|err| QueryEvaluationError::Unexpected(Box::new(err)))?;
                    Ok(result.map(Into::into))
                },
            );
        }
        evaluator
    }
}
