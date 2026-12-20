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
        (self.validate)(&state.graph)?;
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
