// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! The bell a provider waits on for notices (capability door D22).
//!
//! A source that knows when it changes rings its bell there
//! ([`NoticeBell::rung`]). A source that can only find out by asking (a
//! remote refresh, a round trip to another process) says how often it
//! should be asked ([`NoticeBell::every`]), so the polling is stated rather
//! than hidden. Either kind is also rung when a session lapses, so a wait
//! ends on revocation without waiting out a cadence.

use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// The cadence a source that must be asked declares unless set otherwise
/// (D22): a notice is seen within this long, at most 20 asks a second.
pub const PULL_CADENCE: Duration = Duration::from_millis(50);

/// A count of rings and a condition to wait on. Clones share the bell.
#[derive(Clone, Debug)]
pub struct NoticeBell {
    shared: Arc<(Mutex<u64>, Condvar)>,
    every: Option<Duration>,
}

impl Default for NoticeBell {
    fn default() -> Self {
        Self::rung()
    }
}

impl NoticeBell {
    /// A bell its source rings whenever `poll_notice` may have something new.
    pub fn rung() -> Self {
        Self {
            shared: Arc::default(),
            every: None,
        }
    }

    /// A bell for a source that must be asked: a wait also ends after
    /// `interval`, and the provider polls again.
    pub fn every(interval: Duration) -> Self {
        Self {
            shared: Arc::default(),
            every: Some(interval),
        }
    }

    /// The interval a pulled source declared, if it is one.
    pub fn cadence(&self) -> Option<Duration> {
        self.every
    }

    /// Wake every waiter.
    pub fn ring(&self) {
        let (count, ready) = &*self.shared;
        *count.lock().unwrap_or_else(|e| e.into_inner()) += 1;
        ready.notify_all();
    }

    /// How many times the bell has rung. Read it before polling, then
    /// [`wait_past`](Self::wait_past) it, and no ring in between is lost.
    pub fn count(&self) -> u64 {
        *self.shared.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Block until the bell rings past `seen`, or the declared cadence
    /// passes.
    pub fn wait_past(&self, seen: u64) {
        let (count, ready) = &*self.shared;
        let guard = count.lock().unwrap_or_else(|e| e.into_inner());
        let past = |c: &mut u64| *c == seen;
        match self.every {
            Some(interval) => drop(ready.wait_timeout_while(guard, interval, past)),
            None => drop(ready.wait_while(guard, past)),
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn a_ring_wakes_a_waiter() {
        let bell = NoticeBell::rung();
        let seen = bell.count();
        let ringer = bell.clone();
        let t = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(20));
            ringer.ring();
        });
        bell.wait_past(seen);
        assert_eq!(bell.count(), seen + 1);
        t.join().unwrap();
    }

    #[test]
    fn a_ring_before_the_wait_is_not_lost() {
        let bell = NoticeBell::rung();
        let seen = bell.count();
        bell.ring();
        bell.wait_past(seen);
    }

    #[test]
    fn a_pulled_source_wakes_at_its_cadence() {
        let bell = NoticeBell::every(Duration::from_millis(10));
        let start = Instant::now();
        bell.wait_past(bell.count());
        assert!(start.elapsed() >= Duration::from_millis(10));
    }
}
