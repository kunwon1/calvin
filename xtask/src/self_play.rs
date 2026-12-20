// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Games of the engine against itself, refereed by fastchess.
//!
//! This looks for crashes, illegal moves and lost time, not for strength.
//! fastchess must be on the `PATH`, or named by the `FASTCHESS` variable.

use std::env;
use std::num::NonZero;
use std::thread;

use crate::{TaskResult, problems, say, shell};

/// The record of the games, inside `target`.
const RECORD: &str = "self-play.pgn";

/// Plays this many games, rounded up to an even number, and checks how each
/// one ended.
pub fn check(games: u32) -> TaskResult {
    shell::cargo(&["build", "--release", "--locked", "--package", "calvin"])?;
    let runner = env::var("FASTCHESS").unwrap_or_else(|_| "fastchess".to_string());
    let rounds = games.div_ceil(2);
    // fastchess adds to a record that exists, which would hide missing games.
    let record = format!("target/{RECORD}");
    shell::write(&record, "")?;
    let arguments = arguments(&engine(), rounds, games_at_once(processors()));
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    shell::execute_in_target(&runner, &arguments)?;

    let (played, faults) = faults(&shell::read(&record)?, rounds * 2);
    say(&format!("{played} games played, {} faults", faults.len()));
    problems(faults)
}

/// The path of the engine's release build.
fn engine() -> String {
    let name = format!("calvin{}", env::consts::EXE_SUFFIX);
    let path = shell::root().join("target/release").join(name);
    path.to_string_lossy().into_owned()
}

/// The number of processors this machine offers.
fn processors() -> usize {
    thread::available_parallelism().map_or(1, NonZero::get)
}

/// How many games to play at once: one processor is left for everything else,
/// because fastchess refuses more games than there are processors.
fn games_at_once(processors: usize) -> usize {
    processors.saturating_sub(1).max(1)
}

/// What to tell fastchess: two games a round, with colours swapped, at the
/// usual short time control.
fn arguments(engine: &str, rounds: u32, at_once: usize) -> Vec<String> {
    let mut arguments = Vec::new();
    for name in ["name=Calvin-A", "name=Calvin-B"] {
        arguments.extend(["-engine".to_string(), format!("cmd={engine}")]);
        arguments.push(name.to_string());
    }
    let settings = format!(
        "-each tc=8+0.08 -rounds {rounds} -games 2 -concurrency {at_once} -pgnout file={RECORD}"
    );
    arguments.extend(settings.split(' ').map(str::to_string));
    arguments
}

/// Counts the games in a record and lists the ones that did not end properly.
fn faults(record: &str, expected: u32) -> (usize, Vec<String>) {
    let endings: Vec<&str> = record
        .lines()
        .filter(|line| line.starts_with("[Termination "))
        .collect();
    let played = record
        .lines()
        .filter(|line| line.starts_with("[Result "))
        .count();
    let mut faults: Vec<String> = endings
        .iter()
        .filter(|ending| !ending.contains("\"normal\""))
        .map(|ending| format!("a game ended badly: {ending}"))
        .collect();
    if u32::try_from(played) != Ok(expected) || endings.len() != played {
        faults.push(format!("{played} of {expected} games were recorded"));
    }
    (played, faults)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_paths_may_contain_spaces() {
        let arguments = arguments("C:/My Engines/calvin.exe", 150, 5);
        assert_eq!(arguments[1], "cmd=C:/My Engines/calvin.exe");
        assert!(arguments.join(" ").contains("-rounds 150 -games 2"));
    }

    #[test]
    fn never_more_games_than_processors() {
        for (processors, games) in [(1, 1), (2, 1), (4, 3), (6, 5)] {
            assert_eq!(games_at_once(processors), games);
        }
        let here = games_at_once(processors());
        assert!((1..=processors()).contains(&here));
        let arguments = arguments(&engine(), 1, 3).join(" ");
        assert!(arguments.contains("-concurrency 3 "));
        assert!(arguments.contains("calvin"));
    }

    #[test]
    fn bad_endings_are_found() {
        let good = "[Result \"1-0\"]\n[Termination \"normal\"]\n";
        let bad = "[Result \"0-1\"]\n[Termination \"illegal move\"]\n";
        assert_eq!(faults(&good.repeat(2), 2), (2, Vec::new()));
        assert_eq!(faults(&format!("{good}{bad}"), 2).1.len(), 1);
        assert_eq!(faults(good, 2).1.len(), 1);
    }
}
