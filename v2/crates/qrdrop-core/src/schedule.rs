//! Bounded scheduling for a file whose chunk status is tracked by the receiver.

use std::collections::BTreeSet;

use crate::ChunkLayout;

/// A receiver-confirmed run of chunks. End is exclusive.
pub type VerifiedRange = std::ops::Range<u64>;

#[derive(Debug, Default, PartialEq, Eq)]
enum State {
    #[default]
    Running,
    Paused,
    Cancelled,
}

/// Schedule chunks by index. The caller must only acknowledge chunks after
/// the receiver confirms their integrity and must stop I/O on cancellation.
pub struct ChunkSchedule {
    chunk_count: u64,
    cursor: u64,
    limit: usize,
    active: BTreeSet<u64>,
    retry: BTreeSet<u64>,
    verified_ahead: BTreeSet<u64>,
    state: State,
}

impl ChunkSchedule {
    pub fn new(layout: ChunkLayout, limit: usize) -> Option<Self> {
        if !(1..=16).contains(&limit) {
            return None;
        }

        Some(Self {
            chunk_count: layout.count(),
            cursor: 0,
            limit,
            active: BTreeSet::new(),
            retry: BTreeSet::new(),
            verified_ahead: BTreeSet::new(),
            state: State::Running,
        })
    }

    /// Restore a contiguous verified prefix before assigning any chunks.
    /// The prefix must come from the receiver for this exact file manifest.
    pub fn after_verified_prefix(
        layout: ChunkLayout,
        limit: usize,
        verified_count: u64,
    ) -> Option<Self> {
        let mut schedule = Self::new(layout, limit)?;
        if verified_count > schedule.chunk_count {
            return None;
        }
        schedule.cursor = verified_count;
        Some(schedule)
    }

    /// Update the limit once the caller has measured throughput. In-flight
    /// requests are allowed to finish when the limit is reduced.
    pub fn set_limit(&mut self, limit: usize) -> bool {
        if !(1..=16).contains(&limit) {
            return false;
        }
        self.limit = limit;
        true
    }

    pub fn pause(&mut self) {
        if self.state == State::Running {
            self.state = State::Paused;
        }
    }

    pub fn resume(&mut self) {
        if self.state == State::Paused {
            self.state = State::Running;
        }
    }

    pub fn cancel(&mut self) {
        self.state = State::Cancelled;
        self.active.clear();
        self.retry.clear();
        self.verified_ahead.clear();
    }

    pub fn claim(&mut self) -> Option<u64> {
        if self.state != State::Running || self.active.len() >= self.limit {
            return None;
        }

        let index = if let Some(index) = self.retry.pop_first() {
            index
        } else {
            // Bound the reordering window even if the oldest chunk is slow.
            let assigned = self.active.len() + self.retry.len() + self.verified_ahead.len();
            if self.cursor == self.chunk_count || assigned >= 16 {
                return None;
            }
            let index = self.cursor;
            self.cursor += 1;
            index
        };

        self.active.insert(index);
        Some(index)
    }

    /// Complete an active attempt. Failed attempts become eligible for retry
    /// once the caller's retry policy permits it.
    pub fn settle(&mut self, index: u64, verified: bool) -> bool {
        if !self.active.remove(&index) {
            return false;
        }
        if verified {
            self.verified_ahead.insert(index);
        } else {
            self.retry.insert(index);
        }

        let prefix_end = self.prefix().end;
        self.verified_ahead.retain(|index| *index >= prefix_end);
        true
    }

    pub fn prefix(&self) -> VerifiedRange {
        let first_pending = self
            .active
            .first()
            .into_iter()
            .chain(self.retry.first())
            .min()
            .copied()
            .unwrap_or(self.cursor);
        0..first_pending
    }

    pub fn is_complete(&self) -> bool {
        self.state != State::Cancelled && self.prefix().end == self.chunk_count
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::num::NonZeroU32;

    fn layout() -> ChunkLayout {
        ChunkLayout::new(40, NonZeroU32::MIN)
    }

    #[test]
    fn a_slow_chunk_cannot_make_the_reordering_window_grow_unbounded() {
        let mut schedule = ChunkSchedule::new(layout(), 4).unwrap();
        assert_eq!(schedule.claim(), Some(0));
        for index in 1..16 {
            assert_eq!(schedule.claim(), Some(index));
            assert!(schedule.settle(index, true));
        }
        assert_eq!(schedule.claim(), None);
        assert_eq!(schedule.prefix(), 0..0);
        assert!(schedule.settle(0, true));
        assert_eq!(schedule.prefix(), 0..16);
        assert_eq!(schedule.claim(), Some(16));
    }

    #[test]
    fn pausing_and_retrying_preserves_verified_parts() {
        let mut schedule = ChunkSchedule::after_verified_prefix(layout(), 2, 37).unwrap();
        assert_eq!(schedule.claim(), Some(37));
        assert_eq!(schedule.claim(), Some(38));
        assert_eq!(schedule.claim(), None);
        schedule.pause();
        assert!(schedule.settle(38, true));
        assert!(!schedule.settle(38, true));
        assert!(schedule.settle(37, false));
        assert_eq!(schedule.claim(), None);
        schedule.resume();
        assert_eq!(schedule.claim(), Some(37));
        assert_eq!(schedule.claim(), Some(39));
        assert!(schedule.settle(39, true));
        assert!(!schedule.is_complete());
        assert!(schedule.settle(37, true));
        assert!(schedule.is_complete());
    }

    #[test]
    fn cancellation_clears_work_and_cannot_be_resumed() {
        let mut schedule = ChunkSchedule::new(layout(), 4).unwrap();
        assert_eq!(schedule.claim(), Some(0));
        schedule.cancel();
        schedule.resume();
        assert!(!schedule.settle(0, true));
        assert_eq!(schedule.claim(), None);
        assert!(!schedule.is_complete());
    }
}
