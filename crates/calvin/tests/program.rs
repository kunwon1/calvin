// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs the real program the way a chess program would.

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use calvin_core::Position;

#[test]
fn plays_a_game_against_itself() {
    let mut process = Command::new(env!("CARGO_BIN_EXE_calvin"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = process.stdin.take().unwrap();
    let mut output = BufReader::new(process.stdout.take().unwrap()).lines();
    let mut wait_for = |start: &str| {
        output
            .by_ref()
            .map(Result::unwrap)
            .find(|line| line.starts_with(start))
            .unwrap()
    };

    writeln!(input, "uci\nsetoption name Random Seed value 1").unwrap();
    wait_for("uciok");
    writeln!(input, "ucinewgame\nisready").unwrap();
    wait_for("readyok");

    let mut position = Position::start();
    let mut moves = String::new();
    for _ in 0..300 {
        if position.legal_moves().is_empty() {
            break;
        }
        writeln!(input, "position startpos moves{moves}").unwrap();
        writeln!(input, "go wtime 1000 btime 1000 winc 10 binc 10").unwrap();
        let answer = wait_for("bestmove ");
        let text = answer.trim_start_matches("bestmove ");
        let mv = position.find_move(text.parse().unwrap()).unwrap();
        position.make(mv);
        moves.push(' ');
        moves.push_str(text);
    }

    writeln!(input, "quit").unwrap();
    assert!(process.wait().unwrap().success());
}
