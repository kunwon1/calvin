// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! The parts of the Calvin chess engine that talk to chess programs.

#![deny(clippy::indexing_slicing)]

mod bench;
mod command;
mod engine;

pub use bench::{BenchResult, bench};
pub use command::{Command, CommandError, GoParameters};

use std::io::{self, BufRead, Write};
use std::ops::ControlFlow;
use std::sync::Mutex;
use std::thread;

use calvin_core::Position;
use calvin_search::Evaluator;
use kira_net::Network;

use engine::Engine;

/// The seed of the network Calvin plays with until there is a trained one.
const NETWORK_SEED: u64 = 1;

/// Kira, in the form the search can use.
#[derive(Debug)]
struct Kira(Network);

impl Kira {
    fn new() -> Self {
        Self(Network::random(NETWORK_SEED))
    }
}

impl Evaluator for Kira {
    fn evaluate(&self, position: &Position) -> i32 {
        self.0.evaluate(position)
    }
}

/// Runs the engine until the input ends or says `quit`.
///
/// At the end of the input, a search with a limit is allowed to finish.
///
/// ```
/// let mut output = Vec::new();
/// calvin::run(&b"position startpos\ngo depth 2\n"[..], &mut output)?;
/// assert!(String::from_utf8_lossy(&output).contains("\nbestmove "));
/// # Ok::<(), std::io::Error>(())
/// ```
///
/// # Errors
///
/// Fails if the input cannot be read or the output cannot be written. Nothing
/// in the input itself is an error: what makes no sense is reported to the
/// chess program and otherwise ignored.
pub fn run(mut input: impl BufRead, output: impl Write + Send) -> io::Result<()> {
    let kira = Kira::new();
    let output = Mutex::new(output);
    thread::scope(|scope| {
        let mut engine = Engine::new(scope, &kira, &output)?;
        let mut line = Vec::new();
        loop {
            line.clear();
            if input.read_until(b'\n', &mut line)? == 0 {
                return engine.finish();
            }
            if engine.handle(&String::from_utf8_lossy(&line))? == ControlFlow::Break(()) {
                return Ok(());
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn output(input: &[u8]) -> String {
        let mut output = Vec::new();
        run(input, &mut output).unwrap();
        String::from_utf8(output).unwrap()
    }

    #[test]
    fn stops_at_the_end_of_the_input() {
        assert_eq!(output(b"isready"), "readyok\n");
    }

    #[test]
    fn ignores_everything_after_quit() {
        assert_eq!(output(b"quit\nisready\n"), "");
    }

    #[test]
    fn survives_bytes_that_are_not_text() {
        assert_eq!(output(b"\xff\xfe\n\0\nisready\n"), "readyok\n");
    }
}
