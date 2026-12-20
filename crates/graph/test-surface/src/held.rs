use serde::{Deserialize, Serialize};

use super::Surface;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Retention {
    #[default]
    SessionOnly,
    UntilPurged,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingLinks {
    pub retention: Retention,
    pub entries: Vec<String>,
}

impl PendingLinks {
    pub(crate) fn retained(mut self) -> Self {
        if self.retention == Retention::SessionOnly {
            self.entries.clear();
        }
        self
    }
}

impl Surface {
    pub fn pending_links(&self) -> &[String] {
        &self.pending.entries
    }

    pub fn pending_link_state(&self) -> &PendingLinks {
        &self.pending
    }

    pub fn queue_pending_link(&mut self, target: &str) {
        self.pending.entries.push(target.to_owned());
        self.observed += 1;
    }

    pub fn purge_pending_links(&mut self) {
        self.pending.entries.clear();
        self.observed += 1;
    }

    pub fn set_pending_link_retention(&mut self, retention: Retention) {
        self.pending.retention = retention;
        self.observed += 1;
    }
}
