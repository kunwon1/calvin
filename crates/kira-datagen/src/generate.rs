// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Many games at once.

use std::num::NonZero;
use std::sync::atomic::{AtomicU32, Ordering};
use std::{panic, thread};

use calvin_core::Rng;
use calvin_search::{Evaluator, TableError, TranspositionTable};

use crate::game::{GameSettings, play};
use crate::record::{GameResult, Record};

/// What some games produced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Data {
    /// The positions, in the order of the games.
    pub records: Vec<Record>,
    /// How many games somebody won. Counts only games with any positions.
    pub decided: usize,
}

/// Plays games on several threads.
///
/// # Errors
///
/// Fails if there is not enough memory for the search.
///
/// # Panics
///
/// If a game does, which would be a bug.
pub fn generate(
    evaluator: &(impl Evaluator + Sync),
    settings: GameSettings,
    seed: u64,
    games: u32,
    threads: NonZero<usize>,
) -> Result<Data, TableError> {
    let next = AtomicU32::new(0);
    let work = || {
        let table = TranspositionTable::new(1)?;
        let mut played = Vec::new();
        loop {
            let number = next.fetch_add(1, Ordering::Relaxed);
            if number >= games {
                return Ok(played);
            }
            let seed = game_seed(seed, number);
            played.push((number, play(evaluator, &table, settings, seed)));
        }
    };
    let mut played = Vec::new();
    thread::scope(|scope| {
        let workers: Vec<_> = (0..threads.get()).map(|_| scope.spawn(work)).collect();
        for worker in workers {
            let result = worker
                .join()
                .unwrap_or_else(|bug| panic::resume_unwind(bug));
            played.extend(result?);
        }
        Ok(())
    })?;
    // Threads finish in any order. The data must not depend on that.
    played.sort_by_key(|(number, _)| *number);
    let is_decided = |records: &Vec<Record>| {
        let first = records.first();
        first.is_some_and(|record| record.result() != GameResult::Draw)
    };
    let decided = played.iter().filter(|(_, records)| is_decided(records));
    Ok(Data {
        decided: decided.count(),
        records: played
            .into_iter()
            .flat_map(|(_, records)| records)
            .collect(),
    })
}

/// A seed of its own for each game of each job.
fn game_seed(job: u64, number: u32) -> u64 {
    // Each job counts from a random place of its own, so jobs do not overlap.
    Rng::new(job).next_u64().wrapping_add(u64::from(number))
}

#[cfg(test)]
mod tests {
    use super::*;
    use kira_net::Network;

    fn data(seed: u64, threads: usize) -> Data {
        let settings = GameSettings { nodes: 200 };
        let threads = NonZero::new(threads).unwrap();
        generate(&Network::random(1), settings, seed, 6, threads).unwrap()
    }

    #[test]
    fn threads_do_not_change_the_data() {
        let alone = data(1, 1);
        assert_eq!(alone, data(1, 4));
        assert_ne!(alone, data(2, 1));
        assert_ne!(alone.records.len(), 0);
        assert!(alone.decided <= 6);
    }

    #[test]
    fn every_game_has_its_own_seed() {
        let mut seeds: Vec<u64> = (0..50)
            .flat_map(|job| (0..50).map(move |number| game_seed(job, number)))
            .collect();
        seeds.sort_unstable();
        seeds.dedup();
        assert_eq!(seeds.len(), 2500);
    }
}
