// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Games of the engine against itself, refereed by fastchess.
//!
//! This looks for crashes, illegal moves and lost time, not for strength.
//! fastchess must be on the `PATH`, or named by the `FASTCHESS` variable.

use std::env;
use std::num::NonZero;
use std::thread;

use calvin_core::{Position, Rng};

use crate::{TaskResult, problems, say, shell};

/// The record of the games, inside `target`.
const RECORD: &str = "self-play.pgn";

/// The positions the games start from, inside `target`.
const OPENINGS: &str = "self-play.epd";

/// Plays this many games, rounded up to an even number, and checks how each
/// one ended. The opponent is another build of the engine, or this one.
pub fn check(games: u32, opponent: Option<&str>) -> TaskResult {
    shell::cargo(&["build", "--release", "--locked", "--package", "calvin"])?;
    let runner = env::var("FASTCHESS").unwrap_or_else(|_| "fastchess".to_string());
    let rounds = games.div_ceil(2);
    // fastchess adds to a record that exists, which would hide missing games.
    let record = format!("target/{RECORD}");
    shell::write(&record, "")?;
    shell::write(&format!("target/{OPENINGS}"), &openings(rounds))?;
    let engine = engine();
    let engines = [&engine, opponent.unwrap_or(&engine)];
    let arguments = arguments(engines, rounds, games_at_once(processors()));
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    shell::execute_in_target(&runner, &arguments)?;

    let (played, faults) = faults(&shell::read(&record)?, rounds * 2);
    say(&format!("{played} games played, {} faults", faults.len()));
    problems(faults)
}

/// Positions after a few random moves, one on each line.
///
/// The engine always plays the same from the same position, so games need
/// different beginnings. These are for finding faults. Measuring strength
/// takes a published set of fair openings.
fn openings(count: u32) -> String {
    let mut rng = Rng::new(1);
    let mut lines = String::new();
    let mut found = 0;
    while found < count {
        let mut position = Position::start();
        for _ in 0..8 {
            if let Some(&mv) = rng.choose(&position.legal_moves()) {
                position.make(mv);
            }
        }
        if !position.legal_moves().is_empty() {
            lines.push_str(&position.to_string());
            lines.push('\n');
            found += 1;
        }
    }
    lines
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

/// What to tell fastchess: two games from each opening, with colours swapped.
/// The clock is the usual one for fast tests. With much less time, a hiccup of
/// the computer can lose a game that the engine did nothing wrong in.
fn arguments(engines: [&str; 2], rounds: u32, at_once: usize) -> Vec<String> {
    let mut arguments = Vec::new();
    for (engine, name) in engines.into_iter().zip(["name=Calvin", "name=Opponent"]) {
        arguments.extend(["-engine".to_string(), format!("cmd={engine}")]);
        arguments.push(name.to_string());
    }
    let settings = format!(
        "-each tc=8+0.08 -rounds {rounds} -games 2 -repeat -concurrency {at_once} \
         -openings file={OPENINGS} format=epd order=sequential -pgnout file={RECORD}"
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
        let arguments = arguments(["C:/My Engines/calvin.exe", "b"], 150, 5);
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
        let arguments = arguments([&engine(), "b"], 1, 3).join(" ");
        assert!(arguments.contains("-concurrency 3 "));
        assert!(arguments.contains("calvin"));
    }

    #[test]
    fn openings_are_playable_and_different() {
        let text = openings(50);
        let mut lines: Vec<&str> = text.lines().collect();
        for line in &lines {
            let position: Position = line.parse().unwrap();
            assert!(!position.legal_moves().is_empty());
        }
        lines.sort_unstable();
        lines.dedup();
        assert_eq!(lines.len(), 50);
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
