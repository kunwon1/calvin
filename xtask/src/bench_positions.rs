// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Finds the positions `calvin bench` searches, in games Calvin plays against
//! itself.
//!
//! One position comes from each game: from near the start in the first game,
//! from near the end in the last, and evenly spread in between. Nothing else
//! is looked at, so nobody chooses positions that suit the engine.
//!
//! The games depend on the search. Run again after the search has changed,
//! this finds other positions, and speeds measured before and after can no
//! longer be compared. So it is run only when there is a reason to.

use std::fmt::Write;
use std::num::NonZero;

use kira_datagen::{GameSettings, Record, generate};
use kira_net::Network;

use crate::{TaskError, shell};

/// How many positions to find.
const COUNT: usize = 24;

/// How many positions the search looks at for each move of the games.
const NODES: u64 = 5000;

/// The network that plays the games.
const NETWORK: &str = "networks/kira-15.kira";

/// The source file that holds the positions.
pub fn source_file() -> Result<String, TaskError> {
    file_with(&find(&load(NETWORK)?, COUNT, NODES)?)
}

fn load(path: &str) -> Result<Network, TaskError> {
    Network::from_bytes(&shell::read_bytes(path)?).map_err(|error| odd(&error))
}

fn file_with(positions: &[String]) -> Result<String, TaskError> {
    let mut text = format!(
        "// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! The positions `calvin bench` searches, from games of Calvin against itself.
//!
//! Written by `cargo xtask find-bench-positions`, with {NETWORK}
//! and {NODES} positions a move. Do not edit by hand.

pub(crate) const POSITIONS: [&str; {}] = [
",
        positions.len()
    );
    for position in positions {
        writeln!(text, "    \"{position}\",").map_err(|error| odd(&error))?;
    }
    text.push_str("];\n");
    Ok(text)
}

/// Plays `count` games and takes one position from each.
fn find(network: &Network, count: usize, nodes: u64) -> Result<Vec<String>, TaskError> {
    (0..count)
        .map(|number| {
            let settings = GameSettings { nodes };
            let seed = u64::try_from(number).map_err(|error| odd(&error))?;
            let data = generate(network, settings, seed, 1, NonZero::<usize>::MIN);
            let records = data.map_err(|error| odd(&error))?.records;
            let record = pick(&records, number, count)
                .ok_or_else(|| odd(&format!("game {number} has no positions")))?;
            let position = record.position().map_err(|error| odd(&error))?;
            Ok(position.to_string())
        })
        .collect()
}

/// The position as far into its game as game `number` is into all `count`.
fn pick(records: &[Record], number: usize, count: usize) -> Option<&Record> {
    records.get(records.len() * (2 * number + 1) / (2 * count))
}

fn odd(error: &impl ToString) -> TaskError {
    TaskError::Usage(format!("finding positions: {}", error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use calvin_core::Position;
    use kira_datagen::GameResult;

    #[test]
    fn positions_come_from_every_part_of_a_game() {
        let position = Position::start();
        let records: Vec<Record> = (0..10)
            .map(|left| Record::new(&position, 0, GameResult::Draw, left))
            .collect();
        let picked = |number| pick(&records, number, 5).unwrap().plies_left();
        assert_eq!([0, 1, 2, 3, 4].map(picked), [1, 3, 5, 7, 9]);
        assert!(pick(&[], 0, 5).is_none());
        let error = odd(&"no luck").to_string();
        assert_eq!(error, "finding positions: no luck");
    }

    #[test]
    fn finds_the_same_real_positions_every_time() {
        let network = Network::random(1);
        let found = find(&network, 3, 50).unwrap();
        assert_eq!(found, find(&network, 3, 50).unwrap());
        for text in &found {
            let position: Position = text.parse().unwrap();
            assert!(!position.legal_moves().is_empty());
        }
        let text = file_with(&found).unwrap();
        assert!(text.contains("POSITIONS: [&str; 3]"));
        assert!(found.iter().all(|position| text.contains(position)));
    }

    #[test]
    fn loads_only_networks() {
        assert!(load(NETWORK).is_ok());
        assert!(matches!(load("LICENSE"), Err(TaskError::Usage(_))));
        assert!(matches!(load("no-such-file"), Err(TaskError::Io(..))));
    }

    #[test]
    fn the_committed_file_is_one_this_writes() {
        let committed = shell::read("crates/calvin/src/bench_positions.rs").unwrap();
        let quoted = committed.lines().filter_map(|line| {
            let line = line.trim().strip_prefix('"')?;
            line.strip_suffix("\",").map(str::to_string)
        });
        let positions: Vec<String> = quoted.collect();
        assert_eq!(positions.len(), COUNT);
        assert_eq!(file_with(&positions).unwrap(), committed.replace('\r', ""));
    }
}
