use muniment::Seq;

use super::{OnRefusal, ReplayRefused, SessionGraph, SessionJournal};

pub struct ReplayPoint<G: SessionGraph> {
    cursor: Seq,
    graph: G,
    carry: G::Carry,
}

impl<G: SessionGraph> Clone for ReplayPoint<G> {
    fn clone(&self) -> Self {
        Self {
            cursor: self.cursor,
            graph: self.graph.clone(),
            carry: self.carry.clone(),
        }
    }
}

impl<G: SessionGraph> std::fmt::Debug for ReplayPoint<G> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReplayPoint")
            .field("cursor", &self.cursor)
            .finish_non_exhaustive()
    }
}

impl<G: SessionGraph> ReplayPoint<G> {
    pub fn at_baseline(baseline: &G) -> Self {
        Self {
            cursor: Seq(0),
            graph: baseline.clone(),
            carry: G::carry_from(baseline),
        }
    }

    pub fn cursor(&self) -> Seq {
        self.cursor
    }

    pub fn graph(&self) -> &G {
        &self.graph
    }
}

fn from_cursor(mut refused: ReplayRefused, from: Seq) -> ReplayRefused {
    refused.position += from.index();
    refused
}

impl<G: SessionGraph> SessionJournal<G> {
    pub fn replay_point_from(
        &self,
        baseline: &G,
        cursor: Seq,
    ) -> Result<Option<ReplayPoint<G>>, ReplayRefused> {
        if cursor.index() > self.log.len() {
            return Ok(None);
        }
        let mut point = ReplayPoint::at_baseline(baseline);
        self.advance_replay_point(&mut point, cursor)?;
        Ok(Some(point))
    }

    pub fn advance_replay_point(
        &self,
        point: &mut ReplayPoint<G>,
        cursor: Seq,
    ) -> Result<bool, ReplayRefused> {
        if cursor < point.cursor || cursor.index() > self.log.len() {
            return Ok(false);
        }
        self.replay_between(&mut point.graph, &mut point.carry, point.cursor, cursor)?;
        point.cursor = cursor;
        Ok(true)
    }

    pub(super) fn replay_between(
        &self,
        graph: &mut G,
        carry: &mut G::Carry,
        from: Seq,
        to: Seq,
    ) -> Result<(), ReplayRefused> {
        let mut at = from;
        for run in self.log.runs(from, to) {
            graph
                .replay_carried(carry, run, OnRefusal::Stop)
                .map_err(|refused| from_cursor(refused, at))?;
            at = Seq(at.0 + run.len() as u64);
        }
        Ok(())
    }

    pub fn snapshot_at_from_point(
        &self,
        point: &ReplayPoint<G>,
        cursor: Seq,
    ) -> Result<Option<G>, ReplayRefused> {
        if cursor < point.cursor || cursor.index() > self.log.len() {
            return Ok(None);
        }
        let mut graph = point.graph.clone();
        if cursor > point.cursor {
            let mut carry = point.carry.clone();
            self.replay_between(&mut graph, &mut carry, point.cursor, cursor)?;
        }
        Ok(Some(graph))
    }

    pub fn replay_from_point(
        &self,
        point: &ReplayPoint<G>,
        graph: &mut G,
    ) -> Result<(), ReplayRefused> {
        let mut carry = point.carry.clone();
        G::repair_checkpoint(&carry, graph);
        graph.replay_carried(&mut carry, self.log.from(point.cursor), OnRefusal::Stop)
    }
}
