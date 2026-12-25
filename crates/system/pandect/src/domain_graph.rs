use catchment::SessionId;
use mere::model::Attributed;
use mere::session::{OnRefusal, SessionGraph};
use serde::{Deserialize, Serialize};
use stickleback::domain::{DomainGrammar, Revision, RevisionId};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GraphLineRecord<D> {
    pub line: SessionId,
    pub bases: Vec<RevisionId>,
    pub event: GraphLineEvent<D>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "kebab-case", deny_unknown_fields)]
pub enum GraphLineEvent<D> {
    Mint,
    Fork,
    Edit {
        entries: Vec<Attributed<D>>,
    },
    Resolve {
        starting: RevisionId,
        entries: Vec<Attributed<D>>,
    },
    Trash,
    Restore,
}

#[derive(Clone)]
pub struct GraphLine<G> {
    pub graph: G,
    pub trashed: bool,
}

pub struct GraphGrammar<G> {
    validate: crate::GraphValidator<G>,
}

impl<G> GraphGrammar<G> {
    pub fn new(validate: crate::GraphValidator<G>) -> Self {
        Self { validate }
    }
}

impl<G: SessionGraph> DomainGrammar for GraphGrammar<G> {
    type Line = SessionId;
    type Event = GraphLineEvent<G::Delta>;
    type State = GraphLine<G>;

    fn apply(
        &self,
        line: &SessionId,
        bases: &[&Revision<SessionId, GraphLine<G>>],
        event: &Self::Event,
    ) -> Result<Self::State, String> {
        let state = match (event, bases) {
            (GraphLineEvent::Mint, []) => GraphLine {
                graph: G::default(),
                trashed: false,
            },
            (GraphLineEvent::Fork, [base]) if &base.line != line && !base.state.trashed => {
                base.state.clone()
            },
            (GraphLineEvent::Edit { entries }, [base])
                if &base.line == line && !base.state.trashed && !entries.is_empty() =>
            {
                replay(&base.state, entries)?
            },
            (GraphLineEvent::Resolve { starting, entries }, bases)
                if bases.len() >= 2
                    && bases.iter().all(|b| &b.line == line && !b.state.trashed) =>
            {
                let basis = bases
                    .iter()
                    .find(|base| &base.id == starting)
                    .ok_or("resolution must select one of its named revisions")?;
                replay(&basis.state, entries)?
            },
            (GraphLineEvent::Trash, [base]) if &base.line == line && !base.state.trashed => {
                GraphLine {
                    graph: base.state.graph.clone(),
                    trashed: true,
                }
            },
            (GraphLineEvent::Restore, [base]) if &base.line == line && base.state.trashed => {
                GraphLine {
                    graph: base.state.graph.clone(),
                    trashed: false,
                }
            },
            _ => return Err("operation does not apply to these graph line revisions".into()),
        };
        // Every base was accepted before anything was built on it.
        let from = match event {
            GraphLineEvent::Resolve { starting, .. } => bases.iter().find(|b| &b.id == starting),
            _ => bases.first(),
        };
        (self.validate)(from.map(|base| &base.state.graph), &state.graph)?;
        Ok(state)
    }
}

fn replay<G: SessionGraph>(
    basis: &GraphLine<G>,
    entries: &[Attributed<G::Delta>],
) -> Result<GraphLine<G>, String> {
    let mut next = basis.clone();
    let mut carry = G::carry_from(&next.graph);
    next.graph
        .replay_carried(&mut carry, entries, OnRefusal::Stop)
        .map_err(|e| e.to_string())?;
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mere::model::Author;
    use mere_test_surface::{Surface, Uuid, show_edits};
    use std::sync::{Arc, Mutex};

    fn shows(graph: &Surface, n: u128) -> bool {
        graph.iri_of(Uuid::from_u128(n)).is_some()
    }

    fn showing(ids: &[u128]) -> Surface {
        let mut graph = Surface::default();
        for n in ids {
            graph.show(Uuid::from_u128(*n), &format!("https://{n}.test/"));
        }
        graph
    }

    fn revision(id: u8, line: SessionId, ids: &[u128]) -> Revision<SessionId, GraphLine<Surface>> {
        let (graph, trashed) = (showing(ids), false);
        Revision {
            id: [id; 32],
            line,
            bases: Vec::new(),
            state: GraphLine { graph, trashed },
        }
    }

    #[test]
    fn a_change_is_judged_from_the_revision_it_was_made_on() {
        let seen: Arc<Mutex<Vec<(Option<Vec<u128>>, Vec<u128>)>>> = Arc::default();
        let told = seen.clone();
        let held = |graph: &Surface| -> Vec<u128> { (1..5).filter(|n| shows(graph, *n)).collect() };
        let grammar = GraphGrammar::<Surface>::new(Arc::new(move |from, graph| {
            told.lock().unwrap().push((from.map(held), held(graph)));
            Ok(())
        }));
        let (line, other) = (SessionId::new(), SessionId::new());
        let (one, two) = (revision(1, line, &[1]), revision(2, line, &[1, 2]));
        let entries = || {
            let edits = show_edits(Uuid::from_u128(3), "https://3.test/").1;
            let entries = edits.into_iter().map(|delta| Attributed {
                author: Author::user(),
                delta,
            });
            entries.collect::<Vec<_>>()
        };
        let edit = GraphLineEvent::Edit { entries: entries() };
        let resolve = GraphLineEvent::Resolve {
            starting: two.id,
            entries: entries(),
        };
        grammar.apply(&line, &[], &GraphLineEvent::Mint).unwrap();
        grammar.apply(&line, &[&one], &edit).unwrap();
        grammar.apply(&line, &[&one, &two], &resolve).unwrap();
        grammar
            .apply(&other, &[&two], &GraphLineEvent::Fork)
            .unwrap();
        let expected = [
            (None, vec![]),
            (Some(vec![1]), vec![1, 3]),
            (Some(vec![1, 2]), vec![1, 2, 3]),
            (Some(vec![1, 2]), vec![1, 2]),
        ];
        assert_eq!(*seen.lock().unwrap(), expected);
    }
}
