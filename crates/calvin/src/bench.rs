// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! A fixed amount of searching, to tell versions of the engine apart.

use std::fmt;
use std::time::{Duration, Instant};

use calvin_core::{Position, Rng};
use calvin_search::{Game, Limits, Search, StopSignal, TranspositionTable};

use crate::built_in_network;

/// How many positions to search, each from a random game of its own.
const POSITIONS: u32 = 16;

/// How deep to search each one.
const DEPTH: u8 = 5;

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
    let nodes = (0..POSITIONS)
        .map(|number| {
            // Without memory for a table the search still works, but the count
            // would differ; one megabyte can be relied on.
            let table = TranspositionTable::new(1);
            table.map_or(0, |table| {
                Search::new(&kira, &table, &stop)
                    .run(&Game::new(position(number)), &Limits::depth(depth), |_| {})
                    .nodes
            })
        })
        .sum();
    BenchResult {
        nodes,
        time: start.elapsed(),
    }
}

/// The position some moves into a random game: more moves for later numbers.
fn position(number: u32) -> Position {
    let mut rng = Rng::new(number.into());
    let mut position = Position::start();
    for _ in 0..number * 8 {
        let moves = position.legal_moves();
        let Some(&mv) = rng.choose(&moves) else {
            break;
        };
        position.make(mv);
    }
    position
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
        let mut keys: Vec<u64> = (0..POSITIONS)
            .map(|number| {
                assert!(!position(number).legal_moves().is_empty(), "{number}");
                position(number).key().value()
            })
            .collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), 16);
    }
}
