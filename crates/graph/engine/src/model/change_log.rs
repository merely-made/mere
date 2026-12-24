use std::collections::VecDeque;

/// What the last changes touched, for a reader that only wants to read that again.
///
/// Every change moves its owner to a new, higher version.
#[derive(Clone, Debug)]
pub struct ChangeLog<T> {
    steps: VecDeque<(u64, Option<T>)>,
}

impl<T> Default for ChangeLog<T> {
    fn default() -> Self {
        Self {
            steps: VecDeque::new(),
        }
    }
}

impl<T> ChangeLog<T> {
    pub const KEPT: usize = 2048;

    /// A change that can't be named: whoever is behind reads everything again.
    pub fn forget(&mut self) {
        self.steps.clear();
    }

    /// One change, made at version `before`. It may touch nothing that this log names.
    pub fn record(&mut self, before: u64, touched: impl IntoIterator<Item = T>) {
        let held = self.steps.len();
        let touched = touched.into_iter().take(Self::KEPT + 1);
        self.steps.extend(touched.map(|one| (before, Some(one))));
        if self.steps.len() == held {
            self.steps.push_back((before, None));
        }
        if let Some(spare) = self.steps.len().checked_sub(Self::KEPT + 1) {
            let cut = self.steps[spare].0;
            let gone = self.steps.partition_point(|(before, _)| *before <= cut);
            self.steps.drain(..gone);
        }
    }

    /// What was touched since version `held`, or nothing if that is no longer known.
    pub fn since(&self, held: u64) -> Option<impl Iterator<Item = &T>> {
        let first = self.steps.partition_point(|(before, _)| *before < held);
        (self.steps.get(first)?.0 == held).then(|| {
            self.steps
                .range(first..)
                .filter_map(|(_, one)| one.as_ref())
        })
    }

    pub fn len(&self) -> usize {
        self.steps.len()
    }

    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Log = ChangeLog<char>;

    fn since(log: &Log, held: u64) -> Option<String> {
        log.since(held).map(|touched| touched.collect())
    }

    #[test]
    fn a_reader_learns_what_each_later_change_touched() {
        let mut log = Log::default();
        log.record(3, ['a', 'b']);
        log.record(5, []);
        log.record(6, ['c']);
        assert_eq!(since(&log, 3).as_deref(), Some("abc"));
        assert_eq!(since(&log, 5).as_deref(), Some("c"));
        assert_eq!(since(&log, 6).as_deref(), Some("c"));
        for unknown in [0, 4, 7] {
            assert_eq!(since(&log, unknown), None);
        }
        log.forget();
        assert_eq!(since(&log, 3), None);
    }

    #[test]
    fn a_change_is_kept_whole_or_not_at_all() {
        let mut log = Log::default();
        log.record(1, ['a', 'b', 'c']);
        for version in 2..=Log::KEPT as u64 - 2 {
            log.record(version, ['x']);
        }
        assert_eq!(log.len(), Log::KEPT);
        assert_eq!(since(&log, 1).map(|touched| touched.len()), Some(Log::KEPT));
        log.record(9_000, ['y']);
        assert_eq!(since(&log, 1), None);
        assert_eq!(
            since(&log, 2).map(|touched| touched.len()),
            Some(Log::KEPT - 2)
        );
        log.record(9_001, vec!['z'; Log::KEPT + 5]);
        assert_eq!(since(&log, 9_000), None);
        assert!(log.len() <= Log::KEPT);
    }
}
