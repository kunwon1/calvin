// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Games of the engine against itself, refereed by fastchess.
//!
//! This looks for crashes, illegal moves and lost time, not for strength.
//! fastchess must be on the `PATH`, or named by the `FASTCHESS` variable.

use std::env;

use crate::{TaskResult, problems, say, shell};

/// The record of the games, inside `target`.
const RECORD: &str = "self-play.pgn";

/// Plays this many games, rounded up to an even number, and checks how each
/// one ended.
pub fn check(games: u32) -> TaskResult {
    shell::cargo(&["build", "--release", "--locked", "--package", "calvin"])?;
    let runner = env::var("FASTCHESS").unwrap_or_else(|_| "fastchess".to_string());
    let name = format!("calvin{}", env::consts::EXE_SUFFIX);
    let engine = shell::root().join("target/release").join(name);
    let rounds = games.div_ceil(2);
    // fastchess adds to a record that exists, which would hide missing games.
    let record = format!("target/{RECORD}");
    shell::write(&record, "")?;
    let arguments = arguments(&engine.to_string_lossy(), rounds);
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    shell::execute_in_target(&runner, &arguments)?;

    let (played, faults) = faults(&shell::read(&record)?, rounds * 2);
    say(&format!("{played} games played, {} faults", faults.len()));
    problems(faults)
}

/// What to tell fastchess: two games a round, with colours swapped, at the
/// usual short time control.
fn arguments(engine: &str, rounds: u32) -> Vec<String> {
    let mut arguments = Vec::new();
    for name in ["name=Calvin-A", "name=Calvin-B"] {
        arguments.extend(["-engine".to_string(), format!("cmd={engine}")]);
        arguments.push(name.to_string());
    }
    let settings =
        format!("-each tc=8+0.08 -rounds {rounds} -games 2 -concurrency 5 -pgnout file={RECORD}");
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
        let arguments = arguments("C:/My Engines/calvin.exe", 150);
        assert_eq!(arguments[1], "cmd=C:/My Engines/calvin.exe");
        assert!(arguments.join(" ").contains("-rounds 150 -games 2"));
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
