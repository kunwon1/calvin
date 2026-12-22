// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Feeds damaged input to the two parsers that read outside text.
//!
//! The damage is random but comes from a seed, which is printed first: the same
//! seed gives the same damage, so a failure can be repeated, and another seed
//! gives other damage. A panic anywhere in the engine is a failure.
//!
//! `proptest` makes the damage. When something fails, it looks for the least
//! damage that still does, and that is what is shown.

use std::cell::Cell;
use std::fmt::Debug;

use calvin_core::Position;
use proptest::collection::vec;
use proptest::prelude::{Strategy, any};
use proptest::sample::{Index, select};
use proptest::test_runner::{Config, RngAlgorithm, TestCaseError, TestError, TestRng, TestRunner};

use crate::{TaskError, TaskResult, say};

/// How many lines the engine is given before it is started again.
const LINES: u32 = 100;

const POSITIONS: [&str; 4] = [
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
    "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
    "rnbqkbnr/ppp1p1pp/8/3pPp2/8/8/PPPP1PPP/RNBQKBNR w KQkq f6 0 3",
    "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 b - - 99 65535",
];

const COMMANDS: [&str; 9] = [
    "uci",
    "isready",
    "ucinewgame",
    "setoption name MultiPV value 2",
    "setoption name Move Overhead value 30",
    "position startpos moves e2e4 e7e5 g1f3",
    "position fen 4k3/P7/8/8/8/8/8/R3K2R w KQ - 0 1 moves a7a8q e8e7 e1c1",
    "go wtime 1000 btime 1000 winc 10 binc 10",
    "go infinite",
];

/// What damage inserts: characters that mean something to one of the parsers.
const ALPHABET: &str = " /-0123456789abcdefghKQkqRrBbNnPpwx\tmovesfen\u{e9}\u{1f600}\0";

/// Runs this many rounds on each parser, with the damage this seed gives.
pub fn check(rounds: u32, seed: u64) -> TaskResult {
    // Said before anything can go wrong, because a panic says nothing of it.
    say(&format!("to repeat this: cargo xtask fuzz {rounds} {seed}"));
    let understood = feed(rounds, seed)?;
    say(&format!(
        "{rounds} rounds each; {understood} damaged positions were still valid"
    ));
    Ok(())
}

/// Damages input and feeds it to both parsers. Returns how many positions
/// were still valid.
fn feed(rounds: u32, seed: u64) -> Result<u32, TaskError> {
    let understood = Cell::new(0_u32);
    search(rounds, seed, &damaged(&POSITIONS), |text| {
        understood.set(understood.get() + u32::from(try_position(&text)?));
        Ok(())
    })?;
    let size = usize::try_from(LINES).unwrap_or(1);
    let lines = vec(damaged(&COMMANDS), size);
    search(rounds.div_ceil(LINES), seed, &lines, |lines| {
        // Nothing tested here depends on how long the engine thinks.
        let lines: Vec<String> = lines.iter().map(|line| format!("{line}\nstop\n")).collect();
        try_commands(&lines.concat())
    })?;
    Ok(understood.get())
}

/// Tries `rounds` inputs. If one fails, finds the simplest that does.
fn search<S: Strategy>(
    rounds: u32,
    seed: u64,
    inputs: &S,
    test: impl Fn(S::Value) -> TaskResult,
) -> TaskResult
where
    S::Value: Debug,
{
    let config = Config {
        cases: rounds,
        // The seed is all it takes to repeat a failure.
        failure_persistence: None,
        ..Config::default()
    };
    let mut bytes = [0; 32];
    for (byte, given) in bytes.iter_mut().zip(seed.to_le_bytes()) {
        *byte = given;
    }
    let rng = TestRng::from_seed(RngAlgorithm::ChaCha, &bytes);
    let result = TestRunner::new_with_rng(config, rng).run(inputs, |input| {
        test(input).map_err(|error| TestCaseError::fail(error.to_string()))
    });
    result.map_err(|error| {
        TaskError::Usage(match error {
            TestError::Fail(reason, input) => format!("{reason}\nthe input was: {input:?}"),
            TestError::Abort(reason) => reason.to_string(),
        })
    })
}

/// One of the samples with up to four small random changes.
fn damaged(samples: &'static [&'static str]) -> impl Strategy<Value = String> {
    let letters: Vec<char> = ALPHABET.chars().collect();
    let change = (any::<Index>(), 0..4_u8, select(letters));
    (select(samples), vec(change, 0..=4)).prop_map(|(sample, changes)| {
        let mut text: Vec<char> = sample.chars().collect();
        for (place, kind, letter) in changes {
            damage(&mut text, place, kind, letter);
        }
        text.into_iter().collect()
    })
}

