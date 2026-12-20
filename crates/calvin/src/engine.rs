// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the engine does with each command.

use std::io::{self, Write};
use std::ops::ControlFlow;

use calvin_core::{MoveText, Position, Rng};

use crate::command::Command;

/// The option that makes the choice of moves repeatable.
const SEED_OPTION: &str = "Random Seed";

/// The engine's state between commands.
#[derive(Debug)]
pub struct Engine {
    position: Position,
    rng: Rng,
    seed: u64,
    /// The answer to `go infinite`, held back until `stop`.
    held_answer: Option<String>,
}

impl Engine {
    /// An engine at the start of a game. The seed decides which moves it picks.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self {
            position: Position::start(),
            rng: Rng::new(seed),
            seed,
            held_answer: None,
        }
    }

    /// Carries out one line of input. `Break` means the engine should exit.
    ///
    /// # Errors
    ///
    /// Fails only if the output cannot be written.
    pub fn handle(&mut self, line: &str, output: &mut impl Write) -> io::Result<ControlFlow<()>> {
        match Command::parse(line) {
            Ok(Some(Command::Quit)) => return Ok(ControlFlow::Break(())),
            Ok(Some(command)) => self.execute(command, output)?,
            Ok(None) => {}
            Err(error) => writeln!(output, "info string error: {error}")?,
        }
        Ok(ControlFlow::Continue(()))
    }

    fn execute(&mut self, command: Command, output: &mut impl Write) -> io::Result<()> {
        match command {
            Command::Uci => {
                writeln!(output, "id name Calvin {}", env!("CARGO_PKG_VERSION"))?;
                writeln!(output, "id author {}", env!("CARGO_PKG_AUTHORS"))?;
                writeln!(
                    output,
                    "option name {SEED_OPTION} type spin default 0 min 0 max {}",
                    i32::MAX
                )?;
                writeln!(output, "uciok")
            }
            Command::IsReady => writeln!(output, "readyok"),
            // Reported so that any game can be played again exactly.
            Command::UciNewGame => writeln!(output, "info string random seed {}", self.seed),
            Command::SetOption { name, value } => self.set_option(&name, &value, output),
            Command::Position { start, moves } => self.set_position(*start, &moves, output),
            Command::Go { infinite } => {
                let answer = self.choose_move();
                if infinite {
                    self.held_answer = Some(answer);
                    Ok(())
                } else {
                    writeln!(output, "{answer}")
                }
            }
            Command::Stop => match self.held_answer.take() {
                Some(answer) => writeln!(output, "{answer}"),
                None => Ok(()),
            },
            Command::Quit => Ok(()),
        }
    }

    fn set_option(&mut self, name: &str, value: &str, output: &mut impl Write) -> io::Result<()> {
        if !name.eq_ignore_ascii_case(SEED_OPTION) {
            return writeln!(output, "info string error: no option named {name}");
        }
        match value.parse() {
            // Zero, the default, keeps the seed chosen when the program began.
            Ok(0) => Ok(()),
            Ok(seed) => {
                self.seed = seed;
                self.rng = Rng::new(seed);
                Ok(())
            }
            Err(error) => writeln!(output, "info string error: bad {SEED_OPTION}: {error}"),
        }
    }

    /// Moves to a new position, or stays put if any of the moves is illegal.
    fn set_position(
        &mut self,
        mut position: Position,
        moves: &[MoveText],
        output: &mut impl Write,
    ) -> io::Result<()> {
        for &text in moves {
            let Some(mv) = position.find_move(text) else {
                return writeln!(output, "info string error: {text} is illegal in {position}");
            };
            position.make(mv);
        }
        self.position = position;
        Ok(())
    }

    /// Picks any legal move.
    fn choose_move(&mut self) -> String {
        let moves = self.position.legal_moves();
        match self.rng.choose(&moves) {
            Some(mv) => format!("bestmove {mv}"),
            // The customary answer when the game is already over.
            None => "bestmove 0000".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything the engine says in answer to some lines of input.
    fn answers(seed: u64, lines: &[&str]) -> String {
        let mut engine = Engine::new(seed);
        let mut output = Vec::new();
        for line in lines {
            assert_eq!(
                engine.handle(line, &mut output).unwrap(),
                ControlFlow::Continue(())
            );
        }
        String::from_utf8(output).unwrap()
    }

    #[test]
    fn introduces_itself() {
        let text = answers(0, &["uci"]);
        assert!(text.starts_with("id name Calvin "));
        assert!(text.contains("\nid author David Moore\n"));
        assert!(text.contains("\noption name Random Seed type spin default 0 "));
        assert!(text.ends_with("\nuciok\n"));
    }

    #[test]
    fn plays_the_only_legal_move() {
        let text = answers(0, &["position fen 7k/8/8/8/8/8/r7/1r5K w - - 0 1", "go"]);
        assert_eq!(text, "bestmove 0000\n");
        let text = answers(
            0,
            &[
                "position fen 7k/8/8/8/8/8/r7/7K w - - 0 1 moves h1g1 h8h7",
                "go",
            ],
        );
        assert!(["bestmove g1f1\n", "bestmove g1h1\n"].contains(&text.as_str()));
    }

    #[test]
    fn waits_for_stop_after_go_infinite() {
        assert_eq!(answers(0, &["go infinite"]), "");
        let text = answers(0, &["go infinite", "isready", "stop", "stop"]);
        assert!(text.starts_with("readyok\nbestmove "), "{text}");
        assert_eq!(text.matches("bestmove").count(), 1);
    }

    #[test]
    fn same_seed_same_game() {
        let game = |seed, option: &str| answers(seed, &[option, "go", "go", "go", "go", "go"]);
        assert_eq!(game(4, ""), game(4, ""));
        assert_ne!(game(4, ""), game(5, ""));
        let set = "setoption name random seed value 9";
        assert_eq!(game(4, set), game(5, set));
        assert_eq!(game(4, "setoption name Random Seed value 0"), game(4, ""));
        assert_eq!(answers(3, &["ucinewgame"]), "info string random seed 3\n");
    }

    #[test]
    fn mistakes_are_reported_and_change_nothing() {
        for (line, words) in [
            ("position startpos moves e2e5", "e2e5 is illegal"),
            ("position fen junk", "bad position"),
            ("setoption name Hash value 16", "no option named Hash"),
            ("setoption name Random Seed value x", "bad Random Seed"),
        ] {
            let text = answers(0, &[line]);
            assert!(text.starts_with("info string error: "), "{text}");
            assert!(text.contains(words), "{text}");
        }
        // The position from before the mistake is still in place.
        let text = answers(
            0,
            &[
                "position fen 7k/8/8/8/8/8/r7/1r5K w - - 0 1",
                "position startpos moves e2e5",
                "go",
            ],
        );
        assert!(text.ends_with("bestmove 0000\n"));
    }

    #[test]
    fn quit_breaks() {
        let mut engine = Engine::new(0);
        let flow = engine.handle("quit", &mut Vec::new()).unwrap();
        assert_eq!(flow, ControlFlow::Break(()));
    }
}
