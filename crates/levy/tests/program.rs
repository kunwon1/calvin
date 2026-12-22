// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs the real program.

use std::process::{Command, Output};
use std::{fs, io};

fn run(folder: &str, arguments: &[&str]) -> io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_levy"))
        .args(arguments)
        .current_dir(folder)
        // Git answers when asked for its version, but cannot run a match.
        .env("FASTCHESS", "git")
        .output()
}

/// Without a match runner, a round gets as far as the match and then stops
/// with nothing decided.
#[test]
fn a_round_without_a_match_decides_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path();
    fs::write(folder.join("book.pgn"), "").unwrap();
    let small = [
        "learn",
        "--games=2",
        "--nodes=30",
        "--epochs=1",
        "--window=1",
        "--match-nodes=50",
        "--openings=book.pgn",
    ];
    let output = run(&folder.to_string_lossy(), &small).unwrap();
    assert!(!output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        text.contains("round 1: 2 games by random numbers"),
        "{text}"
    );
    assert!(text.contains("epoch 1: loss "), "{text}");
    assert!(text.contains("won endgames finished: "), "{text}");
    assert!(folder.join("target/kira/round-001.kira").is_file());
    assert_eq!(fs::read_dir(folder.join("networks")).unwrap().count(), 0);
    assert_eq!(fs::read_dir(folder.join("results")).unwrap().count(), 0);
}

/// Eight games: a player that sees itself half a pawn ahead wins three times in
/// four, and one that sees itself half a pawn behind once in four.
#[test]
fn what_a_score_is_worth_is_written_down_once() {
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path();
    let game = |score: &str, result: &str| {
        format!(
            "[Event \"Test\"]\n[White \"New\"]\n[Black \"Old\"]\n[Result \"{result}\"]\n\n\
             1. e4 {{{score}/8 0.1s}} e5 {{0.00/8 0.1s}} {result}\n\n"
        )
    };
    let mut record = String::new();
    for (score, wins) in [("+0.50", 3), ("-0.50", 1)] {
        for number in 0..4 {
            record += &game(score, if number < wins { "1-0" } else { "0-1" });
        }
    }
    fs::write(folder.join("games.pgn"), record).unwrap();
    let find = || {
        run(
            &folder.to_string_lossy(),
            &[
                "centipawns",
                "--name=worth",
                "--games=games.pgn",
                "--about=a test",
            ],
        )
        .unwrap()
    };
    let output = find();
    let complaint = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{complaint}");
    let result = fs::read_to_string(folder.join("results/worth.txt")).unwrap();
    for words in [
        // The odds go from 1 in 3 to 3 in 1, nine times as good, over 100.
        "every 45.5\nabout: a test\ngames: games.pgn, git blob ",
        "scores given by New\n",
        "score games wins\n-50 4.0000 1.0000\n50 4.0000 3.0000\n",
    ] {
        assert!(result.contains(words), "{words} is not in {result}");
    }
    assert!(!find().status.success(), "a result was replaced");
    // Games that were all won do not show what a score is worth.
    fs::write(folder.join("games.pgn"), game("+0.50", "1-0")).unwrap();
    assert!(!find().status.success());
}

#[test]
fn mistakes_stop_it() {
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path().to_string_lossy();
    for arguments in [
        &[][..],
        &["learn", "--games"],
        &["learn", "--games=x"],
        &["learn", "--game=3"],
        &["learn", "--window=0"],
        &["match"],
        &["match", "--name=a", "--new=git", "--old=git"],
        &["centipawns", "--name=a", "--games=no-such-file"],
    ] {
        let output = run(&folder, arguments).unwrap();
        assert!(!output.status.success(), "{arguments:?}");
    }
    // Everything else is right here, so it is the name that is refused.
    for name in ["--name=a/b", "--name=a.b", "--name="] {
        let output = run(&folder, &["centipawns", name, "--games=no-such-file"]).unwrap();
        let complaint = String::from_utf8_lossy(&output.stderr);
        assert!(complaint.contains("must be a plain name"), "{complaint}");
    }
}
