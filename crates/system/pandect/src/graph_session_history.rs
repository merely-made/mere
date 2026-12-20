use super::*;

pub(super) struct HeldPoint<G: SessionGraph> {
    pub(super) point: ReplayPoint<G>,
    pub(super) digest: Option<String>,
}

impl<G: SessionGraph> Clone for HeldPoint<G> {
    fn clone(&self) -> Self {
        Self {
            point: self.point.clone(),
            digest: self.digest.clone(),
        }
    }
}

pub(super) fn apply_all<G: SessionGraph>(
    graph: &mut G,
    deltas: Vec<G::Edit>,
) -> Result<(), SessionError> {
    for (position, delta) in deltas.into_iter().enumerate() {
        apply_one(graph, position, delta)?;
    }
    Ok(())
}

pub(crate) fn apply_one<G: SessionGraph>(
    graph: &mut G,
    position: usize,
    delta: G::Edit,
) -> Result<(), SessionError> {
    graph
        .apply(delta)
        .map_err(|reason| SessionError::Validation(format!("edit {position} refused: {reason}")))
}

impl<B: Backend, G: SessionGraph> GraphSession<B, G> {
    fn verifies(&self, held: &HeldPoint<G>) -> bool {
        held.digest.is_some()
            && journal_digest(&self.digests, &self.journal, held.point.cursor())
                .is_ok_and(|digest| digest == held.digest)
    }

    pub(super) fn replay_point_for(&self, cursor: Seq) -> Option<&ReplayPoint<G>> {
        let held = self.replay_point.as_deref()?;
        (held.point.cursor() <= cursor && self.verifies(held)).then_some(&held.point)
    }

    pub(super) fn hold_replay_point(&mut self, cursor: Seq) {
        let point = match self.replay_point.take() {
            Some(held) if held.point.cursor() <= cursor && self.verifies(&held) => {
                let mut point = Arc::unwrap_or_clone(held).point;
                matches!(
                    self.journal.advance_replay_point(&mut point, cursor),
                    Ok(true)
                )
                .then_some(point)
            },
            _ => self
                .journal
                .replay_point_from(&self.baseline, cursor)
                .ok()
                .flatten(),
        };
        self.replay_point = point.and_then(|point| {
            let digest = journal_digest(&self.digests, &self.journal, cursor).ok()?;
            Some(Arc::new(HeldPoint { point, digest }))
        });
    }
}

#[cfg(test)]
#[path = "graph_session_history_tests.rs"]
mod tests;
