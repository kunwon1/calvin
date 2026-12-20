// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks every published move count.

use std::time::Instant;

use calvin_core::{Position, perft};

use crate::{TaskError, TaskResult, problems, say};

const SUITE: &str = include_str!("../../crates/calvin-core/tests/data/perft.txt");

/// Counts moves from every position in the suite, to every depth it lists.
pub fn check() -> TaskResult {
    problems(wrong_counts(SUITE, u64::MAX)?)
}

/// The counts up to `limit` that do not match.
fn wrong_counts(suite: &str, limit: u64) -> Result<Vec<String>, TaskError> {
    let mut wrong = Vec::new();
    for line in suite.lines().filter(|line| !line.starts_with('#')) {
        let malformed = || TaskError::Usage(format!("malformed perft line: {line}"));
        let mut fields = line.split(" | ");
        let (Some(name), Some(text), Some(counts)) = (fields.next(), fields.next(), fields.next())
        else {
            return Err(malformed());
        };
        let mut position: Position = text.parse().map_err(|_| malformed())?;
        for (depth, count) in (1..).zip(counts.split(' ')) {
            let expected: u64 = count.parse().map_err(|_| malformed())?;
            if expected > limit {
                break;
            }
            let start = Instant::now();
            let found = perft(&mut position, depth);
            let time = start.elapsed().as_millis();
            say(&format!("{name} depth {depth}: {found} in {time} ms"));
            if found != expected {
                wrong.push(format!(
                    "{name} depth {depth}: found {found}, expected {expected}"
                ));
            }
        }
    }
    Ok(wrong)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suite_is_readable_and_right() {
        assert_eq!(wrong_counts(SUITE, 10_000).unwrap().len(), 0);
    }

    #[test]
    fn wrong_counts_are_reported() {
        let line = "start | rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1 | 20 401";
        assert_eq!(wrong_counts(line, u64::MAX).unwrap().len(), 1);
        for line in [
            "start",
            "start | nothing | 20",
            "a | 4k3/8/8/8/8/8/8/4K3 w - - | x",
        ] {
            assert!(wrong_counts(line, u64::MAX).is_err(), "{line}");
        }
    }
}
