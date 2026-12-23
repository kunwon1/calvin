// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! The parts of the Calvin chess engine that talk to chess programs.

#![deny(clippy::indexing_slicing)]

mod bench;
mod bench_positions;
mod command;
mod engine;

pub use bench::{BenchResult, bench};
pub use command::{Command, CommandError, GoParameters};

use std::io::{self, BufRead, Write};
use std::ops::ControlFlow;
use std::sync::Mutex;
use std::thread;

use kira_net::Network;

use engine::Engine;

/// The best network so far. Learning rounds put new ones in this folder, and
/// the tests make sure that this is always the newest.
const BEST_NETWORK: &[u8] = include_bytes!("../../../networks/kira-15.kira");

/// The network learning starts from: random numbers, always the same ones.
fn random_network() -> Network {
    Network::random(1)
}

/// The network Calvin plays with unless told otherwise.
#[must_use]
pub fn built_in_network() -> Network {
    // The tests load this very file, so there is never a need to fall back.
    Network::from_bytes(BEST_NETWORK).unwrap_or_else(|_| random_network())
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
    let output = Mutex::new(output);
    thread::scope(|scope| {
        let mut engine = Engine::new(scope, &output)?;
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
    fn the_best_network_is_built_in() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../networks");
        let number = |path: &std::path::Path| -> Option<u32> {
            path.file_stem()?
                .to_str()?
                .strip_prefix("kira-")?
                .parse()
                .ok()
        };
        let newest = std::fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .max_by_key(|path| number(path))
            .unwrap();
        assert_eq!(std::fs::read(newest).unwrap(), BEST_NETWORK);
        assert!(Network::from_bytes(BEST_NETWORK).is_ok());
        assert_ne!(built_in_network(), random_network());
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
