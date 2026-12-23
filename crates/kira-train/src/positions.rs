// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the positions to train on come from: memory, or files too large
//! for it.

use std::ops::Range;

use kira_datagen::{DataError, Record, RecordFiles};

/// A numbered list of positions that can be read a piece at a time.
pub trait Positions {
    /// How many there are.
    fn count(&self) -> u64;

    /// Reads some of them and adds them to `into`.
    ///
    /// # Errors
    ///
    /// Fails if they cannot be read.
    fn read(&mut self, range: Range<u64>, into: &mut Vec<Record>) -> Result<(), DataError>;
}

impl Positions for &[Record] {
    fn count(&self) -> u64 {
        u64::try_from(self.len()).unwrap_or(u64::MAX)
    }

    fn read(&mut self, range: Range<u64>, into: &mut Vec<Record>) -> Result<(), DataError> {
        let place = |number| usize::try_from(number).unwrap_or(usize::MAX);
        let wanted = self.get(place(range.start)..place(range.end));
        into.extend(wanted.ok_or(DataError::CutShort)?);
        Ok(())
    }
}

impl Positions for RecordFiles {
    fn count(&self) -> u64 {
        self.count()
    }

    fn read(&mut self, range: Range<u64>, into: &mut Vec<Record>) -> Result<(), DataError> {
        self.read(range, into)
    }
}
