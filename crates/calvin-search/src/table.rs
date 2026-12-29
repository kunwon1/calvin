// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Remembering what was found out about positions already searched.

use std::error::Error;
use std::fmt;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};

use calvin_core::{Key, Move, MoveKind};

use crate::score::Score;

/// What a stored score says about the true one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Bound {
    /// The score is exact.
    Exact = 1,
    /// The true score is this or higher.
    Lower = 2,
    /// The true score is this or lower.
    Upper = 3,
}

/// What the table remembers about one position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    /// The best move found, in the form `brief` gives.
    pub(crate) best: u16,
    /// The score, with checkmates counted from this position.
    pub(crate) score: Score,
    /// How far ahead the search looked from here.
    pub(crate) depth: u8,
    pub(crate) bound: Bound,
}

impl Entry {
    /// What was found out at `ply`.
    pub(crate) fn new(best: u16, score: Score, ply: u8, depth: u8, bound: Bound) -> Self {
        Self {
            best,
            score: score.relative_to(ply),
            depth,
            bound,
        }
    }

    /// The score at `ply`, if it settles whether the true one lies above
    /// `alpha`, below `beta`, or where between them.
    pub(crate) fn decides(self, ply: u8, alpha: Score, beta: Score) -> Option<Score> {
        let score = self.score.seen_from(ply);
        let enough = match self.bound {
            Bound::Exact => true,
            Bound::Lower => score >= beta,
            Bound::Upper => score <= alpha,
        };
        enough.then_some(score)
    }
}

/// A move in 16 bits. Two legal moves in one position are never the same.
pub(crate) fn brief(mv: Move) -> u16 {
    let extra = match mv.kind() {
        MoveKind::Promotion(piece) => piece as u16,
        // In Chess960 the king may also step to the same square.
        MoveKind::Castle(_) => 8,
        _ => 0,
    };
    mv.from() as u16 | (mv.to() as u16) << 6 | extra << 12
}

/// One place in the table.
///
/// Threads write without waiting for each other, so a reader may find the two
/// halves from different writes. The first half is mixed with the second, so
/// such a pair does not match any key and is ignored.
#[derive(Debug, Default)]
struct Slot {
    mixed_key: AtomicU64,
    data: AtomicU64,
}

/// A memory of positions already searched, shared between threads.
///
/// Different positions can fall on the same slot, and then one is forgotten.
#[derive(Debug)]
pub struct TranspositionTable {
    slots: Vec<Slot>,
    /// Which search is running, so that old entries can be told from new.
    generation: AtomicU8,
}

/// There is not enough memory for a table of the size asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableError;

impl fmt::Display for TableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not enough memory for the hash table")
    }
}

impl Error for TableError {}

impl TranspositionTable {
    /// An empty table that takes up this many megabytes. One of no megabytes
    /// remembers nothing.
    ///
    /// # Errors
    ///
    /// Fails if there is not enough memory.
    pub fn new(megabytes: usize) -> Result<Self, TableError> {
        let count = megabytes
            .checked_mul(1024 * 1024 / size_of::<Slot>())
            .ok_or(TableError)?;
        let mut slots = Vec::new();
        slots.try_reserve_exact(count).map_err(|_| TableError)?;
        slots.resize_with(count, Slot::default);
        Ok(Self {
            slots,
            generation: AtomicU8::new(0),
        })
    }

    /// Forgets everything.
    pub fn clear(&self) {
        for slot in &self.slots {
            slot.mixed_key.store(0, Ordering::Relaxed);
            slot.data.store(0, Ordering::Relaxed);
        }
        self.generation.store(0, Ordering::Relaxed);
    }

    /// Marks everything stored so far as old, and so first to be replaced.
    pub(crate) fn start_search(&self) {
        self.generation.fetch_add(1, Ordering::Relaxed);
    }

    /// What is known about the position with this key.
    pub(crate) fn find(&self, key: Key) -> Option<Entry> {
        let slot = self.slot(key)?;
        let data = slot.data.load(Ordering::Relaxed);
        let matches = slot.mixed_key.load(Ordering::Relaxed) ^ data == key.value();
        unpack(data).filter(|_| matches).map(|(entry, _)| entry)
    }

