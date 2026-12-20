// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Feeds damaged input to the two parsers that read outside text.
//!
//! The damage is random but seeded, so a failure happens again every time. A
//! panic anywhere in the engine ends the run with a failure.

use calvin_core::{Position, Rng};

use crate::{TaskError, TaskResult, say};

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

/// Runs this many rounds on each parser.
pub fn check(rounds: u32) -> TaskResult {
    let alphabet: Vec<char> = ALPHABET.chars().collect();
    let mut rng = Rng::new(1);
    let mut understood = 0_u32;
    for _ in 0..rounds {
        let text = damage(POSITIONS, &alphabet, &mut rng);
        understood += u32::from(try_position(&text)?);
    }
    let mut lines = String::new();
    for _ in 0..rounds {
        lines.push_str(&damage(COMMANDS, &alphabet, &mut rng));
        // Nothing tested here depends on how long the engine thinks.
        lines.push_str("\nstop\n");
    }
    try_commands(&lines)?;
    say(&format!(
        "{rounds} rounds each; {understood} damaged positions were still valid"
    ));
    Ok(())
}

/// One of the samples with up to four small random changes.
fn damage<const N: usize>(samples: [&str; N], alphabet: &[char], rng: &mut Rng) -> String {
    let mut text: Vec<char> = rng
        .choose(&samples)
        .map_or("", |text| text)
        .chars()
        .collect();
    let changes = rng.next_u64() % 5;
    for _ in 0..changes {
        let places: Vec<usize> = (0..text.len()).collect();
        let Some(&place) = rng.choose(&places) else {
            break;
        };
        let letter = rng.choose(alphabet).copied().unwrap_or(' ');
        match rng.next_u64() % 4 {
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
    text.into_iter().collect()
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

    #[test]
    fn samples_are_valid_before_damage() {
        for text in POSITIONS {
            assert!(try_position(text).unwrap(), "{text}");
        }
        assert!(!try_position("junk").unwrap());
    }

    #[test]
    fn stopping_early_is_noticed() {
        assert!(try_commands("isready\n").is_ok());
        assert!(try_commands("quit\n").is_err());
    }

    #[test]
    fn damage_changes_things() {
        let mut rng = Rng::new(1);
        let changed = (0..100).filter(|_| damage(["abc"], &['x'], &mut rng) != "abc");
        assert!(changed.count() > 50);
        assert_eq!(damage([], &[], &mut rng), "");
    }
}
