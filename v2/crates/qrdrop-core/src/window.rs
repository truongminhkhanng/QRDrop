//! Bounded additive-increase, multiplicative-decrease request scheduling.

use std::num::NonZeroU32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransferWindow {
    ceiling: usize,
    limit: usize,
    verified: usize,
}

impl TransferWindow {
    pub fn new(chunk_bytes: NonZeroU32, peer_limit: usize, payload_budget: usize) -> Self {
        let memory_limit = payload_budget / chunk_bytes.get() as usize;
        let ceiling = peer_limit.min(memory_limit).clamp(1, 16);
        Self {
            ceiling,
            limit: ceiling.min(2),
            verified: 0,
        }
    }

    pub fn limit(self) -> usize {
        self.limit
    }

    /// Probe one additional slot only after consecutive verified chunks.
    pub fn verified(&mut self) {
        if self.limit < self.ceiling {
            self.verified += 1;
            if self.verified >= self.limit * 2 {
                self.limit += 1;
                self.verified = 0;
            }
        }
    }

    /// Back off without interrupting chunks already sent.
    pub fn retry(&mut self) {
        self.limit = (self.limit / 2).max(1);
        self.verified = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MIB;

    #[test]
    fn probes_capacity_but_backs_off_after_a_retry() {
        let chunk = NonZeroU32::new(2 * MIB).unwrap();
        let mut window = TransferWindow::new(chunk, 4, (12 * MIB) as usize);
        assert_eq!(window.limit(), 2);
        for _ in 0..10 {
            window.verified();
        }
        assert_eq!(window.limit(), 4);
        window.retry();
        assert_eq!(window.limit(), 2);
        window.retry();
        window.retry();
        assert_eq!(window.limit(), 1);
    }

    #[test]
    fn chunk_size_limits_parallel_payload_memory() {
        let chunk = NonZeroU32::new(8 * MIB).unwrap();
        let mut window = TransferWindow::new(chunk, 16, (16 * MIB) as usize);
        for _ in 0..30 {
            window.verified();
        }
        assert_eq!(window.limit(), 2);
        let chunk = NonZeroU32::new(32 * MIB).unwrap();
        let window = TransferWindow::new(chunk, 16, (16 * MIB) as usize);
        assert_eq!(window.limit(), 1);
    }
}
