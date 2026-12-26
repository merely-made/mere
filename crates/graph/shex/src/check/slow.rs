//! rudof's own engine, for shapes that run semantic actions, and for some that extend others.

use std::any::Any;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use mere::dataset::{IndexedRead, TermId};
use mere_shapes::IndexedGraph;
use oxrdf::Term;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::Object;
use shex_ast::ir::actions::semantic_action_context::SemanticActionContext;
use shex_ast::ir::actions::semantic_action_error::SemanticActionError;
use shex_ast::ir::actions::semantic_action_extension::SemanticActionExtension;
use shex_ast::ir::actions::semantic_actions_registry::SemanticActionsRegistry;
use shex_ast::{Node, ShapeLabelIdx};
use shex_validation::{Engine, ValidatorConfig, ValidatorError};

use super::{Check, Worker};
use crate::{literal, validation_error};

/// Whether a node conforms, or why it does not.
type Outcome = Result<(), Vec<ValidatorError>>;

pub(super) struct Slow {
    graph: IndexedGraph,
    config: ValidatorConfig,
    asking: Arc<Mutex<Asking>>,
}

/// A shape and a node.
type Pair = (usize, TermId);

/// How many semantic actions a thread remembers.
const REMEMBERED: usize = 1 << 12;

/// What rudof wants to know while it checks a pair. It is told that all pairs conform and all actions allow their
/// match, until they are looked at.
#[derive(Default)]
struct Asking {
    /// The pair itself, which nobody else can answer.
    own: Option<Pair>,
    answers: HashMap<Pair, bool>,
    /// The pairs that were not looked at.
    new: Vec<Pair>,
    /// What the actions of a pair said, with the reason of a refusal.
    ran: HashMap<(Pair, Action), Option<String>>,
    /// The actions that did not run.
    noted: Vec<Action>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct Action {
    name: IriS,
    code: Option<String>,
    context: SemanticActionContext,
}

/// Stands for an extension in rudof's engine, which runs actions before it knows whether their shape holds.
struct Noted {
    name: IriS,
    registry: Arc<SemanticActionsRegistry>,
    asking: Arc<Mutex<Asking>>,
}

impl SemanticActionExtension for Noted {
    fn action_iri(&self) -> IriS {
        self.name.clone()
    }

