//! What ends a validation before it is complete. All of its threads share it.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use mere::query::{Bounds, CancellationToken, Ended, Limit};

pub(crate) struct Watch {
    bounds: Bounds,
    token: CancellationToken,
    held: AtomicUsize,
    ended: OnceLock<Ended>,
}

impl std::fmt::Debug for Watch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Watch").field("ended", &self.ended).finish()
    }
}

impl Watch {
    pub(crate) fn new(bounds: Bounds) -> Self {
        Self {
            token: bounds.token(),
            bounds,
            held: AtomicUsize::new(0),
            ended: OnceLock::new(),
        }
    }

    pub(crate) fn memory(&self) -> Option<usize> {
        self.bounds.limits.memory
    }

    /// Why the validation has to end, if it has to.
    pub(crate) fn ended(&self) -> Option<Ended> {
        self.ended.get().copied()
    }

    pub(crate) fn over(&self) -> bool {
        self.ended.get().is_some()
    }

    /// Asks the caller and the clock whether it is over.
    pub(crate) fn look(&self) -> bool {
        if !self.over() && self.token.is_cancelled() {
            self.end(self.bounds.stopped());
        }
        self.over()
    }

    fn end(&self, ended: Ended) {
        // The first reason stays.
        let _ = self.ended.set(ended);
    }

    /// Takes note of memory that is in use until it is given back.
    pub(crate) fn hold(&self, bytes: usize) {
        let held = self.held.fetch_add(bytes, Relaxed) + bytes;
        if self.memory().is_some_and(|most| held > most) {
            self.out_of_memory();
        }
    }

    pub(crate) fn give_back(&self, bytes: usize) {
        self.held.fetch_sub(bytes, Relaxed);
    }

    pub(crate) fn out_of_memory(&self) {
        let limit = self.memory().map(Limit::Memory);
        self.end(limit.map_or(Ended::Cancelled, Ended::Limited));
    }
}

/// Asks the watch once for some steps of one thread.
pub(crate) struct Ticks<'a> {
    watch: &'a Watch,
    left: u32,
}

impl<'a> Ticks<'a> {
    pub(crate) fn new(watch: &'a Watch) -> Self {
        Self { watch, left: 0 }
    }

    /// Whether to go on.
    pub(crate) fn tick(&mut self) -> bool {
        if self.left == 0 {
            self.left = 64;
            return !self.watch.look();
        }
        self.left -= 1;
        !self.watch.over()
    }
}
