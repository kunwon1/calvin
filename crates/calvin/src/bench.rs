// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! A fixed amount of searching, to tell versions of the engine apart.

use std::fmt;
use std::time::{Duration, Instant};

use calvin_core::Position;
use calvin_search::{Game, Limits, Search, StopSignal, TranspositionTable};

use crate::bench_positions::POSITIONS;
use crate::built_in_network;

/// How deep to search each position.
///
/// Some rules of the search act only from depth 6: the two-ply reduction, and
/// passing the turn where the reply may pass too. Moves from the root are
/// searched one ply less deeply than the root, so it takes 7 to reach them.
const DEPTH: u8 = 7;

// At depth 5, a fault in the null move went unnoticed (issue 2).
const _: () = assert!(DEPTH >= 7, "bench must reach every rule of the search");

/// What [`bench()`] measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BenchResult {
    /// How many positions the searches looked at in all. Any change to how
    /// the engine plays almost certainly changes this number, and nothing
    /// else does, so it serves as a fingerprint.
    pub nodes: u64,
    /// How long it took.
    pub time: Duration,
}

impl fmt::Display for BenchResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let speed = per_second(self.nodes, self.time);
        write!(f, "{} nodes {speed} nps", self.nodes)
    }
}

/// A count as a rate.
pub(crate) fn per_second(count: u64, time: Duration) -> u128 {
    u128::from(count) * 1_000_000 / time.as_micros().max(1)
}

/// Searches a fixed set of positions to a fixed depth.
#[must_use]
pub fn bench() -> BenchResult {
    measure(DEPTH)
}

fn measure(depth: u8) -> BenchResult {
    let kira = built_in_network();
    let stop = StopSignal::default();
    let start = Instant::now();
    let nodes = POSITIONS
        .iter()
        // The tests make sure that every one of them can be read.
        .filter_map(|text| text.parse::<Position>().ok())
        .map(|position| {
            // Without memory for a table the search still works, but the count
            // would differ; one megabyte can be relied on.
            let table = TranspositionTable::new(1);
            table.map_or(0, |table| {
                Search::new(&kira, &table, &stop)
                    .run(&Game::new(position), &Limits::depth(depth), |_| {})
                    .nodes
            })
        })
        .sum();
    BenchResult {
        nodes,
        time: start.elapsed(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_the_same_every_time() {
        let first = measure(2);
        assert_eq!(first.nodes, measure(2).nodes);
        assert!(first.nodes > 1000);
        assert!(first.to_string().contains(" nodes "));
    }

    #[test]
    fn positions_differ_and_are_not_finished_games() {
        let mut keys: Vec<u64> = POSITIONS
            .iter()
            .map(|text| {
                let position: Position = text.parse().unwrap();
                assert!(!Game::new(position.clone()).is_drawn(), "{text}");
                assert!(!position.legal_moves().is_empty(), "{text}");
                position.key().value()
            })
            .collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), POSITIONS.len());
    }
}