/// Changes some text in one place, unless there is none left.
fn damage(text: &mut Vec<char>, place: Index, kind: u8, letter: char) {
    if text.is_empty() {
        return;
    }
    let place = place.index(text.len());
    match kind {
        0 => {
            text.remove(place);
        }
        1 => text.insert(place, letter),
        2 => text.truncate(place),
        _ => {
            if let Some(changed) = text.get_mut(place) {
                *changed = letter;
            }
        }
    }
}

/// Reads a position. If it is valid, checks that it behaves like one.
fn try_position(text: &str) -> Result<bool, TaskError> {
    let Ok(mut position) = text.parse::<Position>() else {
        return Ok(false);
    };
    let before = position.clone();
    let written = position.to_string();
    for &mv in &*position.legal_moves() {
        let undo = position.make(mv);
        position.unmake(mv, undo);
    }
    if position == before && written.parse().as_ref() == Ok(&before) {
        Ok(true)
    } else {
        Err(TaskError::Usage(format!(
            "does not survive a round trip: {text}"
        )))
    }
}

/// Gives the engine some input. Every answer must be one a chess program
/// expects, and the engine must still be there at the end.
fn try_commands(lines: &str) -> TaskResult {
    let mut output = Vec::new();
    let input = format!("{lines}setoption name the end\n");
    calvin::run(input.as_bytes(), &mut output)
        .map_err(|error| TaskError::Io("the engine".to_string(), error))?;
    let output = String::from_utf8_lossy(&output);
    let known = ["id ", "option ", "uciok", "readyok", "bestmove ", "info "];
    for answer in output.lines() {
        if !known.iter().any(|start| answer.starts_with(start)) {
            return Err(TaskError::Usage(format!("unexpected answer: {answer}")));
        }
    }
    if output.ends_with("no option named the end\n") {
        Ok(())
    } else {
        Err(TaskError::Usage("the engine stopped early".to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell;

    #[test]
    fn samples_are_valid_before_damage() {
        for text in POSITIONS {
            assert!(try_position(text).unwrap(), "{text}");
        }
        assert!(!try_position("junk").unwrap());
    }

    /// The weekly run once fed the parsers the same input every week.
    #[test]
    fn the_seed_decides_the_damage() {
        let valid = [1, 2, 3].map(|seed| feed(500, seed).unwrap());
        assert_eq!(valid, [1, 2, 3].map(|seed| feed(500, seed).unwrap()));
        assert!(valid.iter().any(|count| *count != valid[0]), "{valid:?}");
    }

    #[test]
    fn the_weekly_run_has_a_new_seed_every_time() {
        let workflow = shell::read(".github/workflows/scheduled.yml").unwrap();
        let mut runs = workflow.lines().filter(|line| line.contains("xtask fuzz"));
        assert!(runs.next().unwrap().ends_with(" \"$GITHUB_RUN_NUMBER\""));
        assert!(runs.next().is_none());
    }

    #[test]
    fn stopping_early_is_noticed() {
        assert!(try_commands("isready\n").is_ok());
        assert!(try_commands("quit\n").is_err());
    }

    #[test]
    fn failures_are_made_simple() {
        let failure = |test: fn(&str) -> TaskResult| {
            let result = search(1000, 1, &damaged(&["abcdef"]), |text| test(&text));
            result.unwrap_err().to_string()
        };
        // One letter less is the least damage there is.
        let shorter = failure(|text| {
            if text.chars().count() == 6 {
                Ok(())
            } else {
                Err(TaskError::Usage("too short".to_string()))
            }
        });
        assert_eq!(shorter, "too short\nthe input was: \"bcdef\"");
        let panicking = failure(|text| {
            assert!(text.starts_with('a'), "the first letter is gone");
            Ok(())
        });
        assert!(
            panicking.contains("the first letter is gone"),
            "{panicking}"
        );
    }

    #[test]
    fn damage_changes_things() {
        let changed = Cell::new(0);
        search(100, 1, &damaged(&["abc"]), |text| {
            changed.set(changed.get() + u32::from(text != "abc"));
            Ok(())
        })
        .unwrap();
        assert!(changed.get() > 50);
        search(100, 1, &damaged(&[""]), |text| {
            assert_eq!(text, "");
            Ok(())
        })
        .unwrap();
    }
}