    fn run_action(
        &self,
        code: Option<&str>,
        context: &SemanticActionContext,
    ) -> Result<(), SemanticActionError> {
        let mut asking = lock(&self.asking);
        let Some(own) = asking.own else {
            return Ok(());
        };
        let action = Action {
            name: self.name.clone(),
            code: code.map(str::to_owned),
            context: context.clone().with_registry(self.registry.clone()),
        };
        let key = (own, action);
        match asking.ran.get(&key) {
            Some(None) => Ok(()),
            Some(Some(message)) => Err(SemanticActionError::FailAction {
                message: message.clone(),
            }),
            None => {
                asking.noted.push(key.1);
                Ok(())
            },
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl Slow {
    fn new(check: &Check<'_>) -> Self {
        let asking = Arc::new(Mutex::new(Asking::default()));
        let read = check.data.read.clone();
        let asked = asking.clone();
        let verdicts = move |node: &Node, shape: &ShapeLabelIdx| {
            // rudof goes on itself with a node that has no number.
            let pair = (usize::from(*shape), number(&read, node)?);
            let mut asking = lock(&asked);
            if asking.own == Some(pair) {
                return None;
            }
            let Asking { answers, new, .. } = &mut *asking;
            Some(*answers.entry(pair).or_insert_with(|| {
                new.push(pair);
                true
            }))
        };
        let mut actions = SemanticActionsRegistry::new();
        for name in &check.schema.actions {
            actions.register(Box::new(Noted {
                name: name.clone(),
                registry: check.schema.registry.clone(),
                asking: asking.clone(),
            }));
        }
        let watch = check.watch.clone();
        let config = ValidatorConfig::new()
            .with_stop(move || watch.look())
            .with_verdicts(verdicts)
            .with_semantic_actions(actions);
        let read = check.data.read.clone();
        let watch = check.watch.clone();
        Self {
            graph: IndexedGraph::new(read, check.selector, None, watch),
            config,
            asking,
        }
    }

    fn begin(&self, own: Pair) {
        let mut asking = lock(&self.asking);
        let mut ran = std::mem::take(&mut asking.ran);
        if ran.len() > REMEMBERED && asking.own != Some(own) {
            ran.clear();
        }
        *asking = Asking {
            own: Some(own),
            ran,
            ..Asking::default()
        };
    }

    /// The pairs and the actions that rudof met and that were not looked at.
    fn asked(&self) -> (Vec<Pair>, Vec<Action>) {
        let mut asking = lock(&self.asking);
        let Asking { new, noted, .. } = &mut *asking;
        (std::mem::take(new), std::mem::take(noted))
    }

    /// Runs actions of a pair. Says whether one of them refuses its match.
    fn run(&self, own: Pair, noted: Vec<Action>, registry: &SemanticActionsRegistry) -> bool {
        let mut refused = false;
        for action in noted {
            let key = (own, action);
            if lock(&self.asking).ran.contains_key(&key) {
                continue;
            }
            let Action {
                name,
                code,
                context,
            } = &key.1;
            let refusal = match registry.run_action(name, code.as_deref(), context) {
                Ok(()) => None,
                Err(SemanticActionError::FailAction { message }) => Some(message),
                Err(error) => Some(error.to_string()),
            };
            refused |= refusal.is_some();
            lock(&self.asking).ran.insert(key, refusal);
        }
        refused
    }
}

impl Worker<'_> {
    /// Lets rudof check a pair, and looks up all others that it asks about.
    pub(super) fn ask(&mut self, shape: usize, node: TermId) -> Option<Outcome> {
        let slow = self.slow.take();
        let slow = slow.unwrap_or_else(|| Slow::new(self.check));
        let outcome = self.ask_with(&slow, shape, node);
        self.slow = Some(slow);
        outcome
    }

    fn ask_with(&mut self, slow: &Slow, shape: usize, node: TermId) -> Option<Outcome> {
        let check = self.check;
        let own = (shape, node);
        slow.begin(own);
        let term = check.data.read.term(node)?;
        let node = match Object::try_from(term) {
            Ok(object) => Node::from(object),
            Err(error) => return Some(self.cannot(error)),
        };
        let shape = ShapeLabelIdx::from(shape);
        loop {
            let mut engine = Engine::new(&slow.config);
            let outcome = match engine.check(&node, &shape, &check.schema.ir, &slow.graph) {
                Ok(outcome) => outcome.either(Err, |_| Ok(())),
                Err(error) => return Some(self.cannot(error)),
            };
            let (new, noted) = slow.asked();
            let mut unknown = false;
            let mut refuted = false;
            for pair in new {
                match self.conforms(pair.0, pair.1) {
                    Some(true) => {},
                    Some(false) => {
                        lock(&slow.asking).answers.insert(pair, false);
                        refuted = true;
                    },
                    None => unknown = true,
                }
            }
            if unknown {
                return None;
            }
            // All that was assumed about other pairs is so. Now the actions can run.
            let noted = in_order(noted, &check.data.read);
            if !refuted && !slow.run(own, noted, &check.schema.registry) {
                return Some(outcome);
            }
        }
    }

    /// Takes note of an error, if it is not that the check is over.
    fn cannot(&mut self, error: impl std::fmt::Display) -> Outcome {
        if !self.check.watch.look() {
            self.error.get_or_insert_with(|| validation_error(error));
        }
        Err(Vec::new())
    }
}

fn lock(asking: &Mutex<Asking>) -> MutexGuard<'_, Asking> {
    asking.lock().unwrap_or_else(PoisonError::into_inner)
}

/// rudof keeps the order of the schema, but goes through the values of a predicate in any order.
fn in_order(mut noted: Vec<Action>, read: &IndexedRead) -> Vec<Action> {
    let of = |node: Option<Node>| node.and_then(|it| number(read, &it));
    for same in noted.chunk_by_mut(|one, next| one.context.p() == next.context.p()) {
        same.sort_by_cached_key(|it| (of(it.context.s()), of(it.context.o())));
    }
    noted
}

fn number(read: &IndexedRead, node: &Node) -> Option<TermId> {
    match node.as_object() {
        Object::Literal(value) => read.number(&literal(value.clone())),
        other => read.number(&Term::from(other.clone())),
    }
}
