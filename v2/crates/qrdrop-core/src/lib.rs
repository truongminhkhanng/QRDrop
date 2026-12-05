//! Shared byte-range geometry for native and WebAssembly transfers.

use std::{num::NonZeroU32, ops::Range};
mod approval;
mod manifest;
mod schedule;
mod window;

pub use approval::{APPROVAL_TIMEOUT, Approval, ApprovalError};
pub use manifest::{FileOffer, Manifest, ManifestError, ManifestLimits};
pub use schedule::{ChunkSchedule, VerifiedRange};
pub use window::TransferWindow;

pub const MIB: u32 = 1024 * 1024;
pub const BENCHMARK_CHUNK_SIZES: [u32; 5] = [2 * MIB, 4 * MIB, 8 * MIB, 16 * MIB, 32 * MIB];
pub const BENCHMARK_CONCURRENCY: [usize; 5] = [1, 2, 4, 8, 16];

/// A fixed chunk layout for one immutable file length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkLayout {
    length: u64,
    chunk_size: NonZeroU32,
}

impl ChunkLayout {
    pub const fn new(length: u64, chunk_size: NonZeroU32) -> Self {
        Self { length, chunk_size }
    }

    pub fn count(self) -> u64 {
        self.length.div_ceil(u64::from(self.chunk_size.get()))
    }

    /// Returns the half-open range of an existing chunk, including a short tail.
    pub fn range(self, index: u64) -> Option<Range<u64>> {
        if index >= self.count() {
            return None;
        }

        let chunk_size = u64::from(self.chunk_size.get());
        let start = index * chunk_size;
        let length = chunk_size.min(self.length - start);
        Some(start..start + length)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_files_have_no_chunks() {
        let layout = ChunkLayout::new(0, NonZeroU32::MIN);
        assert_eq!(layout.count(), 0);
        assert_eq!(layout.range(0), None);
    }

    #[test]
    fn out_of_order_ranges_cover_large_file_with_short_tail() {
        let chunk_size = NonZeroU32::new(2 * MIB).unwrap();
        let length = 5 * 1024 * u64::from(MIB) + 13;
        let layout = ChunkLayout::new(length, chunk_size);

        assert_eq!(layout.count(), 2561);
        assert_eq!(layout.range(2560), Some(length - 13..length));
        assert_eq!(layout.range(0), Some(0..2 * u64::from(MIB)));
        assert_eq!(layout.range(2561), None);
    }

    #[test]
    fn last_offset_does_not_overflow_at_maximum_length() {
        let layout = ChunkLayout::new(u64::MAX, NonZeroU32::new(2).unwrap());
        assert_eq!(
            layout.range(layout.count() - 1),
            Some(u64::MAX - 1..u64::MAX)
        );
    }
}
