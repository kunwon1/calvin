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

    writeln!(input, "uci").unwrap();
    wait_for("uciok");
    writeln!(input, "ucinewgame\nisready").unwrap();
    wait_for("readyok");

    let mut position = Position::start();
    let mut moves = String::new();
    for _ in 0..40 {
        if position.legal_moves().is_empty() {
            break;
        }
        writeln!(input, "position startpos moves{moves}").unwrap();
        writeln!(input, "go nodes 2000").unwrap();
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

#[test]
fn bench_prints_its_count_and_exits() {
    // Both at once, because each takes a while.
    let program = Command::new(env!("CARGO_BIN_EXE_calvin"))
        .arg("bench")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut output = Vec::new();
    calvin::run(&b"bench\n"[..], &mut output).unwrap();
    let within = String::from_utf8(output).unwrap();
    let program = program.wait_with_output().unwrap();
    assert!(program.status.success());
    let text = String::from_utf8(program.stdout).unwrap();
    // The command line and the UCI command count the same.
    assert_eq!(text.split(' ').next(), within.split(' ').next());
    let words: Vec<&str> = text.split_whitespace().collect();
    assert_eq!(words.len(), 4);
    assert_eq!([words[1], words[3]], ["nodes", "nps"]);
}
