use muniment::{Backend, Codec, Journal, LogId, Provenance, Seq, SlotStore, StoreError};

use super::{OnRefusal, ReplayRefused, SessionGraph};
use crate::model::{Attributed, Author};

pub struct SessionJournal<G: SessionGraph> {
    pub(super) log: Journal<Attributed<G::Delta>>,
    author: Author,
}

impl<G: SessionGraph> Clone for SessionJournal<G> {
    fn clone(&self) -> Self {
        Self {
            log: self.log.clone(),
            author: self.author.clone(),
        }
    }
}

impl<G: SessionGraph> std::fmt::Debug for SessionJournal<G> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionJournal")
            .field("log", &self.log)
            .field("author", &self.author)
            .finish()
    }
}

impl<G: SessionGraph> Default for SessionJournal<G> {
    fn default() -> Self {
        Self::from_log(Journal::default())
    }
}

impl<G: SessionGraph> SessionJournal<G> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_id(id: LogId) -> Self {
        Self::from_log(Journal::with_id(id))
    }

    pub fn starting_from(id: LogId, provenance: Provenance) -> Self {
        Self::from_log(Journal::starting_from(id, provenance))
    }

    pub fn from_log(log: Journal<Attributed<G::Delta>>) -> Self {
        Self {
            log,
            author: Author::user(),
        }
    }

    pub fn author(&self) -> &Author {
        &self.author
    }

    pub fn set_author(&mut self, author: Author) {
        self.author = author;
    }

    pub fn record(&mut self, delta: G::Delta) -> Seq {
        let author = self.author.clone();
        self.record_as(author, delta)
    }

    pub fn record_as(&mut self, author: Author, delta: G::Delta) -> Seq {
        self.log.append(Attributed { author, delta })
    }

    pub fn log(&self) -> &Journal<Attributed<G::Delta>> {
        &self.log
    }

    pub fn entries(&self) -> &[Attributed<G::Delta>] {
        self.log.entries()
    }

    pub fn range(&self, from: Seq, to: Seq) -> &[Attributed<G::Delta>] {
        self.log.range(from, to)
    }

    pub fn settle(&mut self) {
        self.log.settle();
    }

    pub fn len(&self) -> usize {
        self.log.len()
    }

    pub fn is_empty(&self) -> bool {
        self.log.is_empty()
    }

    pub fn next_seq(&self) -> Seq {
        self.log.next_seq()
    }

    pub const fn earliest_cursor(&self) -> Seq {
        Seq(0)
    }

    pub fn live_cursor(&self) -> Seq {
        self.next_seq()
    }

    pub fn snapshot_at(&self, cursor: Seq) -> Result<Option<G>, ReplayRefused> {
        self.snapshot_at_from(&G::default(), cursor)
    }

    pub fn snapshot_at_from(&self, baseline: &G, cursor: Seq) -> Result<Option<G>, ReplayRefused> {
        let end = cursor.index();
        if end > self.log.len() {
            return Ok(None);
        }
        let mut graph = baseline.clone();
        let mut carry = G::carry_from(&graph);
        graph.replay_carried(&mut carry, self.log.range(Seq(0), cursor), OnRefusal::Stop)?;
        Ok(Some(graph))
    }

    pub fn sequence_ticks(&self, max_points: usize) -> Vec<Seq> {
        let live = self.live_cursor();
        if max_points == 0 {
            return Vec::new();
        }
        if max_points == 1 || live.0 == 0 {
            return vec![live];
        }
        let points = max_points.min(live.0 as usize + 1);
        let denominator = (points - 1) as u64;
        (0..points)
            .map(|index| Seq((index as u64 * live.0) / denominator))
            .collect()
    }

    pub fn id(&self) -> Option<&LogId> {
        self.log.id()
    }

    pub fn provenance(&self) -> Option<&Provenance> {
        self.log.provenance()
    }

    pub fn replay(&self) -> G {
        let mut graph = G::default();
        let mut carry = G::carry_from(&graph);
        let _ = graph.replay_carried(&mut carry, self.log.entries(), OnRefusal::Drop);
        graph
    }

    pub fn replay_from(&self, since: Seq, graph: &mut G) -> Result<(), ReplayRefused> {
        graph.replay_tail(self.log.from(since))
    }

    pub fn replay_from_with_baseline(
        &self,
        since: Seq,
        graph: &mut G,
        baseline: &G,
    ) -> Result<(), ReplayRefused> {
        let mut carry = G::carry_from(baseline);
        let mut shadow = baseline.clone();
        let prefix = self.log.range(Seq(0), since);
        shadow.replay_carried(&mut carry, prefix, OnRefusal::Stop)?;
        G::repair_checkpoint(&carry, graph);
        graph.replay_carried(&mut carry, self.log.from(since), OnRefusal::Stop)
    }

    pub fn fork(&self, new_id: LogId) -> Self {
        Self {
            log: self.log.fork(new_id),
            author: self.author.clone(),
        }
    }

    pub async fn save<B: Backend, C: Codec>(
        &self,
        slots: &SlotStore<B, C>,
        key: &str,
    ) -> Result<(), StoreError> {
        self.log.save(slots, key).await
    }

    pub async fn load<B: Backend, C: Codec>(
        slots: &SlotStore<B, C>,
        key: &str,
    ) -> Result<Self, StoreError> {
        Ok(Self::from_log(Journal::load(slots, key).await?))
    }
}