    /// Remembers something, unless the slot holds a deeper result from the
    /// same search.
    pub(crate) fn store(&self, key: Key, entry: Entry) {
        let Some(slot) = self.slot(key) else {
            return;
        };
        let generation = self.generation.load(Ordering::Relaxed);
        if let Some((old, age)) = unpack(slot.data.load(Ordering::Relaxed))
            && age == generation
            && old.depth > entry.depth
        {
            return;
        }
        let data = pack(entry, generation);
        slot.mixed_key.store(key.value() ^ data, Ordering::Relaxed);
        slot.data.store(data, Ordering::Relaxed);
    }

    /// The slot for a key: the key's share of its range, as a share of the
    /// table.
    fn slot(&self, key: Key) -> Option<&Slot> {
        let count = u128::try_from(self.slots.len()).ok()?;
        let place = (u128::from(key.value()) * count) >> 64;
        self.slots.get(usize::try_from(place).ok()?)
    }
}

fn pack(entry: Entry, generation: u8) -> u64 {
    let [best_low, best_high] = entry.best.to_le_bytes();
    let [score_low, score_high] = entry.score.value().to_le_bytes();
    u64::from_le_bytes([
        best_low,
        best_high,
        score_low,
        score_high,
        entry.depth,
        entry.bound as u8,
        generation,
        0,
    ])
}

/// The entry in a slot's data and its generation, or `None` if it is empty.
fn unpack(data: u64) -> Option<(Entry, u8)> {
    let [b0, b1, s0, s1, depth, bound, generation, _] = data.to_le_bytes();
    let entry = Entry {
        best: u16::from_le_bytes([b0, b1]),
        score: Score::from_value(i16::from_le_bytes([s0, s1])),
        depth,
        bound: match bound {
            1 => Bound::Exact,
            2 => Bound::Lower,
            3 => Bound::Upper,
            _ => return None,
        },
    };
    Some((entry, generation))
}

#[cfg(test)]
mod tests {
    use super::*;
    use calvin_core::Position;

    fn entry(depth: u8) -> Entry {
        Entry {
            best: 0xABC,
            score: Score::evaluation(-77),
            depth,
            bound: Bound::Lower,
        }
    }

    #[test]
    fn remembers_by_key() {
        let table = TranspositionTable::new(1).unwrap();
        let key = Position::start().key();
        let other: Position = "4k3/8/8/8/8/8/8/4K3 w - - 0 1".parse().unwrap();
        assert_eq!(table.find(key), None);
        table.store(key, entry(3));
        assert_eq!(table.find(key), Some(entry(3)));
        assert_eq!(table.find(other.key()), None);
        table.clear();
        assert_eq!(table.find(key), None);
    }

    #[test]
    fn deeper_results_stay_until_the_next_search() {
        let table = TranspositionTable::new(1).unwrap();
        let key = Position::start().key();
        table.store(key, entry(5));
        table.store(key, entry(3));
        assert_eq!(table.find(key), Some(entry(5)));
        table.start_search();
        table.store(key, entry(3));
        assert_eq!(table.find(key), Some(entry(3)));
    }

    #[test]
    fn half_written_slots_are_ignored() {
        let table = TranspositionTable::new(1).unwrap();
        let key = Position::start().key();
        table.store(key, entry(5));
        let slot = table.slot(key).unwrap();
        slot.data.store(pack(entry(6), 0), Ordering::Relaxed);
        assert_eq!(table.find(key), None);
    }

    #[test]
    fn sizes() {
        let nothing = TranspositionTable::new(0).unwrap();
        nothing.store(Position::start().key(), entry(1));
        assert_eq!(nothing.find(Position::start().key()), None);
        let error = TranspositionTable::new(usize::MAX / 1024 / 1024).unwrap_err();
        assert!(error.to_string().contains("memory"));
        assert!(TranspositionTable::new(usize::MAX).is_err());
    }

    #[test]
    fn legal_moves_have_different_briefs() {
        let position: Position = "1n2k3/P7/8/8/8/8/8/R3K2R w KQ - 0 1".parse().unwrap();
        let moves = position.legal_moves();
        let mut briefs: Vec<u16> = moves.iter().copied().map(brief).collect();
        briefs.sort_unstable();
        briefs.dedup();
        assert_eq!(briefs.len(), moves.len());
    }
}
