// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! The parts of the Calvin chess engine that talk to chess programs.
//!
//! For now Calvin plays any legal move, chosen at random. Search comes next.

#![deny(clippy::indexing_slicing)]

mod command;
mod engine;

pub use command::{Command, CommandError};
pub use engine::Engine;

use std::hash::{BuildHasher, RandomState};
use std::io::{self, BufRead, Write};
use std::ops::ControlFlow;

/// Runs the engine until the input ends or says `quit`.
///
/// The same input and `seed` always give the same output.
///
/// ```
/// let mut output = Vec::new();
/// calvin::run(&b"isready\nquit\n"[..], &mut output, 0)?;
/// assert_eq!(output, b"readyok\n");
/// # Ok::<(), std::io::Error>(())
/// ```
///
/// # Errors
///
/// Fails if the input cannot be read or the output cannot be written. Nothing
/// in the input itself is an error: what makes no sense is reported to the
/// chess program and otherwise ignored.
pub fn run(mut input: impl BufRead, mut output: impl Write, seed: u64) -> io::Result<()> {
    let mut engine = Engine::new(seed);
    let mut line = Vec::new();
    loop {
        line.clear();
        if input.read_until(b'\n', &mut line)? == 0 {
            return Ok(());
        }
        let flow = engine.handle(&String::from_utf8_lossy(&line), &mut output)?;
        // The chess program waits for answers, so none may sit in a buffer.
        output.flush()?;
        if flow == ControlFlow::Break(()) {
            return Ok(());
        }
    }
}

/// A seed that differs from one run of the program to the next.
#[must_use]
pub fn fresh_seed() -> u64 {
    // The standard library seeds its hash maps randomly; hashing anything
    // with such a seed gives a random number.
    RandomState::new().hash_one(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_seeds_differ() {
        assert_ne!(fresh_seed(), fresh_seed());
    }

    #[test]
    fn stops_at_the_end_of_the_input() {
        let mut output = Vec::new();
        run(&b"isready"[..], &mut output, 0).unwrap();
        assert_eq!(output, b"readyok\n");
    }

    #[test]
    fn ignores_everything_after_quit() {
        let mut output = Vec::new();
        run(&b"quit\nisready\n"[..], &mut output, 0).unwrap();
        assert_eq!(output, b"");
    }

    #[test]
    fn survives_bytes_that_are_not_text() {
        let mut output = Vec::new();
        run(&b"\xff\xfe\n\0\nisready\n"[..], &mut output, 0).unwrap();
        assert_eq!(output, b"readyok\n");
    }
}
